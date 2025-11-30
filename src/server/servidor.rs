use std::{
    collections::HashMap,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        mpsc::{channel, Sender},
        Arc, Mutex,
    },
    thread,
    time::Duration,
};

use native_tls::{TlsAcceptor, TlsStream};

use crate::server::protocol::{ServerMessage, UserInfo, UserStatus};
use crate::server::storage;
use crate::server::tls_config;

pub struct Server {
    users: Arc<Mutex<HashMap<String, UserInfo>>>,
    connections: Arc<Mutex<HashMap<String, Sender<ServerMessage>>>>,
    listener: TcpListener,
    tls_acceptor: Arc<TlsAcceptor>,
}

impl Server {
    pub fn new(addr: &str) -> std::io::Result<Self> {
        let listener = TcpListener::bind(addr)?;
        println!("[Servidor] Escuchando en {}", addr);

        // Cargar configuración TLS
        let tls_acceptor = tls_config::create_tls_acceptor("certs/cert.pem", "certs/key.pem")
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;

        println!("[Servidor] TLS habilitado");

        Ok(Server {
            users: Arc::new(Mutex::new(HashMap::new())),
            connections: Arc::new(Mutex::new(HashMap::new())),
            listener,
            tls_acceptor: Arc::new(tls_acceptor),
        })
    }

    pub fn start(&self) -> std::io::Result<()> {
        for stream in self.listener.incoming() {
            match stream {
                Ok(tcp_stream) => {
                    let users = self.users.clone();
                    let connections = self.connections.clone();
                    let acceptor = self.tls_acceptor.clone();

                    thread::spawn(move || {
                        // Realizar handshake TLS
                        match acceptor.accept(tcp_stream) {
                            Ok(tls_stream) => {
                                if let Err(e) = handle_client(tls_stream, users, connections) {
                                    eprintln!("[Servidor] Error manejando cliente: {}", e);
                                }
                            }
                            Err(e) => {
                                eprintln!("[Servidor] Error en handshake TLS: {}", e);
                            }
                        }
                    });
                }
                Err(e) => {
                    eprintln!("[Servidor] Error aceptando conexión: {}", e);
                }
            }
        }
        Ok(())
    }
}

