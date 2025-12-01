use std::{
    io::{Read, Write},
    net::TcpStream,
};

use native_tls::{TlsConnector, TlsStream};

use crate::{logger::Logger, server::protocol::{ServerMessage, UserStatus}};

pub struct ServerClient {
    stream: TlsStream<TcpStream>,
    buffer: Vec<u8>,
    logger: Logger,
}

impl ServerClient {
    pub fn connect(addr: &str, logger: Logger) -> std::io::Result<Self> {
        // Conectar via TCP primero
        let tcp_stream = TcpStream::connect(addr)?;

        // Configurar TLS para aceptar certificados auto-firmados (solo desarrollo)
        let connector = TlsConnector::builder()
            .danger_accept_invalid_certs(true)
            .build()
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

        // Realizar handshake TLS
        let tls_stream = connector
            .connect("localhost", tcp_stream)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

        logger.info(format!(
            "[Cliente] Conectado al servidor en {} (TLS habilitado)",
            addr
        ));

        Ok(ServerClient {
            stream: tls_stream,
            buffer: Vec::new(),
            logger,
        })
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

    /// Helper to try parsing a message from the internal buffer
    fn parse_from_buffer(&mut self) -> std::io::Result<Option<ServerMessage>> {
        if self.buffer.len() < 4 {
            return Ok(None);
        }

        let len_bytes = [
            self.buffer[0],
            self.buffer[1],
            self.buffer[2],
            self.buffer[3],
        ];
        let len = u32::from_be_bytes(len_bytes) as usize;

        if self.buffer.len() < 4 + len {
            return Ok(None);
        }

        // Extract message data
        let msg_data = self.buffer[4..4 + len].to_vec();

        // Remove consumed bytes
        self.buffer.drain(0..4 + len);

        // Parse
        let msg = ServerMessage::from_bytes(&msg_data)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;

        Ok(Some(msg))
    }

    /// Recibe un mensaje del servidor (bloqueante)
    pub fn receive_message(&mut self) -> std::io::Result<ServerMessage> {
        loop {
            // 1. Try to parse from existing buffer
            if let Some(msg) = self.parse_from_buffer()? {
                return Ok(msg);
            }

            // 2. Read more data (blocking)
            let mut temp_buf = [0u8; 1024];
            let n = self.stream.read(&mut temp_buf)?;
            if n == 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "Connection closed",
                ));
            }
            self.buffer.extend_from_slice(&temp_buf[..n]);
        }
    }

    /// Intenta recibir un mensaje sin bloquear
    pub fn try_receive_message(&mut self) -> std::io::Result<Option<ServerMessage>> {
        // 1. Try to parse from existing buffer first
        if let Some(msg) = self.parse_from_buffer()? {
            return Ok(Some(msg));
        }

        // 2. Read more data (non-blocking)
        self.stream.get_ref().set_nonblocking(true)?;

        let mut temp_buf = [0u8; 1024];
        loop {
            match self.stream.read(&mut temp_buf) {
                Ok(0) => {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::UnexpectedEof,
                        "Connection closed",
                    ))
                }
                Ok(n) => {
                    self.buffer.extend_from_slice(&temp_buf[..n]);
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    break; // No more data available right now
                }
                Err(e) => {
                    self.stream.get_ref().set_nonblocking(false)?;
                    return Err(e);
                }
            }
        }

        self.stream.get_ref().set_nonblocking(false)?;

        // 3. Try to parse again after reading
        self.parse_from_buffer()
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

    pub fn end_call(&mut self, username: &str, other_user: &str) -> std::io::Result<()> {
        self.send_message(&ServerMessage::EndCall {
            username: username.to_string(),
            other_user: other_user.to_string(),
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