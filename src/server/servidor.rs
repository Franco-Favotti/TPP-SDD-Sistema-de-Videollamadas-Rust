use std::{
    collections::HashMap,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread,
};

use crate::server::protocol::{ServerMessage, UserInfo, UserStatus};
use crate::server::storage;

pub struct Server {
    users: Arc<Mutex<HashMap<String, UserInfo>>>,
    connections: Arc<Mutex<HashMap<String, TcpStream>>>,
    listener: TcpListener,
}

impl Server {
    pub fn new(addr: &str) -> std::io::Result<Self> {
        let listener = TcpListener::bind(addr)?;
        println!("[Servidor] Escuchando en {}", addr);

        Ok(Server {
            users: Arc::new(Mutex::new(HashMap::new())),
            connections: Arc::new(Mutex::new(HashMap::new())),
            listener,
        })
    }

    pub fn start(&self) -> std::io::Result<()> {
        for stream in self.listener.incoming() {
            match stream {
                Ok(stream) => {
                    let users = self.users.clone();
                    let connections = self.connections.clone();
                    thread::spawn(move || {
                        if let Err(e) = handle_client(stream, users, connections) {
                            eprintln!("[Servidor] Error manejando cliente: {}", e);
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
    mut stream: TcpStream,
    users: Arc<Mutex<HashMap<String, UserInfo>>>,
    connections: Arc<Mutex<HashMap<String, TcpStream>>>,
) -> std::io::Result<()> {
    let peer_addr = stream.peer_addr()?;
    println!("[Servidor] Nueva conexión desde: {}", peer_addr);

    let mut current_user: Option<String> = None;

    loop {
        let mut len_bytes = [0u8; 4];
        if stream.read_exact(&mut len_bytes).is_err() {
            break;
        }

        let len = u32::from_be_bytes(len_bytes) as usize;
        let mut buffer = vec![0u8; len];

        if stream.read_exact(&mut buffer).is_err() {
            break;
        }

        let message: ServerMessage = match ServerMessage::from_bytes(&buffer) {
            Ok(msg) => msg,
            Err(e) => {
                eprintln!("[Servidor] Error deserializando: {}", e);
                continue;
            }
        };

        let response = process_message(
            message,
            &users,
            &connections,
            &mut current_user,
            &peer_addr,
            &mut stream,
        );

        if let Some(resp) = response {
            if send_message(&mut stream, &resp).is_err() {
                break;
            }
        }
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
    connections: &Arc<Mutex<HashMap<String, TcpStream>>>,
    current_user: &mut Option<String>,
    peer_addr: &std::net::SocketAddr,
    stream: &mut TcpStream,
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

                let mut conn_guard = connections.lock().unwrap();
                if let Ok(stream_clone) = stream.try_clone() {
                    conn_guard.insert(username.clone(), stream_clone);
                }
                drop(conn_guard);

                println!("[Servidor] Login exitoso: {}", username);

                let _ = send_message(
                    stream,
                    &ServerMessage::Success {
                        message: "Login exitoso".to_string(),
                    },
                );

                broadcast_user_list(users, connections);

                None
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

                let _ = send_message(
                    stream,
                    &ServerMessage::Success {
                        message: "Estado actualizado".to_string(),
                    },
                );

                broadcast_user_list(users, connections);

                None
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

                        let mut conn_guard = connections.lock().unwrap();
                        if let Some(target_stream) = conn_guard.get_mut(&to) {
                            let notification = ServerMessage::CallRequest {
                                from: from.clone(),
                                sdp: caller_sdp,
                            };
                            let _ = send_message(target_stream, &notification);
                        }
                        drop(conn_guard);

                        let _ = send_message(
                            stream,
                            &ServerMessage::Success {
                                message: format!("Llamando a {}", to),
                            },
                        );

                        broadcast_user_list(users, connections);

                        None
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
            let mut conn_guard = connections.lock().unwrap();
            if let Some(caller_stream) = conn_guard.get_mut(&from) {
                if let Ok(mut stream_clone) = caller_stream.try_clone() {
                    let notification = ServerMessage::CallAccepted {
                        from: to.clone(),
                        sdp,
                    };
                    thread::spawn(move || {
                        let _ = send_message(&mut stream_clone, &notification);
                    });
                }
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

            let mut conn_guard = connections.lock().unwrap();
            if let Some(caller_stream) = conn_guard.get_mut(&from) {
                let _ = send_message(
                    caller_stream,
                    &ServerMessage::CallRejected { from: to.clone() },
                );
            }
            drop(conn_guard);

            let _ = send_message(
                stream,
                &ServerMessage::Success {
                    message: "Llamada rechazada".to_string(),
                },
            );

            broadcast_user_list(users, connections);

            None
        }

        ServerMessage::EndCall { username } => {
            let mut users_guard = users.lock().unwrap();
            if let Some(user) = users_guard.get_mut(&username) {
                user.status = UserStatus::Available;
                drop(users_guard);

                let _ = send_message(
                    stream,
                    &ServerMessage::Success {
                        message: "Llamada finalizada".to_string(),
                    },
                );

                broadcast_user_list(users, connections);

                None
            } else {
                Some(ServerMessage::Error {
                    message: "Usuario no encontrado".to_string(),
                })
            }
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
    connections: &Arc<Mutex<HashMap<String, TcpStream>>>,
) {
    {
        let conn_guard = connections.lock().unwrap();
        if conn_guard.is_empty() {
            return;
        }
    }

    let list = build_full_user_list(users);
    let message = ServerMessage::UserListResponse { users: list };

    let data = message.to_bytes();
    let len_bytes = (data.len() as u32).to_be_bytes();

    let mut conn_guard = connections.lock().unwrap();

    if !conn_guard.is_empty() {
        for (username, stream) in conn_guard.iter_mut() {
            if let Err(e) = stream
                .write_all(&len_bytes)
                .and_then(|_| stream.write_all(&data))
                .and_then(|_| stream.flush())
            {
                eprintln!(
                    "[Broadcast] Error enviando actualización a {}: {}",
                    username, e
                );
            }
        }
        println!(
            "[Servidor] Broadcast enviado a {} clientes",
            conn_guard.len()
        );
    }
}

fn send_message(stream: &mut TcpStream, message: &ServerMessage) -> std::io::Result<()> {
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