fn handle_client(
    mut stream: TlsStream<TcpStream>,
    users: Arc<Mutex<HashMap<String, UserInfo>>>,
    connections: Arc<Mutex<HashMap<String, Sender<ServerMessage>>>>,
) -> std::io::Result<()> {
    let peer_addr = stream.get_ref().peer_addr()?;
    println!("[Servidor] Nueva conexión desde: {}", peer_addr);

    // Crear channel para este cliente
    let (tx, rx) = channel::<ServerMessage>();

    // Configurar stream como no bloqueante
    if let Err(e) = stream.get_ref().set_nonblocking(true) {
        eprintln!("[Servidor] Error setting non-blocking: {}", e);
        return Ok(());
    }

    // Buffer interno para lecturas parciales
    let mut buffer = Vec::new();
    let mut temp_buf = [0u8; 2048];
    let mut current_user: Option<String> = None;

    // Loop principal (Single Thread)
    loop {
        // 1. Intentar LEER del socket (Non-blocking)
        match stream.read(&mut temp_buf) {
            Ok(0) => {
                // Conexión cerrada
                break;
            }
            Ok(n) => {
                buffer.extend_from_slice(&temp_buf[..n]);

                // Intentar procesar mensajes completos del buffer
                loop {
                    if buffer.len() < 4 {
                        break;
                    }

                    let len_bytes = [buffer[0], buffer[1], buffer[2], buffer[3]];
                    let len = u32::from_be_bytes(len_bytes) as usize;

                    if buffer.len() < 4 + len {
                        break; // Mensaje incompleto
                    }

                    // Extraer mensaje
                    let msg_data = buffer[4..4 + len].to_vec();
                    buffer.drain(0..4 + len);

                    match ServerMessage::from_bytes(&msg_data) {
                        Ok(message) => {
                            let response = process_message(
                                message,
                                &users,
                                &connections,
                                &mut current_user,
                                &peer_addr,
                                &tx,
                            );

                            if let Some(resp) = response {
                                if send_message(&mut stream, &resp).is_err() {
                                    return Ok(()); // Error enviando, cerrar
                                }
                            }
                        }
                        Err(e) => {
                            eprintln!("[Servidor] Error deserializando: {}", e);
                            // Si falla deserialización, probablemente deberíamos cerrar o limpiar buffer
                            // Por ahora seguimos
                        }
                    }
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                // No hay datos, continuar
            }
            Err(e) => {
                eprintln!("[Servidor] Error leyendo: {}", e);
                break;
            }
        }

        // 2. Intentar ENVIAR notificaciones pendientes (Non-blocking)
        while let Ok(msg) = rx.try_recv() {
            if send_message(&mut stream, &msg).is_err() {
                return Ok(()); // Error enviando, cerrar
            }
        }

        // 3. Pequeña pausa para no quemar CPU
        thread::sleep(Duration::from_millis(5));
    }

    if let Some(username) = current_user {
        println!("[Servidor] Usuario '{}' desconectado", username);

        {
            let mut users_guard = users.lock().unwrap();
            users_guard.remove(&username);
        }

        {
            let mut conn_guard = connections.lock().unwrap();
            conn_guard.remove(&username);
        }

        broadcast_user_list(&users, &connections);
    }

    Ok(())
}

fn process_message(
    message: ServerMessage,
    users: &Arc<Mutex<HashMap<String, UserInfo>>>,
    connections: &Arc<Mutex<HashMap<String, Sender<ServerMessage>>>>,
    current_user: &mut Option<String>,
    peer_addr: &std::net::SocketAddr,
    stream: &Sender<ServerMessage>,
) -> Option<ServerMessage> {
    match message {
        ServerMessage::Register { username, password } => {
            if storage::check_credentials_exist(&username) {
                return Some(ServerMessage::Error {
                    message: "El usuario ya existe".to_string(),
                });
            }

            match storage::save_credentials(&username, &password) {
                Ok(_) => {
                    println!("[Servidor] Nuevo usuario registrado: {}", username);
                    broadcast_user_list(users, connections);
                    Some(ServerMessage::Success {
                        message: "Registro exitoso".to_string(),
                    })
                }
                Err(e) => Some(ServerMessage::Error {
                    message: format!("Error interno: {}", e),
                }),
            }
        }

        ServerMessage::Login {
            username,
            password,
            sdp,
        } => {
            if storage::validate_credentials(&username, &password) {
                let mut users_guard = users.lock().unwrap();
                if users_guard.contains_key(&username) {
                    return Some(ServerMessage::Error {
                        message: "Sesión ya activa".to_string(),
                    });
                }

                users_guard.insert(
                    username.clone(),
                    UserInfo {
                        username: username.clone(),
                        status: UserStatus::Available,
                        sdp: Some(sdp),
                        stream: Some(peer_addr.to_string()),
                    },
                );
                drop(users_guard);

                *current_user = Some(username.clone());

                // Registrar el sender del channel en connections
                let mut conn_guard = connections.lock().unwrap();
                conn_guard.insert(username.clone(), stream.clone());
                drop(conn_guard);

                println!("[Servidor] Login exitoso: {}", username);

                broadcast_user_list(users, connections);

                Some(ServerMessage::Success {
                    message: "Login exitoso".to_string(),
                })
            } else {
                Some(ServerMessage::Error {
                    message: "Credenciales inválidas".to_string(),
                })
            }
        }

        ServerMessage::UpdateStatus { username, status } => {
            let mut users_guard = users.lock().unwrap();
            if let Some(user) = users_guard.get_mut(&username) {
                user.status = status;
                drop(users_guard);

                broadcast_user_list(users, connections);

                Some(ServerMessage::Success {
                    message: "Estado actualizado".to_string(),
                })
            } else {
                Some(ServerMessage::Error {
                    message: "Usuario no logueado".to_string(),
                })
            }
        }

        ServerMessage::GetUserList => {
            let list = build_full_user_list(users);
            Some(ServerMessage::UserListResponse { users: list })
        }

        ServerMessage::RequestCall { from, to } => {
            let mut users_guard = users.lock().unwrap();

            if let Some(target_user) = users_guard.get(&to) {
                if matches!(target_user.status, UserStatus::Available) {
                    if let Some(caller) = users_guard.get(&from) {
                        let caller_sdp = caller.sdp.clone().unwrap_or_default();

                        if let Some(u) = users_guard.get_mut(&from) {
                            u.status = UserStatus::Busy;
                        }
                        if let Some(u) = users_guard.get_mut(&to) {
                            u.status = UserStatus::Busy;
                        }

                        drop(users_guard);

                        let conn_guard = connections.lock().unwrap();
                        if let Some(target_sender) = conn_guard.get(&to) {
                            let notification = ServerMessage::CallRequest {
                                from: from.clone(),
                                sdp: caller_sdp,
                            };
                            // Enviar al channel del target
                            let _ = target_sender.send(notification);
                        }
                        drop(conn_guard);

                        broadcast_user_list(users, connections);

                        Some(ServerMessage::Success {
                            message: format!("Llamando a {}", to),
                        })
                    } else {
                        Some(ServerMessage::Error {
                            message: "Error interno".to_string(),
                        })
                    }
                } else {
                    Some(ServerMessage::Error {
                        message: "Usuario ocupado".to_string(),
                    })
                }
            } else {
                Some(ServerMessage::Error {
                    message: "Usuario no disponible".to_string(),
                })
            }
        }

        ServerMessage::AcceptCall { from, to, sdp } => {
            let conn_guard = connections.lock().unwrap();
            if let Some(caller_sender) = conn_guard.get(&from) {
                let notification = ServerMessage::CallAccepted {
                    from: to.clone(),
                    sdp,
                };
                // Enviar al channel del caller
                let _ = caller_sender.send(notification);
            }
            Some(ServerMessage::Success {
                message: "Llamada aceptada".to_string(),
            })
        }

        ServerMessage::RejectCall { from, to } => {
            let mut users_guard = users.lock().unwrap();
            if let Some(u) = users_guard.get_mut(&from) {
                u.status = UserStatus::Available;
            }
            if let Some(u) = users_guard.get_mut(&to) {
                u.status = UserStatus::Available;
            }
            drop(users_guard);

            let conn_guard = connections.lock().unwrap();
            if let Some(caller_sender) = conn_guard.get(&from) {
                let _ = caller_sender.send(ServerMessage::CallRejected { from: to.clone() });
            }
            drop(conn_guard);

            broadcast_user_list(users, connections);

            Some(ServerMessage::Success {
                message: "Llamada rechazada".to_string(),
            })
        }

        ServerMessage::EndCall {
            username,
            other_user,
        } => {
            let mut users_guard = users.lock().unwrap();

            // Liberar al que cortó
            if let Some(user) = users_guard.get_mut(&username) {
                user.status = UserStatus::Available;
            }

            // Liberar al otro
            if let Some(user) = users_guard.get_mut(&other_user) {
                user.status = UserStatus::Available;
            }

            drop(users_guard);

            // Notificar al otro que la llamada terminó
            let conn_guard = connections.lock().unwrap();
            if let Some(other_sender) = conn_guard.get(&other_user) {
                let _ = other_sender.send(ServerMessage::CallEnded {
                    from: username.clone(),
                });
            }
            drop(conn_guard);

            broadcast_user_list(users, connections);

            Some(ServerMessage::Success {
                message: "Llamada finalizada".to_string(),
            })
        }

        ServerMessage::Disconnect { username } => {
            *current_user = None;
            Some(ServerMessage::Success {
                message: "Desconectado".to_string(),
            })
        }

        _ => Some(ServerMessage::Error {
            message: "Mensaje no soportado".to_string(),
        }),
    }
}

fn build_full_user_list(
    users: &Arc<Mutex<HashMap<String, UserInfo>>>,
) -> Vec<(String, UserStatus)> {
    let all_usernames = storage::get_all_usernames();
    let users_guard = users.lock().unwrap();

    let mut final_list = Vec::new();

    for u_name in all_usernames {
        let status = if let Some(info) = users_guard.get(&u_name) {
            info.status
        } else {
            UserStatus::Offline
        };
        final_list.push((u_name, status));
    }
    final_list
}

fn broadcast_user_list(
    users: &Arc<Mutex<HashMap<String, UserInfo>>>,
    connections: &Arc<Mutex<HashMap<String, Sender<ServerMessage>>>>,
) {
    {
        let conn_guard = connections.lock().unwrap();
        if conn_guard.is_empty() {
            return;
        }
    }

    let list = build_full_user_list(users);
    let message = ServerMessage::UserListResponse { users: list };

    let conn_guard = connections.lock().unwrap();

    if !conn_guard.is_empty() {
        for (username, sender) in conn_guard.iter() {
            // Enviar mensaje a través del channel
            if sender.send(message.clone()).is_err() {
                eprintln!("[Broadcast] Error enviando actualización a {}", username);
            }
        }
        println!(
            "[Servidor] Broadcast enviado a {} clientes",
            conn_guard.len()
        );
    }
}

fn send_message(stream: &mut TlsStream<TcpStream>, message: &ServerMessage) -> std::io::Result<()> {
    let data = message.to_bytes();
    let len = u32::try_from(data.len())
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "Mensaje muy grande"))?;

    stream.write_all(&len.to_be_bytes())?;
    stream.write_all(&data)?;
    stream.flush()?;
    Ok(())
}

