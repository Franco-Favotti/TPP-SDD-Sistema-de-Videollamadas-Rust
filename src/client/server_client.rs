use std::{
    io::{Read, Write},
    net::TcpStream,
};

use crate::server::protocol::{ServerMessage, UserStatus};


/// Cliente para conectarse al servidor de señalización
pub struct ServerClient {
    stream: TcpStream,
}

impl ServerClient {
    /// Conecta al servidor de señalización
    pub fn connect(addr: &str) -> std::io::Result<Self> {
        let stream = TcpStream::connect(addr)?;
        stream.set_nonblocking(false)?; // Modo bloqueante
        println!("[Cliente] Conectado al servidor en {}", addr);
        
        Ok(ServerClient { stream })
    }

    /// Envía un mensaje al servidor
    pub fn send_message(&mut self, message: &ServerMessage) -> std::io::Result<()> {
        //let data = serde_json::to_vec(message)?;
        let data = message.to_bytes();
        let len = u32::try_from(data.len())
            .map_err(|_| std::io::Error::new(
                std::io::ErrorKind::InvalidData, 
                "Message too large"
            ))?;
        
        self.stream.write_all(&len.to_be_bytes())?;
        self.stream.write_all(&data)?;
        self.stream.flush()?;
        
        Ok(())
    }

    /// Recibe un mensaje del servidor (bloqueante)
    pub fn receive_message(&mut self) -> std::io::Result<ServerMessage> {
        let mut len_bytes = [0u8; 4];
        self.stream.read_exact(&mut len_bytes)?;
        let len = u32::from_be_bytes(len_bytes) as usize;
        let mut buffer = vec![0u8; len];
        
        self.stream.read_exact(&mut buffer)?;
        
        //serde_json::from_slice(&buffer)
        //    .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    
        ServerMessage::from_bytes(&buffer).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }

    /// Intenta recibir un mensaje sin bloquear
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

    // ===== API de Alto Nivel =====

    /// Registra un usuario en el servidor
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

    /// Obtiene la lista de usuarios conectados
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

    /// Solicita una llamada a otro usuario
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

    /// Acepta una llamada entrante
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

    /// Rechaza una llamada entrante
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

    /// Finaliza una llamada activa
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

    /// Desconecta del servidor
    pub fn disconnect(&mut self, username: &str) -> std::io::Result<()> {
        self.send_message(&ServerMessage::Disconnect {
            username: username.to_string(),
        })?;
        
        Ok(())
    }

    /// Actualiza el estado del usuario
    pub fn update_status(&mut self, username: &str, status: UserStatus) -> std::io::Result<()> {
        self.send_message(&ServerMessage::UpdateStatus {
            username: username.to_string(),
            status,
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
}