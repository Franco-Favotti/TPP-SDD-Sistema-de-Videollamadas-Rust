use crate::{
    client::{
        camera::CameraController,
        packets::rtp::RtpSession,
        peer::{PeerId, PeerState, SharedPeerState},
        sdp::sdp_parser::parse_sdp_from_string,
    },
    errors::Error,
    logger::Logger,
};
use std::{
    io::{self, BufRead},
    net::UdpSocket,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

fn lock_peer_state(
    peer_state: &SharedPeerState,
) -> Result<std::sync::MutexGuard<'_, PeerState>, Error> {
    match peer_state.lock() {
        Ok(guard) => Ok(guard),
        Err(e) => Err(Error::CriticalIO(format!("Lock poisoned: {}", e))),
    }
}

pub fn handle_command(
    rtp_session: Arc<RtpSession>,
    input: &str,
    socket: &Arc<UdpSocket>,
    peer_state: &SharedPeerState,
    running: &Arc<AtomicBool>,
    camera_controller: Option<&Arc<CameraController>>,
    logger: &Logger,
) -> Result<(), Error> {
    if input.starts_with("/cam") {
        handle_camera_command(input, camera_controller, logger);
        return Ok(());
    }

    if input == "/quit" || input == "/exit" {
        logger.info("Cerrando conexión...".to_string());
        running.store(false, Ordering::SeqCst);
        return Ok(());
    }

    if input == "/list" {
        let state = lock_peer_state(peer_state)?;

        logger.info("\n=== Peers ===".to_string());
        if state.peers.is_empty() {
            logger.info("No hay peers agregados. Usa /add para agregar uno.".to_string());
        } else {
            for peer in state.peers.values() {
                let status = if peer.is_active {
                    "ACTIVO"
                } else {
                    "Inactivo (intentando reconectar...)"
                };
                logger.info(format!(
                    "  {} - {} ({})",
                    status, peer.ice_ufrag, peer.remote_addr
                ));
            }
        }
        logger.info("=============\n".to_string());
        return Ok(());
    }

    if let Some(message) = input.strip_prefix("/raw ") {
        let state = lock_peer_state(peer_state)?;

        let active = state.get_active_peers();
        if active.is_empty() {
            return Err(Error::ConnectionFailed("No hay peers activos".to_string()));
        }

        for peer in &active {
            if let Err(e) = socket.send_to(message.as_bytes(), peer.remote_addr) {
                logger.error(format!(
                    "[Advertencia] Error enviando a '{}': {}",
                    peer.ice_ufrag, e
                ));
            }
        }

        logger.info(format!("[RAW enviado a {} peers]", active.len()));
        return Ok(());
    }

    if let Some(rest) = input.strip_prefix("/to ") {
        let parts: Vec<&str> = rest.splitn(2, ' ').collect();
        if parts.len() != 2 {
            return Err(Error::InvalidMode("Uso: /to <ufrag> <mensaje>".to_string()));
        }

        let target_ufrag = parts[0];
        let message = parts[1];

        let state = lock_peer_state(peer_state)?;

        let peer_id = PeerId(target_ufrag.to_string());
        let peer = state
            .get_peer(&peer_id)
            .ok_or(Error::ConnectionFailed(format!(
                "Peer '{}' no encontrado",
                target_ufrag
            )))?;

        if !peer.is_active {
            return Err(Error::ConnectionFailed(format!(
                "Peer '{}' no está activo. El sistema está intentando reconectar...",
                target_ufrag
            )));
        }

        let rtp_packet = rtp_session.create_packet(message.as_bytes().to_vec());
        let rtp_bytes = rtp_packet.to_bytes();

        socket
            .send_to(&rtp_bytes, peer.remote_addr)
            .map_err(|e| Error::CriticalIO(format!("Error enviando: {}", e)))?;

        logger.info(format!(
            "[RTP enviado a {}] seq={}, ts={}",
            target_ufrag, rtp_packet.header.sequence_number, rtp_packet.header.timestamp
        ));

        rtp_session.advance_timestamp(20);

        return Ok(());
    }

    if let Some(message) = input.strip_prefix("/broadcast ") {
        let state = lock_peer_state(peer_state)?;

        let active = state.get_active_peers();
        if active.is_empty() {
            return Err(Error::ConnectionFailed(
                "No hay peers activos. Espera a que se establezcan las conexiones...".to_string(),
            ));
        }

        let rtp_packet = rtp_session.create_packet(message.as_bytes().to_vec());
        let rtp_bytes = rtp_packet.to_bytes();

        let mut sent_count = 0;
        for peer in &active {
            if socket.send_to(&rtp_bytes, peer.remote_addr).is_ok() {
                sent_count += 1;
            } else {
                logger.error(format!(
                    "[Advertencia] Error enviando a '{}'",
                    peer.ice_ufrag
                ));
            }
        }

        logger.info(format!(
            "[RTP broadcast a {} peers] seq={}, ts={}",
            sent_count, rtp_packet.header.sequence_number, rtp_packet.header.timestamp
        ));

        rtp_session.advance_timestamp(20);

        return Ok(());
    }

    let state = lock_peer_state(peer_state)?;

    let active = state.get_active_peers();
    if active.is_empty() {
        return Err(Error::ConnectionFailed(
            "No hay peers activos. Usa /add para agregar peers o espera a que se conecten"
                .to_string(),
        ));
    }

    let rtp_packet = rtp_session.create_packet(input.as_bytes().to_vec());
    let rtp_bytes = rtp_packet.to_bytes();

    let mut sent_count = 0;
    for peer in active {
        if socket.send_to(&rtp_bytes, peer.remote_addr).is_ok() {
            sent_count += 1;
        } else {
            logger.error(format!(
                "[Advertencia] Error enviando a '{}'",
                peer.ice_ufrag
            ));
        }
    }

    if sent_count > 0 {
        logger.info(format!(
            "[RTP enviado a {} peers] seq={}, ts={}",
            sent_count, rtp_packet.header.sequence_number, rtp_packet.header.timestamp
        ));

        rtp_session.advance_timestamp(20);
    }

    Ok(())
}

