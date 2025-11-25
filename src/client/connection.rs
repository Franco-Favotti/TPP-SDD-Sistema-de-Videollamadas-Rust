use local_ip_address::local_ip;
use std::net::SocketAddr;
use std::time::Duration;
use std::{net::UdpSocket, sync::Arc};

// Eliminamos la dependencia de login_screen ya que la UI maneja el login
// use crate::client::ui::login_screen; 
use crate::client::packets::rtp::RtpSession;
use crate::{
    client::{sdp::Sdp},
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
    /// Crea una conexión SIN pedir el username. 
    /// El nombre de usuario (inicialmente un placeholder) debe ser provisto.
    /// Es ideal para el flujo de la GUI donde el login se hace después.
    pub fn new_for_gui(username: String) -> Result<Self, Error> {
        Self::create_connection(username)
    }

    // ! Checkeen si tienen algun uso en otro lado.
    // La función new_interactive fue eliminada ya que la interfaz gráfica
    // ahora maneja el flujo de inicio de sesión.
    /*
    pub fn new_interactive() -> Result<Self, Error> {
        let username = match crate::client::ui::login_screen::pedir_username() {
            Some(name) => name.to_string(),
            None => {
                eprintln!("No se ingresó nombre de usuario. Saliendo...");
                std::process::exit(0);
            }
        };
        
        Self::create_connection(username)
    }
    */

    /// Lógica común de creación de conexión
    pub fn create_connection(username: String) -> Result<Self, Error> {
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
        socket.set_read_timeout(Some(Duration::from_millis(200))).expect("No se pudo setear el timeout al socket");
        let socket = Arc::new(socket);
        // Si el nombre de usuario es un placeholder, se usará "placeholder_user" en el SDP inicial
        let mut sdp_local = Sdp::generate(local_ip, local_port, &username);
        
        //
        // 4. Obtener candidato srflx vía STUN antes de crear la Connection
        //
        let srflx_candidate = match Self::get_public_addr_from_socket(&socket) {
            Ok((pub_ip, pub_port)) => {
                println!("[STUN] Candidato srflx obtenido: {}:{}", pub_ip, pub_port);
                Some((pub_ip, pub_port))
            }
            Err(e) => {
                eprintln!("[STUN] No se pudo obtener candidato srflx: {}", e);
                None
            }
        };

        //
        // 5. Agregar candidato srflx al SDP
        //
        if let Some((pub_ip, pub_port)) = srflx_candidate {
            println!("[SDP] Agregando candidato srflx al SDP…");
            sdp_local.add_candidate(pub_ip, pub_port, "srflx");
        }
        
        let ssrc = RtpSession::generate_ssrc();
        let rtp_session = Arc::new(RtpSession::new(ssrc, 8000));

        println!("\n╔═══════════════════════════════════════════════════════════╗");
        println!("║          TU SDP LOCAL (Generado automáticamente)         ║");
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

    /// Actualiza el username después de la creación
    /// Útil cuando se crea la conexión antes del login
    pub fn set_username(&mut self, username: String) {
        self.username = username.clone();
        
        // Regenerar el SDP con el nuevo username
        let local_addr = self.socket.local_addr()
            .expect("Socket debe tener dirección local");
        
        self.sdp_local = Sdp::generate(
            local_addr.ip(),
            local_addr.port(),
            &username
        );
        
        println!("[Connection] Username actualizado a: {}", username);
    }

     pub fn get_public_addr_from_socket(
        socket: &UdpSocket,
    ) -> Result<(std::net::IpAddr, u16), Error> {
        use std::net::ToSocketAddrs;

        let stun_server = "stun.l.google.com:19302";
        let stun_addr = stun_server
            .to_socket_addrs()
            .map_err(|_| Error::ConnectionFailed("No se pudo resolver STUN".into()))?
            .next()
            .ok_or_else(|| Error::ConnectionFailed("STUN sin dirección válida".into()))?;

        let (request, tx_id) = crate::client::stun::create_binding_request()?;

        socket
            .send_to(&request, stun_addr)
            .map_err(|e| Error::CriticalIO(format!("Error enviando STUN: {}", e)))?;

        let mut buf = [0u8; 1024];
        socket
            .set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .ok();

        match socket.recv_from(&mut buf) {
            Ok((n, _)) => {
                let data = &buf[..n];

                if !crate::client::stun::is_valid_binding_response(data, &tx_id) {
                    return Err(Error::ConnectionFailed("STUN response inválido".into()));
                }

                if let Some((ip, port)) =
                    crate::client::stun::parse_xor_mapped_address(data)
                {
                    return Ok((ip, port));
                }

                Err(Error::ConnectionFailed(
                    "STUN: no se pudo leer XOR-MAPPED-ADDRESS".into(),
                ))
            }
            Err(_) => Err(Error::ConnectionFailed("Timeout STUN".into())),
        }
    }
}