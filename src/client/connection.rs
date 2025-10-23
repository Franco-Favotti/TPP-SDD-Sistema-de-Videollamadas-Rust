use std::{
    io::{self, Write},
    net::UdpSocket,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self},
    },
    time::Duration,
};

use crate::{
    client::{
        camera::CameraController,
        commands::{add_peer_interactive, handle_command},
        peer::{SharedPeerState, create_peer_state},
        rtp::RtpSession,
        sdp::{Sdp, sdp_parser::parse_sdp_from_path},
        threads::{
            start_camera_thread, start_cleanup_thread, start_display_thread,
            start_keepalive_thread, start_receiver_thread, start_reconnect_thread,
        },
    },
    errors::Error,
};

pub struct Connection {
    pub sdp_local: Sdp,
    pub rtp_session: Arc<RtpSession>,
}

impl Connection {
    pub fn new(path_sdp_local: &str, remote_sdp_paths: Vec<&str>) -> Result<Self, Error> {
        let sdp_local = parse_sdp_from_path(path_sdp_local)?;

        let mut remote_sdps = Vec::new();
        for path in remote_sdp_paths {
            let sdp = parse_sdp_from_path(path)?;
            remote_sdps.push(sdp);
        }

        let ssrc = RtpSession::generate_ssrc();
        let rtp_session = Arc::new(RtpSession::new(ssrc, 8000));

        Ok(Connection {
            sdp_local,
            rtp_session,
        })
    }
    pub fn new_interactive() -> Result<Self, Error> {
        println!("Bienvenido al cliente P2P con señalización manual\n");

        print!("Ingresa el puerto local (ej: 5000): ");
        io::stdout()
            .flush()
            .map_err(|e| Error::CriticalIO(format!("Error flushing: {}", e)))?;

        let mut port_input = String::new();
        io::stdin()
            .read_line(&mut port_input)
            .map_err(|e| Error::CriticalIO(format!("Error leyendo puerto: {}", e)))?;

        let port: u16 = port_input
            .trim()
            .parse()
            .map_err(|_| Error::InvalidMode("Puerto inválido".to_string()))?;

        print!("Ingresa tu nombre de usuario: ");
        io::stdout()
            .flush()
            .map_err(|e| Error::CriticalIO(format!("Error flushing: {}", e)))?;

        let mut username = String::new();
        io::stdin()
            .read_line(&mut username)
            .map_err(|e| Error::CriticalIO(format!("Error leyendo username: {}", e)))?;
        let username = username.trim();

        let sdp_local = Sdp::generate(port, username);

        let ssrc = RtpSession::generate_ssrc();
        let rtp_session = Arc::new(RtpSession::new(ssrc, 8000));

        println!("\n╔═══════════════════════════════════════════════════════════╗");
        println!("║          TU SDP LOCAL (Copia esto y envíalo)             ║");
        println!("╚═══════════════════════════════════════════════════════════\n");
        println!("{}", sdp_local);
        println!("╔═══════════════════════════════════════════════════════════╗");
        println!("║                    FIN DEL SDP LOCAL                      ║");
        println!("╚═══════════════════════════════════════════════════════════\n");
        println!("[RTP] SSRC generado: {}\n", ssrc);

        Ok(Connection {
            sdp_local,
            rtp_session,
        })
    }

    pub fn start_interactive(&self) -> Result<(), Error> {
        let local_addr = self
            .sdp_local
            .get_candidate_addr()
            .ok_or(Error::NoLocalCandidate)?;

        println!("=== Iniciando peer ===");
        println!("Local: {}", local_addr);
        println!("ICE ufrag: {}", self.sdp_local.ice_ufrag);
        println!("RTP SSRC: {}", self.rtp_session.ssrc());
        println!("======================\n");

        let socket = UdpSocket::bind(local_addr)
            .map_err(|e| Error::BindFailed(format!("{} - {}", local_addr, e)))?;

        socket
            .set_read_timeout(Some(Duration::from_millis(100)))
            .map_err(|e| Error::CriticalIO(format!("Error setting timeout: {}", e)))?;

        println!("[Socket] Escuchando en {}\n", local_addr);

        let peer_state = create_peer_state(self.sdp_local.clone());
        let socket = Arc::new(socket);
        let running = Arc::new(AtomicBool::new(true));

        let (msg_tx, msg_rx) = mpsc::channel();

        // Thread que recibe paquetes
        let recv_handle =
            start_receiver_thread(socket.clone(), peer_state.clone(), running.clone(), msg_tx);

        // Thread que envía keepalives periódicos
        let keepalive_handle =
            start_keepalive_thread(socket.clone(), peer_state.clone(), running.clone());

        // Thread que intenta reconectar peers inactivos
        let reconnect_handle =
            start_reconnect_thread(socket.clone(), peer_state.clone(), running.clone());

        // Thread que limpia peers muertos
        let cleanup_handle = start_cleanup_thread(peer_state.clone(), running.clone());

        // Thread que muestra mensajes
        let display_handle = start_display_thread(peer_state.clone(), running.clone(), msg_rx);

        // Tread de la cámara
        let camera_controller = start_camera_thread();

        // Loop interactivo principal
        self.interactive_loop(socket, peer_state, running.clone(), Some(camera_controller))?;

        // Cleanup
        running.store(false, Ordering::SeqCst);
        let _ = recv_handle.join();
        let _ = keepalive_handle.join();
        let _ = reconnect_handle.join();
        let _ = cleanup_handle.join();
        let _ = display_handle.join();

        Ok(())
    }

    fn interactive_loop(
        &self,
        socket: Arc<UdpSocket>,
        peer_state: SharedPeerState,
        running: Arc<AtomicBool>,
        camera_controller: Option<Arc<CameraController>>,
    ) -> Result<(), Error> {
        println!("Comandos disponibles:");
        println!("  /add     - Agregar un nuevo peer");
        println!("  /list    - Listar todos los peers");
        println!("  /to <ufrag> <msg> - Enviar mensaje a un peer");
        println!("  /broadcast <msg>  - Enviar a todos los peers activos");
        println!("  /raw <msg>        - Enviar mensaje sin RTP (para debugging)");
        println!("  /quit    - Salir\n");

        loop {
            if !running.load(Ordering::SeqCst) {
                break;
            }

            print!("> ");
            io::stdout()
                .flush()
                .map_err(|e| Error::CriticalIO(format!("Error flushing: {}", e)))?;

            let mut line = String::new();
            let stdin = io::stdin();
            if stdin
                .read_line(&mut line)
                .map_err(|e| Error::CriticalIO(format!("Error leyendo entrada: {}", e)))?
                == 0
            {
                break;
            }

            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            if trimmed == "/add" {
                if let Err(e) = add_peer_interactive(&peer_state) {
                    eprintln!("[Error] {}", e);
                }
                continue;
            }

            if let Err(e) = handle_command(
                self.rtp_session.clone(),
                trimmed,
                &socket,
                &peer_state,
                &running,
                camera_controller.as_ref(),
            ) {
                eprintln!("[Error] {}", e);
            }

            if !running.load(Ordering::SeqCst) {
                break;
            }
        }

        Ok(())
    }
}
