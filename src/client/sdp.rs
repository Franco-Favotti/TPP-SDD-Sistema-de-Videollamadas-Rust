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
            .map_err(|e| Error::InvalidSdp(format!("Error en línea {}: {}", line_num + 1, e)))?;

        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        if let Err(e) = parse_sdp_line(line, &mut sdp) {
            eprintln!(
                "[Advertencia] Línea {} ignorada por error: {}",
                line_num + 1,
                e
            );
        }
    }

    if sdp.candidates.is_empty() {
        return Err(Error::InvalidSdp(format!(
            "No se encontraron candidatos válidos en '{}'",
            path
        )));
    }

    Ok(sdp)
}

pub fn parse_sdp_from_string(sdp_str: &str) -> Result<Sdp, Error> {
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

    for (line_num, line) in sdp_str.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        if let Err(e) = parse_sdp_line(line, &mut sdp) {
            eprintln!(
                "[Advertencia] Línea {} ignorada por error: {}",
                line_num + 1,
                e
            );
        }
    }

    if sdp.candidates.is_empty() {
        return Err(Error::InvalidSdp(
            "No se encontraron candidatos válidos".to_string(),
        ));
    }

    Ok(sdp)
}

fn parse_sdp_line(line: &str, sdp: &mut Sdp) -> Result<(), String> {
    match line.split_once('=') {
        Some(("v", value)) => {
            sdp.version = value
                .trim()
                .parse()
                .map_err(|e| format!("Version inválida: {}", e))?;
        }
        Some(("o", value)) => {
            let parts: Vec<&str> = value.split_whitespace().collect();
            if parts.len() >= 6 {
                sdp.origin_username = parts[0].to_string();
                sdp.session_id = parts[1].to_string();
                sdp.session_version = parts[2].to_string();
                sdp.origin_ip = parts[5].to_string();
            } else {
                return Err("Formato de origen inválido".to_string());
            }
        }
        Some(("s", value)) => {
            sdp.session_name = value.to_string();
        }
        Some(("t", value)) => {
            let parts: Vec<&str> = value.split_whitespace().collect();
            if parts.len() >= 2 {
                sdp.start_time = parts[0].to_string();
                sdp.stop_time = parts[1].to_string();
            }
        }
        Some(("m", value)) => {
            let parts: Vec<&str> = value.split_whitespace().collect();
            if parts.len() >= 4 {
                sdp.media_type = parts[0].to_string();
                sdp.media_port = parts[1]
                    .parse()
                    .map_err(|e| format!("Puerto de media inválido: {}", e))?;
                sdp.media_proto = parts[2].to_string();
                sdp.media_fmt = parts[3].to_string();
            }
        }
        Some(("c", value)) => {
            let parts: Vec<&str> = value.split_whitespace().collect();
            if parts.len() >= 3 {
                sdp.connection_address = parts[2].to_string();
            }
        }
        Some(("a", value)) => match value {
            v if v.starts_with("ice-ufrag:") => {
                sdp.ice_ufrag = v.trim_start_matches("ice-ufrag:").to_string();
            }
            v if v.starts_with("ice-pwd:") => {
                sdp.ice_pwd = v.trim_start_matches("ice-pwd:").to_string();
            }
            v if v.starts_with("ice-options:") => {
                sdp.ice_options = v
                    .trim_start_matches("ice-options:")
                    .split_whitespace()
                    .map(|s| s.to_string())
                    .collect();
            }
            v if v.starts_with("candidate:") => {
                let cand_str = v.trim_start_matches("candidate:");
                match parse_candidate(cand_str) {
                    Ok(candidate) => sdp.candidates.push(candidate),
                    Err(e) => return Err(format!("Error parseando candidato: {}", e)),
                }
            }
            _ => return Ok(()),
        },
        _ => return Ok(()),
    }

    Ok(())
}

fn parse_candidate(value: &str) -> Result<IceCandidate, String> {
    let parts: Vec<&str> = value.split_whitespace().collect();

    if parts.len() < 8 {
        return Err(format!(
            "Formato inválido: esperaba 8+ campos, encontró {}",
            parts.len()
        ));
    }

    let address: IpAddr = parts[4]
        .parse()
        .map_err(|_| format!("IP inválida: '{}'", parts[4]))?;

    let port: u16 = parts[5]
        .parse()
        .map_err(|_| format!("Puerto inválido: '{}'", parts[5]))?;

    let component_id: u32 = parts[1]
        .parse()
        .map_err(|_| format!("Component ID inválido: '{}'", parts[1]))?;

    let priority: u64 = parts[3]
        .parse()
        .map_err(|_| format!("Priority inválida: '{}'", parts[3]))?;

    Ok(IceCandidate {
        foundation: parts[0].to_string(),
        component_id,
        transport: parts[2].to_string(),
        priority,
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
