use crate::{
    client::{
        camera::CameraController,
        peer::{PeerId, PeerState, SharedPeerState},
        rtp::RtpSession,
        sdp::sdp_parser::parse_sdp_from_string,
    },
    errors::Error,
};
use std::{
    io::{self, BufRead},
    net::UdpSocket,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
fn lock_peer_state(
    peer_state: &SharedPeerState,
) -> Result<std::sync::MutexGuard<'_, PeerState>, Error> {
    peer_state
        .lock()
        .map_err(|e| Error::CriticalIO(format!("Lock poisoned: {}", e)))
}

pub fn handle_command(
    rtp_session: Arc<RtpSession>,
    input: &str,
    socket: &Arc<UdpSocket>,
    peer_state: &SharedPeerState,
    running: &Arc<AtomicBool>,
    camera_controller: Option<&Arc<CameraController>>,
) -> Result<(), Error> {
    if input.starts_with("/cam") {
        handle_camera_command(input, camera_controller);
        return Ok(());
    }

    if input == "/quit" || input == "/exit" {
        println!("Cerrando conexión...");
        running.store(false, Ordering::SeqCst);
        return Ok(());
    }

    if input == "/list" {
        let state = lock_peer_state(peer_state)?;

        println!("\n=== Peers ===");
        if state.peers.is_empty() {
            println!("No hay peers agregados. Usa /add para agregar uno.");
        } else {
            for peer in state.peers.values() {
                let status = if peer.is_active {
                    "ACTIVO"
                } else {
                    "Inactivo (intentando reconectar...)"
                };
                println!("  {} - {} ({})", status, peer.ice_ufrag, peer.remote_addr);
            }
        }
        println!("=============\n");
        return Ok(());
    }

    // Comando /raw para enviar sin RTP (debugging)
    if let Some(message) = input.strip_prefix("/raw ") {
        let state = lock_peer_state(peer_state)?;

        let active = state.get_active_peers();
        if active.is_empty() {
            return Err(Error::ConnectionFailed("No hay peers activos".to_string()));
        }

        for peer in &active {
            if let Err(e) = socket.send_to(message.as_bytes(), peer.remote_addr) {
                eprintln!("[Advertencia] Error enviando a '{}': {}", peer.ice_ufrag, e);
            }
        }

        println!("[RAW enviado a {} peers]", active.len());
        return Ok(());
    }

    // Comando /to para enviar a un peer específico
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

        // Crear paquete RTP
        let rtp_packet = rtp_session.create_packet(message.as_bytes().to_vec());
        let rtp_bytes = rtp_packet.to_bytes();

        socket
            .send_to(&rtp_bytes, peer.remote_addr)
            .map_err(|e| Error::CriticalIO(format!("Error enviando: {}", e)))?;

        println!(
            "[RTP enviado a {}] seq={}, ts={}",
            target_ufrag, rtp_packet.header.sequence_number, rtp_packet.header.timestamp
        );

        // Avanzar timestamp (asumiendo ~20ms por mensaje de texto)
        rtp_session.advance_timestamp(20);

        return Ok(());
    }

    // Comando /broadcast
    if let Some(message) = input.strip_prefix("/broadcast ") {
        let state = lock_peer_state(peer_state)?;

        let active = state.get_active_peers();
        if active.is_empty() {
            return Err(Error::ConnectionFailed(
                "No hay peers activos. Espera a que se establezcan las conexiones...".to_string(),
            ));
        }

        // Crear un solo paquete RTP para todos
        let rtp_packet = rtp_session.create_packet(message.as_bytes().to_vec());
        let rtp_bytes = rtp_packet.to_bytes();

        let mut sent_count = 0;
        for peer in &active {
            if socket.send_to(&rtp_bytes, peer.remote_addr).is_ok() {
                sent_count += 1;
            } else {
                eprintln!("[Advertencia] Error enviando a '{}'", peer.ice_ufrag);
            }
        }

        println!(
            "[RTP broadcast a {} peers] seq={}, ts={}",
            sent_count, rtp_packet.header.sequence_number, rtp_packet.header.timestamp
        );

        rtp_session.advance_timestamp(20);

        return Ok(());
    }

    // Por defecto, broadcast con RTP
    let state = lock_peer_state(peer_state)?;

    let active = state.get_active_peers();
    if active.is_empty() {
        return Err(Error::ConnectionFailed(
            "No hay peers activos. Usa /add para agregar peers o espera a que se conecten"
                .to_string(),
        ));
    }

    // Crear paquete RTP con el mensaje
    let rtp_packet = rtp_session.create_packet(input.as_bytes().to_vec());
    let rtp_bytes = rtp_packet.to_bytes();

    let mut sent_count = 0;
    for peer in active {
        if socket.send_to(&rtp_bytes, peer.remote_addr).is_ok() {
            sent_count += 1;
        } else {
            eprintln!("[Advertencia] Error enviando a '{}'", peer.ice_ufrag);
        }
    }

    if sent_count > 0 {
        println!(
            "[RTP enviado a {} peers] seq={}, ts={}",
            sent_count, rtp_packet.header.sequence_number, rtp_packet.header.timestamp
        );

        rtp_session.advance_timestamp(20);
    }

    Ok(())
}

