use std::{
    io::{self, BufRead, Write},
    net::UdpSocket,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender, RecvTimeoutError},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use crate::{
    client::{
        peer::{create_peer_state, PeerId, SharedPeerState},
        sdp::{Sdp, parse_sdp, parse_sdp_from_string},
    },
    errors::Error,
};

pub struct Connection {
    sdp_local: Sdp
}

impl Connection {
    pub fn new(path_sdp_local: &str, remote_sdp_paths: Vec<&str>) -> Result<Self, Error> {
        let sdp_local = parse_sdp(path_sdp_local)?;
        
        let mut remote_sdps = Vec::new();
        for path in remote_sdp_paths {
            let sdp = parse_sdp(path)?;
            remote_sdps.push(sdp);
        }

        Ok(Connection {
            sdp_local
        })
    }

    pub fn new_interactive() -> Result<Self, Error> {
        println!("Bienvenido al cliente P2P con señalización manual\n");
        
        print!("Ingresa el puerto local (ej: 5000): ");
        io::stdout().flush()
            .map_err(|e| Error::CriticalIO(format!("Error flushing: {}", e)))?;
        
        let mut port_input = String::new();
        io::stdin().read_line(&mut port_input)
            .map_err(|e| Error::CriticalIO(format!("Error leyendo puerto: {}", e)))?;
        
        let port: u16 = port_input.trim().parse()
            .map_err(|_| Error::InvalidMode("Puerto inválido".to_string()))?;

        print!("Ingresa tu nombre de usuario: ");
        io::stdout().flush()
            .map_err(|e| Error::CriticalIO(format!("Error flushing: {}", e)))?;
        
        let mut username = String::new();
        io::stdin().read_line(&mut username)
            .map_err(|e| Error::CriticalIO(format!("Error leyendo username: {}", e)))?;
        let username = username.trim();

        let sdp_local = Sdp::generate(port, username);

        println!("\n╔═══════════════════════════════════════════════════════════════╗");
        println!("║          TU SDP LOCAL (Copia esto y envíalo)                ║");
        println!("╚═══════════════════════════════════════════════════════════════\n");
        println!("{}", sdp_local);
        println!("╔═══════════════════════════════════════════════════════════════╗");
        println!("║                    FIN DEL SDP LOCAL                         ║");
        println!("╚═══════════════════════════════════════════════════════════════\n");

        Ok(Connection {
            sdp_local
        })
    }

    pub fn start_interactive(&self) -> Result<(), Error> {
        let local_addr = self.sdp_local
            .get_candidate_addr()
            .ok_or(Error::NoLocalCandidate)?;

        println!("=== Iniciando peer ===");
        println!("Local: {}", local_addr);
        println!("ICE ufrag: {}", self.sdp_local.ice_ufrag);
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
        let recv_handle = self.start_receiver_thread(
            socket.clone(), 
            peer_state.clone(), 
            running.clone(), 
            msg_tx
        );

        // Thread que envía keepalives periódicos
        let keepalive_handle = self.start_keepalive_thread(
            socket.clone(), 
            peer_state.clone(), 
            running.clone()
        );

        // Thread que intenta reconectar peers inactivos
        let reconnect_handle = self.start_reconnect_thread(
            socket.clone(),
            peer_state.clone(),
            running.clone()
        );

        // Thread que limpia peers muertos
        let cleanup_handle = self.start_cleanup_thread(
            peer_state.clone(), 
            running.clone()
        );

        // Thread que muestra mensajes
        let display_handle = self.start_display_thread(
            peer_state.clone(), 
            running.clone(), 
            msg_rx
        );

        // Loop interactivo principal
        self.interactive_loop(socket, peer_state, running.clone())?;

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
    ) -> Result<(), Error> {
        println!("Comandos disponibles:");
        println!("  /add     - Agregar un nuevo peer");
        println!("  /list    - Listar todos los peers");
        println!("  /to <ufrag> <msg> - Enviar mensaje a un peer");
        println!("  /broadcast <msg>  - Enviar a todos los peers activos");
        println!("  /quit    - Salir\n");

        loop {
            if !running.load(Ordering::SeqCst) {
                break;
            }

            print!("> ");
            io::stdout().flush()
                .map_err(|e| Error::CriticalIO(format!("Error flushing: {}", e)))?;

            let mut line = String::new();
            let stdin = io::stdin();
            if stdin.read_line(&mut line)
                .map_err(|e| Error::CriticalIO(format!("Error leyendo entrada: {}", e)))? == 0 {
                break;
            }

            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            if trimmed == "/add" {
                if let Err(e) = self.add_peer_interactive(&peer_state) {
                    eprintln!("[Error] {}", e);
                }
                continue;
            }

            if let Err(e) = self.handle_command(trimmed, &socket, &peer_state, &running) {
                eprintln!("[Error] {}", e);
            }

            if !running.load(Ordering::SeqCst) {
                break;
            }
        }

        Ok(())
    }

