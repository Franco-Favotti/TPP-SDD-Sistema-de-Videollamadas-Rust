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

#[cfg(test)]
mod sdp_parser_tests {
    use super::*;
    use std::net::IpAddr;

    fn create_valid_sdp_string() -> String {
        "v=0\n\
         o=alice 123456 1 IN IP4 192.168.1.1\n\
         s=Test Session\n\
         t=0 0\n\
         m=application 5000 UDP 0\n\
         c=IN IP4 192.168.1.1\n\
         a=ice-ufrag:user_alice\n\
         a=ice-pwd:password123\n\
         a=ice-options:trickle\n\
         a=candidate:1 1 UDP 2130706431 192.168.1.1 5000 typ host\n"
            .to_string()
    }

    #[test]
    fn test_parse_sdp_from_string_valid() {
        let sdp_str = create_valid_sdp_string();
        let result = parse_sdp_from_string(&sdp_str);

        assert!(result.is_ok());
        let sdp = result.unwrap();
        assert_eq!(sdp.version, 0);
        assert_eq!(sdp.origin_username, "alice");
        assert_eq!(sdp.ice_ufrag, "user_alice");
        assert_eq!(sdp.ice_pwd, "password123");
        assert_eq!(sdp.candidates.len(), 1);
    }

    #[test]
    fn test_parse_sdp_from_string_no_candidates() {
        let sdp_str = "v=0\n\
                       o=alice 123 1 IN IP4 192.168.1.1\n\
                       s=Test\n\
                       t=0 0\n\
                       m=application 5000 UDP 0\n\
                       c=IN IP4 192.168.1.1\n";

        let result = parse_sdp_from_string(sdp_str);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_sdp_from_string_empty() {
        let result = parse_sdp_from_string("");
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_sdp_from_string_version() {
        let sdp_str = create_valid_sdp_string();
        let sdp = parse_sdp_from_string(&sdp_str).unwrap();
        assert_eq!(sdp.version, 0);
    }

    #[test]
    fn test_parse_sdp_from_string_origin() {
        let sdp_str = create_valid_sdp_string();
        let sdp = parse_sdp_from_string(&sdp_str).unwrap();

        assert_eq!(sdp.origin_username, "alice");
        assert_eq!(sdp.session_id, "123456");
        assert_eq!(sdp.session_version, "1");
        assert_eq!(sdp.origin_ip, "192.168.1.1");
    }

    #[test]
    fn test_parse_sdp_from_string_session_name() {
        let sdp_str = create_valid_sdp_string();
        let sdp = parse_sdp_from_string(&sdp_str).unwrap();
        assert_eq!(sdp.session_name, "Test Session");
    }

    #[test]
    fn test_parse_sdp_from_string_timing() {
        let sdp_str = create_valid_sdp_string();
        let sdp = parse_sdp_from_string(&sdp_str).unwrap();
        assert_eq!(sdp.start_time, "0");
        assert_eq!(sdp.stop_time, "0");
    }

    #[test]
    fn test_parse_sdp_from_string_media() {
        let sdp_str = create_valid_sdp_string();
        let sdp = parse_sdp_from_string(&sdp_str).unwrap();

        assert_eq!(sdp.media_type, "application");
        assert_eq!(sdp.media_port, 5000);
        assert_eq!(sdp.media_proto, "UDP");
        assert_eq!(sdp.media_fmt, "0");
    }

    #[test]
    fn test_parse_sdp_from_string_connection() {
        let sdp_str = create_valid_sdp_string();
        let sdp = parse_sdp_from_string(&sdp_str).unwrap();
        assert_eq!(sdp.connection_address, "192.168.1.1");
    }

    #[test]
    fn test_parse_sdp_from_string_ice_credentials() {
        let sdp_str = create_valid_sdp_string();
        let sdp = parse_sdp_from_string(&sdp_str).unwrap();

        assert_eq!(sdp.ice_ufrag, "user_alice");
        assert_eq!(sdp.ice_pwd, "password123");
    }

    #[test]
    fn test_parse_sdp_from_string_ice_options() {
        let sdp_str = create_valid_sdp_string();
        let sdp = parse_sdp_from_string(&sdp_str).unwrap();

        assert_eq!(sdp.ice_options.len(), 1);
        assert_eq!(sdp.ice_options[0], "trickle");
    }

    #[test]
    fn test_parse_sdp_from_string_candidate() {
        let sdp_str = create_valid_sdp_string();
        let sdp = parse_sdp_from_string(&sdp_str).unwrap();

        assert_eq!(sdp.candidates.len(), 1);
        let candidate = &sdp.candidates[0];
        assert_eq!(candidate.foundation, "1");
        assert_eq!(candidate.component_id, 1);
        assert_eq!(candidate.transport, "UDP");
        assert_eq!(candidate.priority, 2130706431);
        assert_eq!(candidate.port, 5000);
        assert_eq!(candidate.typ, "host");
    }

    #[test]
    fn test_parse_candidate_valid() {
        let candidate_str = "1 1 UDP 2130706431 192.168.1.1 5000 typ host";
        let result = parse_candidate(candidate_str);

        assert!(result.is_ok());
        let candidate = result.unwrap();
        assert_eq!(candidate.foundation, "1");
        assert_eq!(candidate.component_id, 1);
        assert_eq!(candidate.transport, "UDP");
        assert_eq!(candidate.priority, 2130706431);
        assert_eq!(candidate.address.to_string(), "192.168.1.1");
        assert_eq!(candidate.port, 5000);
        assert_eq!(candidate.typ, "host");
    }

    #[test]
    fn test_parse_candidate_invalid_format() {
        let candidate_str = "1 1 UDP";
        let result = parse_candidate(candidate_str);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_candidate_invalid_ip() {
        let candidate_str = "1 1 UDP 2130706431 999.999.999.999 5000 typ host";
        let result = parse_candidate(candidate_str);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_candidate_invalid_port() {
        let candidate_str = "1 1 UDP 2130706431 192.168.1.1 99999 typ host";
        let result = parse_candidate(candidate_str);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_candidate_invalid_component_id() {
        let candidate_str = "1 invalid UDP 2130706431 192.168.1.1 5000 typ host";
        let result = parse_candidate(candidate_str);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_candidate_invalid_priority() {
        let candidate_str = "1 1 UDP invalid 192.168.1.1 5000 typ host";
        let result = parse_candidate(candidate_str);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_sdp_line_version() {
        let mut sdp = Sdp::default();
        let result = parse_sdp_line("v=0", &mut sdp);

        assert!(result.is_ok());
        assert_eq!(sdp.version, 0);
    }

    #[test]
    fn test_parse_sdp_line_origin() {
        let mut sdp = Sdp::default();
        let result = parse_sdp_line("o=alice 123 1 IN IP4 192.168.1.1", &mut sdp);

        assert!(result.is_ok());
        assert_eq!(sdp.origin_username, "alice");
        assert_eq!(sdp.session_id, "123");
    }

    #[test]
    fn test_parse_sdp_line_session_name() {
        let mut sdp = Sdp::default();
        let result = parse_sdp_line("s=My Session", &mut sdp);

        assert!(result.is_ok());
        assert_eq!(sdp.session_name, "My Session");
    }

    #[test]
    fn test_parse_sdp_line_timing() {
        let mut sdp = Sdp::default();
        let result = parse_sdp_line("t=0 0", &mut sdp);

        assert!(result.is_ok());
        assert_eq!(sdp.start_time, "0");
        assert_eq!(sdp.stop_time, "0");
    }

    #[test]
    fn test_parse_sdp_line_media() {
        let mut sdp = Sdp::default();
        let result = parse_sdp_line("m=application 5000 UDP 0", &mut sdp);

        assert!(result.is_ok());
        assert_eq!(sdp.media_type, "application");
        assert_eq!(sdp.media_port, 5000);
    }

    #[test]
    fn test_parse_sdp_line_connection() {
        let mut sdp = Sdp::default();
        let result = parse_sdp_line("c=IN IP4 192.168.1.1", &mut sdp);

        assert!(result.is_ok());
        assert_eq!(sdp.connection_address, "192.168.1.1");
    }

    #[test]
    fn test_parse_ice_sdp_ufrag() {
        let mut sdp = Sdp::default();
        let result = parse_ice_sdp("ice-ufrag:user123", &mut sdp);

        assert!(result.is_ok());
        assert_eq!(sdp.ice_ufrag, "user123");
    }

    #[test]
    fn test_parse_ice_sdp_pwd() {
        let mut sdp = Sdp::default();
        let result = parse_ice_sdp("ice-pwd:password456", &mut sdp);

        assert!(result.is_ok());
        assert_eq!(sdp.ice_pwd, "password456");
    }

    #[test]
    fn test_parse_ice_sdp_options() {
        let mut sdp = Sdp::default();
        let result = parse_ice_sdp("ice-options:trickle renomination", &mut sdp);

        assert!(result.is_ok());
        assert_eq!(sdp.ice_options.len(), 2);
        assert_eq!(sdp.ice_options[0], "trickle");
        assert_eq!(sdp.ice_options[1], "renomination");
    }

    #[test]
    fn test_parse_ice_sdp_candidate() {
        let mut sdp = Sdp::default();
        let result = parse_ice_sdp(
            "candidate:1 1 UDP 2130706431 192.168.1.1 5000 typ host",
            &mut sdp,
        );

        assert!(result.is_ok());
        assert_eq!(sdp.candidates.len(), 1);
    }

    #[test]
    fn test_parse_sdp_with_multiple_candidates() {
        let sdp_str = "v=0\n\
                       o=alice 123 1 IN IP4 192.168.1.1\n\
                       s=Test\n\
                       t=0 0\n\
                       m=application 5000 UDP 0\n\
                       c=IN IP4 192.168.1.1\n\
                       a=ice-ufrag:user_alice\n\
                       a=ice-pwd:password123\n\
                       a=candidate:1 1 UDP 2130706431 192.168.1.1 5000 typ host\n\
                       a=candidate:2 1 UDP 2130706430 192.168.1.2 5001 typ host\n";

        let sdp = parse_sdp_from_string(sdp_str).unwrap();
        assert_eq!(sdp.candidates.len(), 2);
        assert_eq!(sdp.candidates[0].port, 5000);
        assert_eq!(sdp.candidates[1].port, 5001);
    }

    #[test]
    fn test_parse_sdp_with_empty_lines() {
        let sdp_str = "v=0\n\n\
                       o=alice 123 1 IN IP4 192.168.1.1\n\n\
                       s=Test\n\
                       t=0 0\n\
                       m=application 5000 UDP 0\n\
                       c=IN IP4 192.168.1.1\n\
                       a=ice-ufrag:user_alice\n\
                       a=ice-pwd:password123\n\
                       a=candidate:1 1 UDP 2130706431 192.168.1.1 5000 typ host\n";

        let result = parse_sdp_from_string(sdp_str);
        assert!(result.is_ok());
    }

    #[test]
    fn test_parse_sdp_with_whitespace() {
        let sdp_str = "  v=0  \n\
                          o=alice 123 1 IN IP4 192.168.1.1  \n\
                          s=Test  \n\
                          t=0 0\n\
                          m=application 5000 UDP 0\n\
                          c=IN IP4 192.168.1.1\n\
                          a=ice-ufrag:user_alice\n\
                          a=ice-pwd:password123\n\
                          a=candidate:1 1 UDP 2130706431 192.168.1.1 5000 typ host\n";

        let result = parse_sdp_from_string(sdp_str);
        assert!(result.is_ok());
    }

    #[test]
    fn test_parse_sdp_invalid_version() {
        let mut sdp = Sdp::default();
        let result = parse_sdp_line("v=invalid", &mut sdp);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_sdp_invalid_media_port() {
        let mut sdp = Sdp::default();
        let result = parse_sdp_line("m=application invalid UDP 0", &mut sdp);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_sdp_line_unknown_field() {
        let mut sdp = Sdp::default();
        let result = parse_sdp_line("x=unknown", &mut sdp);
        assert!(result.is_ok()); // Unknown fields are ignored
    }

    #[test]
    fn test_parse_candidate_ipv6() {
        let candidate_str = "1 1 UDP 2130706431 fe80::1 5000 typ host";
        let result = parse_candidate(candidate_str);

        assert!(result.is_ok());
        let candidate = result.unwrap();
        assert!(matches!(candidate.address, IpAddr::V6(_)));
    }

    #[test]
    fn test_parse_sdp_multiple_ice_options() {
        let mut sdp = Sdp::default();
        parse_ice_sdp("ice-options:trickle", &mut sdp).unwrap();
        parse_ice_sdp("ice-options:renomination ice-lite", &mut sdp).unwrap();

        // El segundo reemplaza al primero
        assert_eq!(sdp.ice_options.len(), 2);
        assert!(sdp.ice_options.contains(&"renomination".to_string()));
    }

    #[test]
    fn test_parse_sdp_origin_insufficient_fields() {
        let mut sdp = Sdp::default();
        let result = parse_sdp_line("o=alice 123", &mut sdp);
        assert!(result.is_err());
    }
}
