use std::{
    collections::HashMap,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread,
};

//use serde::{Deserialize, Serialize};
use crate::server::protocol::{ServerMessage, UserStatus, UserInfo};

/* 
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum UserStatus {
    Available,
    Busy,
    Offline,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserInfo {
    pub username: String,
    pub status: UserStatus,
    pub sdp: Option<String>,
    pub stream: Option<String>,
}


#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ServerMessage {
    // Cliente -> Servidor
    Register { username: String, sdp: String },
    UpdateStatus { username: String, status: UserStatus },
    RequestCall { from: String, to: String },
    AcceptCall { from: String, to: String, sdp: String },
    RejectCall { from: String, to: String },
    EndCall { username: String },
    GetUserList,
    Disconnect { username: String },

    // Servidor -> Cliente
    UserListResponse { users: Vec<(String, UserStatus)> },
    CallRequest { from: String, sdp: String },
    CallAccepted { from: String, sdp: String },
    CallRejected { from: String },
    CallEnded { from: String },
    Error { message: String },
    Success { message: String },
}*/

// Estructura para mantener conexiones activas
/*struct ClientConnection {
    stream: TcpStream,
    username: String,
}*/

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

        /*let message: ServerMessage = match serde_json::from_slice(&buffer) {
            Ok(msg) => msg,
            Err(e) => {
                eprintln!("[Servidor] Error deserializando: {}", e);
                continue;
            }
        };*/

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

        if current_user.is_none() {
            break;
        }
    }

    // Limpiar estado del usuario al desconectar
    if let Some(username) = current_user {
        let mut users_guard = users.lock().unwrap();
        if let Some(user) = users_guard.get_mut(&username) {
            user.status = UserStatus::Offline;
            println!("[Servidor] Usuario '{}' desconectado", username);
        }
        
        // Remover conexión
        let mut conn_guard = connections.lock().unwrap();
        conn_guard.remove(&username);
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
        ServerMessage::Register { username, sdp } => {
            let mut users_guard = users.lock().unwrap();
            
            users_guard.insert(
                username.clone(),
                UserInfo {
                    username: username.clone(),
                    status: UserStatus::Available,
                    sdp: Some(sdp),
                    stream: Some(peer_addr.to_string()),
                },
            );

            *current_user = Some(username.clone());
            
            // Guardar conexión para notificaciones
            let mut conn_guard = connections.lock().unwrap();
            conn_guard.insert(username.clone(), stream.try_clone().unwrap());
            drop(conn_guard);
            
            println!("[Servidor] Usuario '{}' registrado", username);
            
            Some(ServerMessage::Success {
                message: "Registrado correctamente".to_string(),
            })
        }

        ServerMessage::UpdateStatus { username, status } => {
            let mut users_guard = users.lock().unwrap();
            
            if let Some(user) = users_guard.get_mut(&username) {
                user.status = status.clone();
                println!("[Servidor] Estado de '{}' actualizado a {:?}", username, status);
                
                Some(ServerMessage::Success {
                    message: "Estado actualizado".to_string(),
                })
            } else {
                Some(ServerMessage::Error {
                    message: "Usuario no encontrado".to_string(),
                })
            }
        }

        ServerMessage::GetUserList => {
            let users_guard = users.lock().unwrap();
            
            let user_list: Vec<(String, UserStatus)> = users_guard
                .values()
                .map(|u| (u.username.clone(), u.status.clone()))
                .collect();

            Some(ServerMessage::UserListResponse { users: user_list })
        }

        ServerMessage::RequestCall { from, to } => {
            let mut users_guard = users.lock().unwrap();
            
            // Verificar que el destinatario existe y está disponible
            if let Some(target_user) = users_guard.get(&to) {
                if matches!(target_user.status, UserStatus::Available) {
                    // Obtener el SDP del que llama
                    if let Some(caller) = users_guard.get(&from) {
                        let caller_sdp = caller.sdp.clone().unwrap_or_default();
                        
                        // Marcar ambos como ocupados
                        if let Some(u) = users_guard.get_mut(&from) {
                            u.status = UserStatus::Busy;
                        }
                        if let Some(u) = users_guard.get_mut(&to) {
                            u.status = UserStatus::Busy;
                        }

                        println!("[Servidor] Llamada de '{}' a '{}'", from, to);
                        
                        // Notificar al destinatario
                        drop(users_guard); // Liberar lock antes de enviar
                        let mut conn_guard = connections.lock().unwrap();
                        
                        if let Some(target_stream) = conn_guard.get_mut(&to) {
                            let notification = ServerMessage::CallRequest {
                                from: from.clone(),
                                sdp: caller_sdp,
                            };
                            
                            if send_message(target_stream, &notification).is_ok() {
                                println!("[Servidor] Notificación enviada a '{}'", to);
                            } else {
                                eprintln!("[Servidor] Error enviando notificación a '{}'", to);
                            }
                        } else {
                            eprintln!("[Servidor] No se encontró stream para '{}'", to);
                        }
                        
                        Some(ServerMessage::Success {
                            message: format!("Llamada iniciada a {}", to),
                        })
                    } else {
                        Some(ServerMessage::Error {
                            message: "Usuario origen no encontrado".to_string(),
                        })
                    }
                } else {
                    Some(ServerMessage::Error {
                        message: format!("Usuario {} no está disponible", to),
                    })
                }
            } else {
                Some(ServerMessage::Error {
                    message: format!("Usuario {} no encontrado", to),
                })
            }
        }

        ServerMessage::AcceptCall { from, to, sdp } => {
            println!("[Servidor] '{}' aceptó llamada de '{}'", to, from);
            
            let mut conn_guard = connections.lock().unwrap();
            
            if let Some(caller_stream) = conn_guard.get_mut(&from) {
                // Clonar stream para el hilo
                if let Ok(caller_stream_clone) = caller_stream.try_clone() {
                    let notification = ServerMessage::CallAccepted {
                        from: to.clone(),
                        sdp,
                    };

                    // HILO SEPARADO PARA NO BLOQUEAR
                    thread::spawn(move || {
                        let mut stream = caller_stream_clone;
                        if send_message(&mut stream, &notification).is_ok() {
                            println!("[Servidor] Notificación enviada a '{}' (Async)", from);
                        } else {
                            eprintln!("[Servidor] Error enviando notificación async a '{}'", from);
                        }
                    });
                } else {
                    eprintln!("[Servidor] Error clonando stream para '{}'", from);
                }
            }
            
            // Respuesta inmediata
            Some(ServerMessage::Success {
                message: "Llamada aceptada".to_string(),
            })
        }

        ServerMessage::RejectCall { from, to } => {
            println!("[Servidor] '{}' rechazó llamada de '{}'", to, from);
            
            // Liberar estados
            let mut users_guard = users.lock().unwrap();
            if let Some(u) = users_guard.get_mut(&from) {
                u.status = UserStatus::Available;
            }
            if let Some(u) = users_guard.get_mut(&to) {
                u.status = UserStatus::Available;
            }
            drop(users_guard);
            
            // Notificar al que llamó
            let mut conn_guard = connections.lock().unwrap();
            
            if let Some(caller_stream) = conn_guard.get_mut(&from) {
                let notification = ServerMessage::CallRejected {
                    from: to.clone(),
                };
                
                let _ = send_message(caller_stream, &notification);
            }
            
            Some(ServerMessage::Success {
                message: "Llamada rechazada".to_string(),
            })
        }

        ServerMessage::EndCall { username } => {
            let mut users_guard = users.lock().unwrap();
            
            if let Some(user) = users_guard.get_mut(&username) {
                user.status = UserStatus::Available;
                println!("[Servidor] Usuario '{}' terminó llamada", username);
                
                Some(ServerMessage::Success {
                    message: "Llamada finalizada".to_string(),
                })
            } else {
                Some(ServerMessage::Error {
                    message: "Usuario no encontrado".to_string(),
                })
            }
        }

        ServerMessage::Disconnect { username } => {
            let mut users_guard = users.lock().unwrap();
            
            if let Some(user) = users_guard.get_mut(&username) {
                user.status = UserStatus::Offline;
                println!("[Servidor] Usuario '{}' se desconectó", username);
            }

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

fn send_message(stream: &mut TcpStream, message: &ServerMessage) -> std::io::Result<()> {
    //let data = serde_json::to_vec(message)?;
    let data = message.to_bytes();
    let len = u32::try_from(data.len())
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "Message too large"))?;
    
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