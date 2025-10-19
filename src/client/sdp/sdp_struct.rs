use std::{
    fmt,
    net::{IpAddr, SocketAddr},
};

#[derive(Debug, Clone)]
pub struct IceCandidate {
    pub foundation: String,
    pub component_id: u32,
    pub transport: String,
    pub priority: u64,
    pub address: IpAddr,
    pub port: u16,
    pub typ: String,
}

#[derive(Debug, Clone, Default)]
pub struct Sdp {
    pub version: u32,
    pub origin_username: String,
    pub session_id: String,
    pub session_version: String,
    pub origin_ip: String,
    pub session_name: String,
    pub start_time: String,
    pub stop_time: String,
    pub media_type: String,
    pub media_port: u16,
    pub media_proto: String,
    pub media_fmt: String,
    pub connection_address: String,
    pub ice_ufrag: String,
    pub ice_pwd: String,
    pub ice_options: Vec<String>,
    pub candidates: Vec<IceCandidate>,
}

impl Sdp {
    pub fn generate(port: u16, username: &str) -> Self {
        use std::time::{SystemTime, UNIX_EPOCH};

        let session_id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs().to_string())
            .unwrap_or_else(|_| "0".to_string());

        let ice_ufrag = format!("user_{}", username);
        let ice_pwd = format!("pass_{}", session_id);

        Sdp {
            version: 0,
            origin_username: username.to_string(),
            session_id: session_id.clone(),
            session_version: "1".to_string(),
            origin_ip: "127.0.0.1".to_string(),
            session_name: format!("Peer {}", username),
            start_time: "0".to_string(),
            stop_time: "0".to_string(),
            media_type: "application".to_string(),
            media_port: port,
            media_proto: "UDP".to_string(),
            media_fmt: "0".to_string(),
            connection_address: "127.0.0.1".to_string(),
            ice_ufrag,
            ice_pwd,
            ice_options: vec!["trickle".to_string()],
            candidates: vec![IceCandidate {
                foundation: "1".to_string(),
                component_id: 1,
                transport: "UDP".to_string(),
                priority: 2130706431,
                address: "127.0.0.1".parse().unwrap(),
                port,
                typ: "host".to_string(),
            }],
        }
    }

    pub fn get_candidate_addr(&self) -> Option<SocketAddr> {
        self.candidates
            .first()
            .map(|c| SocketAddr::new(c.address, c.port))
    }

    pub fn set_candidate_port(&mut self, port: u16) {
        if let Some(candidate) = self.candidates.first_mut() {
            candidate.port = port;
        } else {
            // Si no hay candidatos, crear uno por defecto en localhost
            self.candidates.push(IceCandidate {
                foundation: "1".to_string(),
                component_id: 1,
                transport: "UDP".to_string(),
                priority: 2130706431,
                address: "127.0.0.1".parse().unwrap(),
                port,
                typ: "host".to_string(),
            });
        }

        // Actualizar tambiÃ©n el media_port y connection_address para consistencia
        self.media_port = port;
        self.connection_address = "127.0.0.1".to_string();
    }
}

impl fmt::Display for Sdp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "v={}", self.version)?;
        writeln!(
            f,
            "o={} {} {} IN IP4 {}",
            self.origin_username, self.session_id, self.session_version, self.origin_ip
        )?;
        writeln!(f, "s={}", self.session_name)?;
        writeln!(f, "t={} {}", self.start_time, self.stop_time)?;
        writeln!(
            f,
            "m={} {} {} {}",
            self.media_type, self.media_port, self.media_proto, self.media_fmt
        )?;
        writeln!(f, "c=IN IP4 {}", self.connection_address)?;
        writeln!(f, "a=ice-ufrag:{}", self.ice_ufrag)?;
        writeln!(f, "a=ice-pwd:{}", self.ice_pwd)?;
        writeln!(f, "a=ice-options:{}", self.ice_options.join(" "))?;

        for candidate in &self.candidates {
            writeln!(
                f,
                "a=candidate:{} {} {} {} {} {} typ {}",
                candidate.foundation,
                candidate.component_id,
                candidate.transport,
                candidate.priority,
                candidate.address,
                candidate.port,
                candidate.typ
            )?;
        }

        Ok(())
    }
}
