use std::{
    fs::File,
    io::{self, BufRead},
    net::IpAddr,
};

use crate::{
    client::sdp::sdp_struct::{IceCandidate, Sdp},
    errors::Error,
};

pub fn parse_sdp_from_path(path: &str) -> Result<Sdp, Error> {
    let file = File::open(path)
        .map_err(|e| Error::CriticalIO(format!("No se pudo abrir '{}': {}", path, e)))?;

    let reader = io::BufReader::new(file);

    let mut sdp = Sdp::default();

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
    let mut sdp = Sdp::default();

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
    if let Some((prefix, value)) = line.split_once('=') {
        match prefix {
            "v" => {
                sdp.version = value
                    .trim()
                    .parse()
                    .map_err(|e| format!("Version inválida: {}", e))?;
            }

            "o" => {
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

            "s" => sdp.session_name = value.to_string(),

            "t" => {
                let parts: Vec<&str> = value.split_whitespace().collect();
                if parts.len() >= 2 {
                    sdp.start_time = parts[0].to_string();
                    sdp.stop_time = parts[1].to_string();
                }
            }

            "m" => {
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

            "c" => {
                let parts: Vec<&str> = value.split_whitespace().collect();
                if parts.len() >= 3 {
                    sdp.connection_address = parts[2].to_string();
                }
            }

            "a" => {
                parse_ice_sdp(value, sdp)?;
            }
            _ => {}
        }
    }
    Ok(())
}

fn parse_ice_sdp(value: &str, sdp: &mut Sdp) -> Result<(), String> {
    match value {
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
            let candidate = parse_candidate(cand_str)
                .map_err(|e| format!("Error parseando candidato: {}", e))?;
            sdp.candidates.push(candidate);
        }
        _ => {}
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