fn handle_camera_command(
    input: &str,
    camera_controller: Option<&Arc<CameraController>>,
    logger: &Logger,
) {
    if let Some(ctrl) = camera_controller {
        match input.trim() {
            "/cam on" => {
                ctrl.start_camera();
            }
            "/cam off" => {
                ctrl.stop_camera();
            }
            _ => logger.info("Uso: /cam on || /cam off".to_string()),
        }
    } else {
        logger.error("Cámara no inicializada".to_string());
    }
}

pub fn add_peer_interactive(peer_state: &SharedPeerState, logger: &Logger) -> Result<(), Error> {
    println!("\n╔═══════════════════════════════════════════════════════════╗");
    println!("║         AGREGAR NUEVO PEER - Pega el SDP remoto          ║");
    println!("║     (Pega todas las líneas, termina con línea vacía)     ║");
    println!("╚═══════════════════════════════════════════════════════════\n");

    let sdp_str = read_multiline_input_blocking()
        .map_err(|e| Error::CriticalIO(format!("Error leyendo SDP: {}", e)))?;

    if sdp_str.trim().is_empty() {
        return Err(Error::InvalidSdp("No se ingresó SDP".to_string()));
    }

    let remote_sdp = parse_sdp_from_string(&sdp_str, logger)?;

    logger.info("\n[OK] SDP parseado correctamente".to_string());
    logger.info(format!("     Peer: {}", remote_sdp.ice_ufrag));
    logger.info(format!(
        "     Dirección: {}:{}",
        remote_sdp.connection_address, remote_sdp.media_port
    ));

    {
        let mut state = lock_peer_state(peer_state)?;
        state.add_peer(&remote_sdp)?;
    }

    logger.info("\nPeer agregado exitosamente".to_string());
    logger.info("Se intentará conectarse cuando esté disponible\n".to_string());

    Ok(())
}

pub fn read_multiline_input_blocking() -> Result<String, io::Error> {
    let stdin = io::stdin();
    let mut lines = Vec::new();
    for line in stdin.lock().lines() {
        let l = line?;
        if l.trim().is_empty() {
            break;
        }
        lines.push(l);
    }
    Ok(lines.join("\n"))
}

pub fn broadcast_frame(
    encoded: Vec<u8>,
    rtp_session: &Arc<RtpSession>,
    socket: &Arc<UdpSocket>,
    peer_state: &SharedPeerState,
) -> Result<(), Error> {
    const MAX_PAYLOAD_SIZE: usize = 1400;

    let state = lock_peer_state(peer_state)?;
    let active = state.get_active_peers();
    if active.is_empty() {
        return Err(Error::ConnectionFailed("No hay peers activos".to_string()));
    }
    let timestamp = rtp_session.current_timestamp();
    let chunks: Vec<&[u8]> = encoded.chunks(MAX_PAYLOAD_SIZE).collect();
    let total_chunks = chunks.len();

    for (i, chunk) in chunks.iter().enumerate() {
        let is_last = i == total_chunks - 1;
        let mut rtp_packet = rtp_session.create_packet(chunk.to_vec());
        rtp_packet.header.timestamp = timestamp;
        rtp_packet.header.marker = is_last;

        let rtp_bytes = rtp_packet.to_bytes();

        for peer in &active {
            if socket.send_to(&rtp_bytes, peer.remote_addr).is_err() {
                eprintln!(
                    "[UDP Send Error] Fallo al enviar paquete a {:?}",
                    peer.remote_addr
                );
            }
        }
        std::thread::sleep(std::time::Duration::from_micros(100));
    }

    rtp_session.advance_timestamp(3000);

    Ok(())
}
