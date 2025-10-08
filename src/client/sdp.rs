use std::{
    fmt,
    fs::File,
    io::{self, BufRead},
    net::{IpAddr, SocketAddr},
};

use crate::errors::Error;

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

#[derive(Debug, Clone)]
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

pub fn parse_sdp(path: &str) -> Result<Sdp, Error> {
    let file = File::open(path)
        .map_err(|e| Error::CriticalIO(format!("No se pudo abrir '{}': {}", path, e)))?;

    let reader = io::BufReader::new(file);

    let mut sdp = Sdp {
        version: 0,
        origin_username: String::new(),
        session_id: String::new(),
        session_version: String::new(),
        origin_ip: String::new(),
        session_name: String::new(),
        start_time: String::new(),
        stop_time: String::new(),
        media_type: String::new(),
        media_port: 0,
        media_proto: String::new(),
        media_fmt: String::new(),
        connection_address: String::new(),
        ice_ufrag: String::new(),
        ice_pwd: String::new(),
        ice_options: Vec::new(),
        candidates: Vec::new(),
    };

    for (line_num, line_result) in reader.lines().enumerate() {
        let line = line_result
            .map_err(|e| Error::InvalidSdp(format!("Error en linea {}: {}", line_num + 1, e)))?;

        let line = line.trim();

        if line.is_empty() {
            continue;
        }

        if let Some(value) = line.strip_prefix("v=") {
            sdp.version = value.parse().unwrap_or(0);
        } else if let Some(value) = line.strip_prefix("o=") {
            let parts: Vec<&str> = value.split_whitespace().collect();
            if parts.len() >= 6 {
                sdp.origin_username = parts[0].to_string();
                sdp.session_id = parts[1].to_string();
                sdp.session_version = parts[2].to_string();
                sdp.origin_ip = parts[5].to_string();
            }
        } else if let Some(value) = line.strip_prefix("s=") {
            sdp.session_name = value.to_string();
        } else if let Some(value) = line.strip_prefix("t=") {
            let parts: Vec<&str> = value.split_whitespace().collect();
            if parts.len() >= 2 {
                sdp.start_time = parts[0].to_string();
                sdp.stop_time = parts[1].to_string();
            }
        } else if let Some(value) = line.strip_prefix("m=") {
            let parts: Vec<&str> = value.split_whitespace().collect();
            if parts.len() >= 4 {
                sdp.media_type = parts[0].to_string();
                sdp.media_port = parts[1].parse().unwrap_or(0);
                sdp.media_proto = parts[2].to_string();
                sdp.media_fmt = parts[3].to_string();
            }
        } else if let Some(value) = line.strip_prefix("c=") {
            let parts: Vec<&str> = value.split_whitespace().collect();
            if parts.len() >= 3 {
                sdp.connection_address = parts[2].to_string();
            }
        } else if let Some(value) = line.strip_prefix("a=ice-ufrag:") {
            sdp.ice_ufrag = value.to_string();
        } else if let Some(value) = line.strip_prefix("a=ice-pwd:") {
            sdp.ice_pwd = value.to_string();
        } else if let Some(value) = line.strip_prefix("a=ice-options:") {
            sdp.ice_options = value.split_whitespace().map(|s| s.to_string()).collect();
        } else if let Some(value) = line.strip_prefix("a=candidate:") {
            match parse_candidate(value) {
                Ok(candidate) => sdp.candidates.push(candidate),
                Err(e) => {
                    eprintln!(
                        "[Advertencia] Ignorando candidato invalido en linea {}: {}",
                        line_num + 1,
                        e
                    );
                }
            }
        }
    }

    if sdp.candidates.is_empty() {
        return Err(Error::InvalidSdp(format!(
            "No se encontraron candidatos validos en '{}'",
            path
        )));
    }

    Ok(sdp)
}

fn parse_candidate(value: &str) -> Result<IceCandidate, String> {
    let parts: Vec<&str> = value.split_whitespace().collect();

    if parts.len() < 8 {
        return Err(format!(
            "Formato invalido: esperaba 8+ campos, encontro {}",
            parts.len()
        ));
    }

    let address: IpAddr = parts[4]
        .parse()
        .map_err(|_| format!("IP invalida: '{}'", parts[4]))?;

    let port: u16 = parts[5]
        .parse()
        .map_err(|_| format!("Puerto invalido: '{}'", parts[5]))?;

    Ok(IceCandidate {
        foundation: parts[0].to_string(),
        component_id: parts[1].parse().unwrap_or(1),
        transport: parts[2].to_string(),
        priority: parts[3].parse().unwrap_or(0),
        address,
        port,
        typ: parts[7].to_string(),
    })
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

impl Sdp {
    pub fn get_candidate_addr(&self) -> Option<SocketAddr> {
        self.candidates
            .first()
            .map(|c| SocketAddr::new(c.address, c.port))
    }
}
