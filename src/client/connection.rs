use crate::client::ui::login_screen::pedir_username;
use local_ip_address::local_ip;
use std::net::SocketAddr;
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

use crate::client::threads::start_sender_packets_thread;
use crate::{
    client::{
        camera::{CameraController, SharedFrame},
        commands::{add_peer_interactive, handle_command},
        peer::SharedPeerState,
        rtp::RtpSession,
        sdp::Sdp,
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
    pub socket: Arc<UdpSocket>,
    pub username: String,
}

impl Connection {
    pub fn new_interactive() -> Result<Self, Error> {
        /*print!("Ingresa tu nombre de usuario: ");
        io::stdout()
            .flush()
            .map_err(|e| Error::CriticalIO(format!("Error flushing: {}", e)))?;

        let mut username = String::new();
        io::stdin()
            .read_line(&mut username)
            .map_err(|e| Error::CriticalIO(format!("Error leyendo username: {}", e)))?;
        let username = username.trim();*/
        let username = match pedir_username() {
            Some(name) => name.to_string(),
            None => {
                eprintln!("No se ingresó nombre de usuario. Saliendo...");
                std::process::exit(0);
            }
        };
        let local_ip = match local_ip() {
            Ok(ip) => ip,
            Err(_) => match "127.0.0.1".parse() {
                Ok(fallback_ip) => fallback_ip,
                Err(_) => {
                    eprintln!("[SDP] Advertencia: no se pudo obtener IP local. Usando 0.0.0.0");
                    "0.0.0.0".parse().expect("0.0.0.0 siempre válida")
                }
            },
        };

        let socket_addr = SocketAddr::new(local_ip, 0);
        let socket = match UdpSocket::bind(socket_addr) {
            Ok(s) => s,
            Err(e) => {
                return Err(Error::BindFailed(format!(
                    "No se pudo bindear el socket: {}",
                    e
                )));
            }
        };

        let local_addr = match socket.local_addr() {
            Ok(a) => a,
            Err(e) => {
                return Err(Error::BindFailed(format!(
                    "No se pudo obtener dirección local: {}",
                    e
                )));
            }
        };

        let local_port = local_addr.port();
        println!("[SDP] Socket binded en {}:{}", local_addr.ip(), local_port);

        let socket = Arc::new(socket);

        let sdp_local = Sdp::generate(local_ip, local_port, &username);
        let ssrc = RtpSession::generate_ssrc();

        let rtp_session = Arc::new(RtpSession::new(ssrc, 8000));

        println!("\n╔═══════════════════════════════════════════════════════════╗");
        println!("║          TU SDP LOCAL (Copia esto y envíalo)             ║");
        println!("╚═══════════════════════════════════════════════════════════╝\n");
        println!("\nSDP local generado:\n{}", sdp_local);
        println!("[RTP] SSRC generado: {}\n", ssrc);

        Ok(Connection {
            sdp_local,
            rtp_session,
            socket,
            username,
        })
    }

    pub fn start_interactive_with_socket(
        &self,
        socket: Arc<UdpSocket>,
        running: Arc<AtomicBool>,
        peer_state: SharedPeerState,
        shared_frame: SharedFrame,
        camera_controller: Arc<CameraController>,
    ) -> Result<(), Error> {
        let (msg_tx, msg_rx) = mpsc::channel();

        let recv_handle =
            start_receiver_thread(socket.clone(), peer_state.clone(), running.clone(), msg_tx);
        let keepalive_handle =
            start_keepalive_thread(socket.clone(), peer_state.clone(), running.clone());
        let reconnect_handle =
            start_reconnect_thread(socket.clone(), peer_state.clone(), running.clone());
        let cleanup_handle = start_cleanup_thread(peer_state.clone(), running.clone());
        let display_handle = start_display_thread(peer_state.clone(), running.clone(), msg_rx);
        start_camera_thread(shared_frame.clone(), camera_controller.clone());
        let sender_packets = start_sender_packets_thread(
            shared_frame.clone(),
            socket.clone(),
            Arc::clone(&self.rtp_session),
            peer_state.clone(),
            running.clone(),
        );

        self.interactive_loop(socket, peer_state, running.clone(), Some(camera_controller))?;

        running.store(false, Ordering::SeqCst);
        let _ = recv_handle.join();
        let _ = keepalive_handle.join();
        let _ = reconnect_handle.join();
        let _ = cleanup_handle.join();
        let _ = display_handle.join();
        let _ = sender_packets.join();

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