/*
// Cliente para conectarse al servidor
pub struct ServerClient {
    stream: TcpStream,
}

impl ServerClient {
    pub fn connect(addr: &str) -> std::io::Result<Self> {
        let stream = TcpStream::connect(addr)?;
        stream.set_nonblocking(false)?; // Asegurar modo bloqueante
        println!("[Cliente] Conectado al servidor en {}", addr);

        Ok(ServerClient { stream })
    }

    pub fn send_message(&mut self, message: &ServerMessage) -> std::io::Result<()> {
        let data = serde_json::to_vec(message)?;
        let len = u32::try_from(data.len())
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "Message too large"))?;

        self.stream.write_all(&len.to_be_bytes())?;
        self.stream.write_all(&data)?;
        self.stream.flush()?;

        Ok(())
    }

    pub fn receive_message(&mut self) -> std::io::Result<ServerMessage> {
        let mut len_bytes = [0u8; 4];
        self.stream.read_exact(&mut len_bytes)?;

        let len = u32::from_be_bytes(len_bytes) as usize;
        let mut buffer = vec![0u8; len];

        self.stream.read_exact(&mut buffer)?;

        serde_json::from_slice(&buffer)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }

    pub fn try_receive_message(&mut self) -> std::io::Result<Option<ServerMessage>> {
        // Temporalmente hacer no bloqueante
        self.stream.set_nonblocking(true)?;

        let result = match self.receive_message() {
            Ok(msg) => Ok(Some(msg)),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(None),
            Err(e) => Err(e),
        };

        // Restaurar a bloqueante
        self.stream.set_nonblocking(false)?;

        result
    }

    pub fn register(&mut self, username: &str, sdp: &str) -> std::io::Result<()> {
        self.send_message(&ServerMessage::Register {
            username: username.to_string(),
            sdp: sdp.to_string(),
        })?;

        let response = self.receive_message()?;
        match response {
            ServerMessage::Success { .. } => Ok(()),
            ServerMessage::Error { message } => {
                Err(std::io::Error::new(std::io::ErrorKind::Other, message))
            }
            _ => Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                "Respuesta inesperada",
            )),
        }
    }

    pub fn get_user_list(&mut self) -> std::io::Result<Vec<(String, UserStatus)>> {
        self.send_message(&ServerMessage::GetUserList)?;

        let response = self.receive_message()?;
        match response {
            ServerMessage::UserListResponse { users } => Ok(users),
            ServerMessage::Error { message } => {
                Err(std::io::Error::new(std::io::ErrorKind::Other, message))
            }
            _ => Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                "Respuesta inesperada",
            )),
        }
    }

    pub fn request_call(&mut self, from: &str, to: &str) -> std::io::Result<()> {
        self.send_message(&ServerMessage::RequestCall {
            from: from.to_string(),
            to: to.to_string(),
        })?;

        let response = self.receive_message()?;
        match response {
            ServerMessage::Success { .. } => Ok(()),
            ServerMessage::Error { message } => {
                Err(std::io::Error::new(std::io::ErrorKind::Other, message))
            }
            _ => Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                "Respuesta inesperada",
            )),
        }
    }

    pub fn accept_call(&mut self, from: &str, to: &str, sdp: &str) -> std::io::Result<()> {
        self.send_message(&ServerMessage::AcceptCall {
            from: from.to_string(),
            to: to.to_string(),
            sdp: sdp.to_string(),
        })?;

        let response = self.receive_message()?;
        match response {
            ServerMessage::Success { .. } => Ok(()),
            ServerMessage::Error { message } => {
                Err(std::io::Error::new(std::io::ErrorKind::Other, message))
            }
            _ => Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                "Respuesta inesperada",
            )),
        }
    }

    pub fn reject_call(&mut self, from: &str, to: &str) -> std::io::Result<()> {
        self.send_message(&ServerMessage::RejectCall {
            from: from.to_string(),
            to: to.to_string(),
        })?;

        let response = self.receive_message()?;
        match response {
            ServerMessage::Success { .. } => Ok(()),
            ServerMessage::Error { message } => {
                Err(std::io::Error::new(std::io::ErrorKind::Other, message))
            }
            _ => Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                "Respuesta inesperada",
            )),
        }
    }

    pub fn end_call(&mut self, username: &str) -> std::io::Result<()> {
        self.send_message(&ServerMessage::EndCall {
            username: username.to_string(),
        })?;

        let response = self.receive_message()?;
        match response {
            ServerMessage::Success { .. } => Ok(()),
            ServerMessage::Error { message } => {
                Err(std::io::Error::new(std::io::ErrorKind::Other, message))
            }
            _ => Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                "Respuesta inesperada",
            )),
        }
    }

    pub fn disconnect(&mut self, username: &str) -> std::io::Result<()> {
        self.send_message(&ServerMessage::Disconnect {
            username: username.to_string(),
        })?;

        Ok(())
    }
}*/