fn handle_camera_command(input: &str, camera_controller: Option<&Arc<CameraController>>) {
    if let Some(ctrl) = camera_controller {
        match input.trim() {
            "/cam on" => {
                ctrl.start_camera();
            }
            "/cam off" => {
                ctrl.stop_camera();
            }
            _ => {
                println!("Uso: /cam on || /cam off")
            }
        }
    } else {
        println!("Cámara no inicializada");
    }
}

pub fn add_peer_interactive(peer_state: &SharedPeerState) -> Result<(), Error> {
    println!("\n╔═══════════════════════════════════════════════════════════╗");
    println!("║         AGREGAR NUEVO PEER - Pega el SDP remoto          ║");
    println!("║     (Pega todas las líneas, termina con línea vacía)     ║");
    println!("╚═══════════════════════════════════════════════════════════\n");

    let sdp_str = read_multiline_input_blocking()
        .map_err(|e| Error::CriticalIO(format!("Error leyendo SDP: {}", e)))?;

    if sdp_str.trim().is_empty() {
        return Err(Error::InvalidSdp("No se ingresó SDP".to_string()));
    }

    let remote_sdp = parse_sdp_from_string(&sdp_str)?;

    println!("\n[OK] SDP parseado correctamente");
    println!("     Peer: {}", remote_sdp.ice_ufrag);
    println!(
        "     Dirección: {}:{}",
        remote_sdp.connection_address, remote_sdp.media_port
    );

    {
        let mut state = lock_peer_state(peer_state)?;

        state.add_peer(&remote_sdp)?;
    }

    println!("\nPeer agregado exitosamente");
    println!("Se intentará conectarse cuando esté disponible\n");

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
    const MAX_PAYLOAD_SIZE: usize = 1200; // MTU seguro para UDP

    let state = lock_peer_state(peer_state)?;
    let active = state.get_active_peers();

    if active.is_empty() {
        return Err(Error::ConnectionFailed("No hay peers activos".to_string()));
    }

    // Obtener timestamp actual (será el mismo para todos los fragmentos)
    let timestamp = rtp_session.current_timestamp();

    // Fragmentar el frame VP8 en chunks
    let chunks: Vec<&[u8]> = encoded.chunks(MAX_PAYLOAD_SIZE).collect();
    let total_chunks = chunks.len();

    println!(
        "[DEBUG] Frame VP8 de {} bytes fragmentado en {} paquetes",
        encoded.len(),
        total_chunks
    );

    for (i, chunk) in chunks.iter().enumerate() {
        let is_last = i == total_chunks - 1;

        // Crear paquete RTP con el fragmento
        let mut rtp_packet = rtp_session.create_packet(chunk.to_vec());
        rtp_packet.header.timestamp = timestamp;
        rtp_packet.header.marker = is_last;

        let rtp_bytes = rtp_packet.to_bytes();

        // Enviar a todos los peers activos
        for peer in &active {
            if let Err(e) = socket.send_to(&rtp_bytes, peer.remote_addr) {
                eprintln!(
                    "[Advertencia] Error enviando fragmento {} a '{}': {}",
                    i + 1,
                    peer.ice_ufrag,
                    e
                );
            }
        }

        if is_last {
            println!(
                "[DEBUG] Paquete {} de {} enviado con MARKER=true",
                i + 1,
                total_chunks
            );
        }
    }

    println!(
        "[RTP] Frame completo enviado a {} peers en {} paquetes (ts={})",
        active.len(),
        total_chunks,
        timestamp
    );

    // Avanzar timestamp para el próximo frame (33ms @ 30fps)
    rtp_session.advance_timestamp(33); // 33ms entre frames

    Ok(())
}
