use std::{
    io::{Read, Write},
    net::TcpStream,
};

use crate::server::protocol::{ServerMessage, UserStatus};

pub struct ServerClient {
    stream: TcpStream,
}

impl ServerClient {
    pub fn connect(addr: &str) -> std::io::Result<Self> {
        let stream = TcpStream::connect(addr)?;
        stream.set_nonblocking(false)?;
        println!("[Cliente] Conectado al servidor en {}", addr);

        Ok(ServerClient { stream })
    }

    /// Envía un mensaje al servidor (Protocolo Binario)
    pub fn send_message(&mut self, message: &ServerMessage) -> std::io::Result<()> {
        let data = message.to_bytes();
        let len = u32::try_from(data.len()).map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, "Message too large")
        })?;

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

        ServerMessage::from_bytes(&buffer)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }

    /// Intenta recibir un mensaje sin bloquear
    pub fn try_receive_message(&mut self) -> std::io::Result<Option<ServerMessage>> {
        self.stream.set_nonblocking(true)?;

        let result = match self.receive_message() {
            Ok(msg) => Ok(Some(msg)),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(None),
            Err(e) => Err(e),
        };

        self.stream.set_nonblocking(false)?;

        result
    }

    // ===== API de Alto Nivel =====

    pub fn register(&mut self, username: &str, password: &str) -> std::io::Result<()> {
        self.send_message(&ServerMessage::Register {
            username: username.to_string(),
            password: password.to_string(),
        })?;

        loop {
            match self.receive_message()? {
                ServerMessage::Success { .. } => return Ok(()),
                ServerMessage::Error { message } => {
                    return Err(std::io::Error::new(std::io::ErrorKind::Other, message))
                }
                _ => continue,
            }
        }
    }

    pub fn login(&mut self, username: &str, password: &str, sdp: &str) -> std::io::Result<()> {
        self.send_message(&ServerMessage::Login {
            username: username.to_string(),
            password: password.to_string(),
            sdp: sdp.to_string(),
        })?;

        loop {
            match self.receive_message()? {
                ServerMessage::Success { .. } => return Ok(()),
                ServerMessage::Error { message } => {
                    return Err(std::io::Error::new(std::io::ErrorKind::Other, message))
                }
                _ => continue,
            }
        }
    }

    pub fn get_user_list(&mut self) -> std::io::Result<Vec<(String, UserStatus)>> {
        self.send_message(&ServerMessage::GetUserList)?;

        loop {
            match self.receive_message()? {
                ServerMessage::UserListResponse { users } => return Ok(users),
                ServerMessage::Error { message } => {
                    return Err(std::io::Error::new(std::io::ErrorKind::Other, message))
                }
                _ => continue,
            }
        }
    }

    pub fn request_call(&mut self, from: &str, to: &str) -> std::io::Result<()> {
        self.send_message(&ServerMessage::RequestCall {
            from: from.to_string(),
            to: to.to_string(),
        })?;

        loop {
            match self.receive_message()? {
                ServerMessage::Success { .. } => return Ok(()),
                ServerMessage::Error { message } => {
                    return Err(std::io::Error::new(std::io::ErrorKind::Other, message))
                }
                _ => continue,
            }
        }
    }

    pub fn accept_call(&mut self, from: &str, to: &str, sdp: &str) -> std::io::Result<()> {
        self.send_message(&ServerMessage::AcceptCall {
            from: from.to_string(),
            to: to.to_string(),
            sdp: sdp.to_string(),
        })?;

        loop {
            match self.receive_message()? {
                ServerMessage::Success { .. } => return Ok(()),
                ServerMessage::Error { message } => {
                    return Err(std::io::Error::new(std::io::ErrorKind::Other, message))
                }
                _ => continue,
            }
        }
    }

    pub fn reject_call(&mut self, from: &str, to: &str) -> std::io::Result<()> {
        self.send_message(&ServerMessage::RejectCall {
            from: from.to_string(),
            to: to.to_string(),
        })?;

        loop {
            match self.receive_message()? {
                ServerMessage::Success { .. } => return Ok(()),
                ServerMessage::Error { message } => {
                    return Err(std::io::Error::new(std::io::ErrorKind::Other, message))
                }
                _ => continue,
            }
        }
    }

    pub fn end_call(&mut self, username: &str) -> std::io::Result<()> {
        self.send_message(&ServerMessage::EndCall {
            username: username.to_string(),
        })?;

        loop {
            match self.receive_message()? {
                ServerMessage::Success { .. } => return Ok(()),
                ServerMessage::Error { message } => {
                    return Err(std::io::Error::new(std::io::ErrorKind::Other, message))
                }
                _ => continue,
            }
        }
    }

    pub fn disconnect(&mut self, username: &str) -> std::io::Result<()> {
        self.send_message(&ServerMessage::Disconnect {
            username: username.to_string(),
        })?;

        Ok(())
    }

    pub fn update_status(&mut self, username: &str, status: UserStatus) -> std::io::Result<()> {
        self.send_message(&ServerMessage::UpdateStatus {
            username: username.to_string(),
            status,
        })?;

        loop {
            match self.receive_message()? {
                ServerMessage::Success { .. } => return Ok(()),
                ServerMessage::Error { message } => {
                    return Err(std::io::Error::new(std::io::ErrorKind::Other, message))
                }
                _ => continue,
            }
        }
    }
}