    fn add_peer_interactive(
        &self,
        peer_state: &SharedPeerState,
    ) -> Result<(), Error> {
        println!("\n╔═══════════════════════════════════════════════════════════════╗");
        println!("║         AGREGAR NUEVO PEER - Pega el SDP remoto             ║");
        println!("║     (Pega todas las líneas, termina con línea vacía)        ║");
        println!("╚═══════════════════════════════════════════════════════════════\n");

        let sdp_str = Self::read_multiline_input_blocking()
            .map_err(|e| Error::CriticalIO(format!("Error leyendo SDP: {}", e)))?;

        if sdp_str.trim().is_empty() {
            return Err(Error::InvalidSdp("No se ingresó SDP".to_string()));
        }

        let remote_sdp = parse_sdp_from_string(&sdp_str)?;

        println!("\n[OK] SDP parseado correctamente");
        println!("     Peer: {}", remote_sdp.ice_ufrag);
        println!("     Dirección: {}:{}", remote_sdp.connection_address, remote_sdp.media_port);

        {
            let mut state = peer_state.lock()
                .map_err(|e| Error::CriticalIO(format!("Lock poisoned: {}", e)))?;
            state.add_peer(&remote_sdp)?;
        }

        println!("\nPeer agregado exitosamente");
        println!("Se intentará conectarse cuando esté disponible\n");

        Ok(())
    }

    fn read_multiline_input_blocking() -> Result<String, std::io::Error> {
        let stdin = std::io::stdin();
        let mut sdp_lines = Vec::new();

        for line in stdin.lock().lines() {
            let line = line?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                break;
            }
            sdp_lines.push(trimmed.to_string());
        }

