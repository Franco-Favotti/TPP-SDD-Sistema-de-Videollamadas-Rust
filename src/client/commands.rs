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

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{SocketAddr, UdpSocket};
    use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};
    use crate::client::{
        peer::{PeerState, SharedPeerState},
        rtp::RtpSession,
        sdp::Sdp,
    };

    ///Configura un socket UDP de prueba para enviar o recibir mensajes
    fn setup_test_socket() -> Arc<UdpSocket> {
        let socket = UdpSocket::bind("127.0.0.1:0").expect("Failed to bind test socket");
        Arc::new(socket)
    }

    ///Crea un estado de peers vacio para las pruebas
    fn setup_test_peer_state() -> SharedPeerState {
        let direcc_ip = "127.0.0.1".parse().unwrap();
        let sdp = Sdp::generate(direcc_ip, 5000, &("test_user".to_string()));
        Arc::new(Mutex::new(PeerState::new(sdp)))
    }

    ///Crea una sesion RTP de prueba
    fn setup_test_rtp_session() -> Arc<RtpSession> {
        Arc::new(RtpSession::new(12345, 8000))
    }

    ///Agrega un peer al estado, con opcion de marcarlo como activo o inactivo
    fn add_test_peer(peer_state: &SharedPeerState, active: bool) -> SocketAddr {
        let addr: SocketAddr = "127.0.0.1:5000".parse().unwrap();
        let direcc_ip = "127.0.0.1".parse().unwrap();
        let sdp = Sdp::generate(direcc_ip, 5000, &("test_user".to_string()));

        let mut state = peer_state.lock().unwrap();
        let peer_id = state.add_peer(&sdp).unwrap();
        if active {
            state.mark_active(&peer_id);
        }
        addr
    }

    ///Verifica que el comando /quit detiene la ejecucion correctamente
    #[test]
    fn test_quit_command() {
        let socket = setup_test_socket();
        let peer_state = setup_test_peer_state();
        let rtp_session = setup_test_rtp_session();
        let running = Arc::new(AtomicBool::new(true));

        let result = handle_command(
            rtp_session,
            "/quit",
            &socket,
            &peer_state,
            &running,
            None,
        );

        assert!(result.is_ok());
        assert!(!running.load(Ordering::SeqCst));
    }

    ///Verifica que el comando /exit tambien detiene la ejecucion
    #[test]
    fn test_exit_command() {
        let socket = setup_test_socket();
        let peer_state = setup_test_peer_state();
        let rtp_session = setup_test_rtp_session();
        let running = Arc::new(AtomicBool::new(true));

        let result = handle_command(
            rtp_session,
            "/exit",
            &socket,
            &peer_state,
            &running,
            None,
        );

        assert!(result.is_ok());
        assert!(!running.load(Ordering::SeqCst));
    }

    ///Verifica que el comando /list funciona cuando no hay peers
    #[test]
    fn test_list_command_empty() {
        let socket = setup_test_socket();
        let peer_state = setup_test_peer_state();
        let rtp_session = setup_test_rtp_session();
        let running = Arc::new(AtomicBool::new(true));

        let result = handle_command(
            rtp_session,
            "/list",
            &socket,
            &peer_state,
            &running,
            None,
        );

        assert!(result.is_ok());
    }

    ///Verifica que el comando /list muestra correctamente los peers activos e inactivos
    #[test]
    fn test_list_command_with_peers() {
        let socket = setup_test_socket();
        let peer_state = setup_test_peer_state();
        let rtp_session = setup_test_rtp_session();
        let running = Arc::new(AtomicBool::new(true));

        add_test_peer(&peer_state,  true);
        add_test_peer(&peer_state,  false);

        let result = handle_command(
            rtp_session,
            "/list",
            &socket,
            &peer_state,
            &running,
            None,
        );

        assert!(result.is_ok());
        
        let state = peer_state.lock().unwrap();
        assert_eq!(state.peers.len(), 2);
    }

    ///Verifica que /raw devuelve error cuando no hay peers activos
    #[test]
    fn test_raw_command_no_active_peers() {
        let socket = setup_test_socket();
        let peer_state = setup_test_peer_state();
        let rtp_session = setup_test_rtp_session();
        let running = Arc::new(AtomicBool::new(true));

        let result = handle_command(
            rtp_session,
            "/raw test message",
            &socket,
            &peer_state,
            &running,
            None,
        );

        assert!(result.is_err());
        if let Err(Error::ConnectionFailed(msg)) = result {
            assert!(msg.contains("No hay peers activos"));
        }
    }

    ///Verifica que /raw funciona correctamente cuando hay peers activos
    #[test]
    fn test_raw_command_with_active_peer() {
        let socket = setup_test_socket();
        let peer_state = setup_test_peer_state();
        let rtp_session = setup_test_rtp_session();
        let running = Arc::new(AtomicBool::new(true));

        add_test_peer(&peer_state,  true);

        let result = handle_command(
            rtp_session,
            "/raw hello",
            &socket,
            &peer_state,
            &running,
            None,
        );

        // Puede devolver Ok o un error de red, pero no error logico
        assert!(result.is_ok() || matches!(result, Err(Error::CriticalIO(_))));
    }

    ///Verifica que /to devuelve error cuando el formato es invalido
    #[test]
    fn test_to_command_invalid_format() {
        let socket = setup_test_socket();
        let peer_state = setup_test_peer_state();
        let rtp_session = setup_test_rtp_session();
        let running = Arc::new(AtomicBool::new(true));

        let result = handle_command(
            rtp_session,
            "/to peer1",
            &socket,
            &peer_state,
            &running,
            None,
        );

        assert!(result.is_err());
        if let Err(Error::InvalidMode(msg)) = result {
            assert!(msg.contains("Uso: /to"));
        }
    }

    ///Verifica que /to devuelve error si el peer no existe
    #[test]
    fn test_to_command_peer_not_found() {
        let socket = setup_test_socket();
        let peer_state = setup_test_peer_state();
        let rtp_session = setup_test_rtp_session();
        let running = Arc::new(AtomicBool::new(true));

        let result = handle_command(
            rtp_session,
            "/to nonexistent hello",
            &socket,
            &peer_state,
            &running,
            None,
        );

        assert!(result.is_err());
        if let Err(Error::ConnectionFailed(msg)) = result {
            assert!(msg.contains("no encontrado"));
        }
    }

    ///Verifica que /to devuelve error si el peer existe pero no esta activo
    #[test]
    fn test_to_command_peer_inactive() {
        let socket = setup_test_socket();
        let peer_state = setup_test_peer_state();
        let rtp_session = setup_test_rtp_session();
        let running = Arc::new(AtomicBool::new(true));

        add_test_peer(&peer_state,  false); // inactivo

        let result = handle_command(
            rtp_session,
            "/to peer1 hello",
            &socket,
            &peer_state,
            &running,
            None,
        );

        assert!(result.is_err());
        if let Err(Error::ConnectionFailed(msg)) = result {
            assert!(msg.contains("no esta activo"));
        }
    }

    ///Verifica que /to envia correctamente un mensaje cuando el peer esta activo
    #[test]
    fn test_to_command_success() {
        let socket = setup_test_socket();
        let peer_state = setup_test_peer_state();
        let rtp_session = setup_test_rtp_session();
        let running = Arc::new(AtomicBool::new(true));

        add_test_peer(&peer_state,  true);

        let result = handle_command(
            rtp_session.clone(),
            "/to peer1 hello",
            &socket,
            &peer_state,
            &running,
            None,
        );

        // Puede fallar por red, pero la logica debe ser correcta
        assert!(result.is_ok() || matches!(result, Err(Error::CriticalIO(_))));
    }

    ///Verifica que /broadcast devuelve error cuando no hay peers activos
    #[test]
    fn test_broadcast_command_no_active_peers() {
        let socket = setup_test_socket();
        let peer_state = setup_test_peer_state();
        let rtp_session = setup_test_rtp_session();
        let running = Arc::new(AtomicBool::new(true));

        let result = handle_command(
            rtp_session,
            "/broadcast hello",
            &socket,
            &peer_state,
            &running,
            None,
        );

        assert!(result.is_err());
        if let Err(Error::ConnectionFailed(msg)) = result {
            assert!(msg.contains("No hay peers activos"));
        }
    }

    ///Verifica que /broadcast envia correctamente a todos los peers activos
    #[test]
    fn test_broadcast_command_with_active_peers() {
        let socket = setup_test_socket();
        let peer_state = setup_test_peer_state();
        let rtp_session = setup_test_rtp_session();
        let running = Arc::new(AtomicBool::new(true));

        add_test_peer(&peer_state,  true);
        add_test_peer(&peer_state,  true);

        let result = handle_command(
            rtp_session,
            "/broadcast hello everyone",
            &socket,
            &peer_state,
            &running,
            None,
        );

        assert!(result.is_ok() || matches!(result, Err(Error::CriticalIO(_))));
    }
}
