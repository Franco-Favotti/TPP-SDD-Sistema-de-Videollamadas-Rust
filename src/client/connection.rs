use std::{
    io::{self, Write},
    net::UdpSocket,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    //time::Duration,
};

use crate::{
    client::{
        camera::CameraController,
        commands::{add_peer_interactive, handle_command},
        peer::{SharedPeerState, create_peer_state},
        rtp::RtpSession,
        sdp::{Sdp, /*sdp_parser::parse_sdp_from_path*/},
        threads::{
            start_camera_thread, start_cleanup_thread, start_display_thread,
            start_keepalive_thread, start_receiver_thread, start_reconnect_thread,
        },
    },
    errors::Error,
};

#[derive(Clone)]
pub struct Connection {
    pub sdp_local: Sdp,
    pub rtp_session: Arc<RtpSession>,
}

impl Connection {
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
        println!("\nSDP local generado:\n{}", sdp_local);
        println!("[RTP] SSRC generado: {}\n", ssrc);

        Ok(Connection {
            sdp_local,
            rtp_session,
        })
    }

    pub fn start_interactive_with_socket(
        &self,
        socket: Arc<UdpSocket>,
        running: Arc<AtomicBool>,
    ) -> Result<(), Error> {
        let peer_state = create_peer_state(self.sdp_local.clone());

        // Threads
        let camera_controller = start_camera_thread();
        let (msg_tx, msg_rx) = mpsc::channel();

        let recv_handle =
            start_receiver_thread(socket.clone(), peer_state.clone(), running.clone(), msg_tx);
        let keepalive_handle =
            start_keepalive_thread(socket.clone(), peer_state.clone(), running.clone());
        let reconnect_handle =
            start_reconnect_thread(socket.clone(), peer_state.clone(), running.clone());
        let cleanup_handle = start_cleanup_thread(peer_state.clone(), running.clone());
        let display_handle = start_display_thread(peer_state.clone(), running.clone(), msg_rx);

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
        println!(
            "Comandos disponibles:\n  /add, /list, /to <ufrag> <msg>, /broadcast <msg>, /raw <msg>, /quit\n"
        );

        loop {
            if !running.load(Ordering::SeqCst) {
                break;
            }

            print!("> ");
            io::stdout().flush().unwrap();
            let mut line = String::new();
            if io::stdin()
                .read_line(&mut line)
                .map_err(|e| Error::CriticalIO(format!("Error leyendo línea: {}", e)))?
                == 0
            {
                break;
            }
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            if trimmed == "/add" {
                add_peer_interactive(&peer_state)?;
                continue;
            }

            handle_command(
                self.rtp_session.clone(),
                trimmed,
                &socket,
                &peer_state,
                &running,
                camera_controller.as_ref(),
            )?;
        }

        Ok(())
    }
}