        Ok(sdp_lines.join("\n"))
    }

    fn start_receiver_thread(
        &self,
        socket: Arc<UdpSocket>,
        peer_state: SharedPeerState,
        running: Arc<AtomicBool>,
        msg_tx: Sender<(std::net::SocketAddr, String)>,
    ) -> JoinHandle<()> {
        thread::spawn(move || {
            let mut buffer = [0u8; 1024];
            
            while running.load(Ordering::SeqCst) {
                match socket.recv_from(&mut buffer) {
                    Ok((size, addr)) => {
                        // STUN Binding Request - responder automáticamente
                        if size >= 20 && buffer[0] == 0x00 && buffer[1] == 0x01 {
                            let mut response = Vec::new();
                            response.extend_from_slice(&[0x01, 0x01]);
                            response.extend_from_slice(&[0x00, 0x00]);
                            response.extend_from_slice(&buffer[4..20]);
                            
                            if socket.send_to(&response, addr).is_ok() && 
                                let Ok(mut state) = peer_state.lock() && 
                                let Some(peer) = state.get_peer_by_addr(&addr) {
                                
                                let peer_id = peer.id.clone();
                                let was_active = peer.is_active;
                                let ice_ufrag = peer.ice_ufrag.clone();
                            
                                state.mark_active(&peer_id);
                                
                                if !was_active {
                                    println!("\n[ICE] Conexión establecida con '{}' ({})", 
                                        ice_ufrag, addr);
                                    print!("> ");
                                    let _ = io::stdout().flush();
                                }
                            }
                            continue;
                        }

                        // STUN Response
                        if size >= 20 && buffer[0] == 0x01 && buffer[1] == 0x01 && 
                            let Ok(mut state) = peer_state.lock() &&
                            let Some(peer) = state.get_peer_by_addr(&addr) {
                            
                            let peer_id = peer.id.clone();
                            let was_active = peer.is_active;
                            let ice_ufrag = peer.ice_ufrag.clone();

                            state.mark_active(&peer_id);

                            if !was_active {
                                println!("\n[ICE] Conexión establecida con '{}' ({})", 
                                    ice_ufrag, addr);
                                print!("> ");
                                let _ = io::stdout().flush();
                            }
                            continue;
                        }

                        // Keepalive
                        if size == 9 && &buffer[..9] == b"KEEPALIVE" &&
                            let Ok(mut state) = peer_state.lock() &&
                            let Some(peer) = state.get_peer_by_addr(&addr) {
                            
                            let peer_id = peer.id.clone();
                            state.update_last_seen(&peer_id);
                                
                            continue;
                        }

                        // Mensaje de aplicación
                        if let Ok(msg) = String::from_utf8(buffer[..size].to_vec()) {
                            let _ = msg_tx.send((addr, msg));
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock 
                           || e.kind() == std::io::ErrorKind::TimedOut => {
                        continue;
                    }
                    Err(_) => break,
                }
            }
        })
    }

    fn start_keepalive_thread(
        &self,
        socket: Arc<UdpSocket>,
        peer_state: SharedPeerState,
        running: Arc<AtomicBool>,
    ) -> JoinHandle<()> {
        thread::spawn(move || {
            let keepalive = b"KEEPALIVE";
            
            while running.load(Ordering::SeqCst) {
                thread::sleep(Duration::from_secs(5));
                
                if !running.load(Ordering::SeqCst) {
                    break;
                }
                
                if let Ok(state) = peer_state.lock() {
                    for peer in state.get_active_peers() {
                        let _ = socket.send_to(keepalive, peer.remote_addr);
                    }
                }
            }
        })
    }

    //Thread que intenta reconectar con peers inactivos
    fn start_reconnect_thread(
        &self,
        socket: Arc<UdpSocket>,
        peer_state: SharedPeerState,
        running: Arc<AtomicBool>,
    ) -> JoinHandle<()> {
        thread::spawn(move || {
            while running.load(Ordering::SeqCst) {
                thread::sleep(Duration::from_secs(10));
                
                if !running.load(Ordering::SeqCst) {
                    break;
                }
                
                // Obtener lista de peers inactivos
                let inactive_peers = {
                    if let Ok(state) = peer_state.lock() {
                        state.peers.values()
                            .filter(|p| !p.is_active)
                            .map(|p| (p.id.clone(), p.remote_addr))
                            .collect::<Vec<_>>()
                    } else {
                        continue;
                    }
                };

                // Intentar conectar con cada uno
                for (_peer_id, addr) in inactive_peers {
                    if let Ok(binding_request) = create_binding_request() {
                        let _ = socket.send_to(&binding_request, addr);
                    }
                }
            }
        })
    }

    fn start_cleanup_thread(
        &self,
        peer_state: SharedPeerState,
        running: Arc<AtomicBool>,
    ) -> JoinHandle<()> {
        thread::spawn(move || {
            while running.load(Ordering::SeqCst) {
                thread::sleep(Duration::from_secs(30));
                
                if !running.load(Ordering::SeqCst) {
                    break;
                }
                
                // Marcar como inactivos después de 60s sin respuesta
                if let Ok(mut state) = peer_state.lock() {
                    
                    let now = Instant::now();
                    for peer in state.peers.values_mut() {
                        if peer.is_active && now.duration_since(peer.last_seen) > Duration::from_secs(60) {
                            peer.is_active = false;
                            println!("\n[Sistema] Peer '{}' marcado como inactivo (sin respuesta)", peer.ice_ufrag);
                            print!("> ");
                            let _ = io::stdout().flush();
                        }
                    }
                }
            }
        })
    }

    fn start_display_thread(
        &self,
        peer_state: SharedPeerState,
        running: Arc<AtomicBool>,
        msg_rx: Receiver<(std::net::SocketAddr, String)>,
    ) -> JoinHandle<()> {
        thread::spawn(move || {
            while running.load(Ordering::SeqCst) {
                match msg_rx.recv_timeout(Duration::from_millis(100)) {
                    Ok((addr, msg)) => {
                        let peer_name = {
                            if let Ok(state) = peer_state.lock() {
                                state.get_peer_by_addr(&addr)
                                    .map(|p| p.ice_ufrag.clone())
                                    .unwrap_or_else(|| addr.to_string())
                            } else {
                                addr.to_string()
                            }
                        };
                        
                        print!("\r\x1B[K[{}] {}\n> ", peer_name, msg.trim_end());
                        let _ = io::stdout().flush();
                    }
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
        })
    }

    fn handle_command(
        &self,
        input: &str,
        socket: &Arc<UdpSocket>,
        peer_state: &SharedPeerState,
        running: &Arc<AtomicBool>,
    ) -> Result<(), Error> {
        if input == "/quit" || input == "/exit" {
            println!("Cerrando conexión...");
            running.store(false, Ordering::SeqCst);
            return Ok(());
        }

        if input == "/list" {
            let state = peer_state.lock()
                .map_err(|e| Error::CriticalIO(format!("Lock poisoned: {}", e)))?;
            
            println!("\n=== Peers ===");
            if state.peers.is_empty() {
                println!("No hay peers agregados. Usa /add para agregar uno.");
            } else {
                for peer in state.peers.values() {
                    let status = if peer.is_active { 
                        " ACTIVO" 
                    } else { 
                        " Inactivo (intentando reconectar...)" 
                    };
                    println!("  {} - {} ({})", status, peer.ice_ufrag, peer.remote_addr);
                }
            }
            println!("=============\n");
            return Ok(());
        }

        if let Some(rest) = input.strip_prefix("/to ") {
            let parts: Vec<&str> = rest.splitn(2, ' ').collect();
            if parts.len() != 2 {
                return Err(Error::InvalidMode("Uso: /to <ufrag> <mensaje>".to_string()));
            }

            let target_ufrag = parts[0];
            let message = parts[1];

            let state = peer_state.lock()
                .map_err(|e| Error::CriticalIO(format!("Lock poisoned: {}", e)))?;
            
            let peer_id = PeerId(target_ufrag.to_string());
            let peer = state.get_peer(&peer_id)
                .ok_or(Error::ConnectionFailed(format!("Peer '{}' no encontrado", target_ufrag)))?;

            if !peer.is_active {
                return Err(Error::ConnectionFailed(format!(
                    "Peer '{}' no está activo. El sistema está intentando reconectar...", 
                    target_ufrag
                )));
            }

            socket.send_to(message.as_bytes(), peer.remote_addr)
                .map_err(|e| Error::CriticalIO(format!("Error enviando: {}", e)))?;

            println!("[Enviado a {}]", target_ufrag);
            return Ok(());
        }

        if let Some(message) = input.strip_prefix("/broadcast ") {
            let state = peer_state.lock()
                .map_err(|e| Error::CriticalIO(format!("Lock poisoned: {}", e)))?;
            
            let active = state.get_active_peers();
            if active.is_empty() {
                return Err(Error::ConnectionFailed(
                    "No hay peers activos. Espera a que se establezcan las conexiones...".to_string()
                ));
            }

            for peer in &active {
                if let Err(e) = socket.send_to(message.as_bytes(), peer.remote_addr) {
                    eprintln!("[Advertencia] Error enviando a '{}': {}", peer.ice_ufrag, e);
                }
            }

            println!("[Broadcast enviado a {} peers]", active.len());
            return Ok(());
        }

        // Por defecto, broadcast
        let state = peer_state.lock()
            .map_err(|e| Error::CriticalIO(format!("Lock poisoned: {}", e)))?;
        
        let active = state.get_active_peers();
        if active.is_empty() {
            return Err(Error::ConnectionFailed(
                "No hay peers activos. Usa /add para agregar peers o espera a que se conecten".to_string()
            ));
        }

        for peer in active {
            if let Err(e) = socket.send_to(input.as_bytes(), peer.remote_addr) {
                eprintln!("[Advertencia] Error enviando a '{}': {}", peer.ice_ufrag, e);
            }
        }

        Ok(())
    }
}

fn create_binding_request() -> Result<Vec<u8>, Error> {
    let mut msg = Vec::new();
    msg.extend_from_slice(&[0x00, 0x01]);
    msg.extend_from_slice(&[0x00, 0x00]);
    msg.extend_from_slice(&[0x21, 0x12, 0xA4, 0x42]);
    let transaction_id = rand::generate_random_bytes::<12>();
    msg.extend_from_slice(&transaction_id);
    Ok(msg)
}

mod rand {
    use std::time::{SystemTime, UNIX_EPOCH};
    use std::sync::atomic::{AtomicU64, Ordering};
    
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    
    pub fn generate_random_bytes<const N: usize>() -> [u8; N] {
        let mut result = [0u8; N];
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let counter = COUNTER.fetch_add(1, Ordering::SeqCst);
        let ptr_addr = &result as *const _ as usize;
        let mut state = nanos.wrapping_add(counter as u128).wrapping_add(ptr_addr as u128);
        for (i, item) in result.iter_mut().enumerate().take(N) {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            *item = (state >> (i % 16 * 8)) as u8;
        }
        result
    }
}
