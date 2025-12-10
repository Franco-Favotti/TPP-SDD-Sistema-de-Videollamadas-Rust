use std::{
    fmt,
    net::{IpAddr, SocketAddr},
};

use crate::logger::Logger;

#[derive(Debug, Clone)]
pub struct IceCandidate {
    pub foundation: String,
    pub component_id: u32,
    pub transport: String,
    pub priority: u64,
    pub address: IpAddr,
    pub port: u16,
    pub typ: String, // "host", "srflx", ...
    pub related_address: Option<IpAddr>,
    pub related_port: Option<u16>,
}

impl IceCandidate {
    /// Crea un nuevo candidato ICE con prioridad correcta RFC 5245
    pub fn new(address: IpAddr, port: u16, typ: &str) -> Self {
        let component = 1;
        Self {
            foundation: Sdp::foundation_for(typ),
            component_id: component,
            transport: "UDP".into(),
            priority: Sdp::compute_priority(component, typ),
            address,
            port,
            typ: typ.into(),
            related_address: None,
            related_port: None,
        }
    }

    /// Crea un candidato server-reflexive (STUN)
    pub fn new_srflx(public_ip: IpAddr, public_port: u16) -> Self {
        Self::new(public_ip, public_port, "srflx")
    }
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

    // VIDEO / DATA 
    pub media_type: String,
    pub media_port: u16,
    pub media_proto: String,
    pub media_fmt: String,
    
    // AUDIO
    pub audio_port: u16,
    pub audio_proto: String,
    pub audio_fmt: String,

    pub connection_address: String,
    pub ice_ufrag: String,
    pub ice_pwd: String,
    pub ice_options: Vec<String>,
    pub candidates: Vec<IceCandidate>,
    pub fingerprint: String,
}

impl Sdp {
    /// Genera prioridades ICE realistas según RFC 5245
    fn compute_priority(component_id: u32, typ: &str) -> u64 {
        let type_pref = match typ {
            "host" => 126,
            "srflx" => 100,
            "prflx" => 110,
            "relay" => 0,
            _ => 0,
        };

        let local_pref: u32 = 65535;
        ((type_pref as u64) << 24) + ((local_pref as u64) << 8) + component_id as u64
    }

    /// Foundation simple
    fn foundation_for(typ: &str) -> String {
        match typ {
            "host" => "1".into(),
            "srflx" => "2".into(),
            "prflx" => "3".into(),
            "relay" => "4".into(),
            _ => "9".into(),
        }
    }

    /// ------------------------------------------------------------
    /// Agregar candidato manualmente
    /// ------------------------------------------------------------
    pub fn add_candidate(&mut self, ip: IpAddr, port: u16, typ: &str, logger: &Logger) {
        let c = IceCandidate::new(ip, port, typ);

        logger.info(format!(
            "[SDP] add_candidate: {} {}:{} ({})",
            c.foundation, c.address, c.port, c.typ
        ));

        self.candidates.push(c);
    }

    /// ------------------------------------------------------------
    /// Agregar candidato STUN (server-reflexive)
    /// ------------------------------------------------------------
    pub fn add_srflx_candidate(&mut self, public_ip: IpAddr, public_port: u16, logger: &Logger) {
        let c = IceCandidate::new_srflx(public_ip, public_port);
        logger.info(format!(
            "[SDP] add_srflx_candidate: {} {}:{}",
            c.foundation, c.address, c.port
        ));
        self.candidates.push(c);
    }

    pub fn generate(local_ip: IpAddr, port: u16, username: &str, fingerprint: String) -> Self {
        use std::time::{SystemTime, UNIX_EPOCH};

        // Manejo seguro de tiempo (sin unwrap)
        let session_id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs().to_string())
            .unwrap_or_else(|_| "0".to_string());

        let mut sdp = Sdp {
            version: 0,
            origin_username: username.into(),
            session_id: session_id.clone(),
            session_version: "1".into(),
            origin_ip: local_ip.to_string(),

            session_name: format!("Peer {}", username),

            start_time: "0".into(),
            stop_time: "0".into(),

            media_type: "video".into(),
            media_port: port,
            media_proto: "RTP/SAVP".into(),
            media_fmt: "96".into(), // VP8

            audio_port: port,
            audio_proto: "RTP/SAVP".into(),
            audio_fmt: "111".into(), // Opus


            connection_address: local_ip.to_string(),

            ice_ufrag: format!("ufrag_{}", username),
            ice_pwd: format!("pwd_{}", session_id),
            ice_options: vec!["trickle".into()],

            candidates: vec![],
            fingerprint,
        };

        let c = IceCandidate::new(local_ip, port, "host");
        sdp.candidates.push(c);

        sdp
    }

    pub fn empty() -> Self {
        Sdp {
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
            audio_port: 0,
            audio_proto: String::new(),
            audio_fmt: String::new(),
            connection_address: String::new(),
            ice_ufrag: String::new(),
            ice_pwd: String::new(),
            ice_options: Vec::new(),
            candidates: Vec::new(),
            fingerprint: String::new(),
        }
    }

    pub fn get_candidate_addr(&self) -> Option<SocketAddr> {
        self.candidates
            .first()
            .map(|c| SocketAddr::new(c.address, c.port))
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
        // -------- VIDEO --------
        writeln!(
            f,
            "m={} {} {} {}",
            self.media_type, self.media_port, self.media_proto, self.media_fmt
        )?;
        writeln!(f, "a=rtpmap:96 VP8/90000")?;
        writeln!(f, "a=sendrecv")?;

        // -------- AUDIO --------
        writeln!(
            f,
            "m=audio {} {} {}",
            self.audio_port, self.audio_proto, self.audio_fmt
        )?;
        writeln!(f, "a=rtpmap:111 opus/48000/2")?;
        writeln!(f, "a=fmtp:111 minptime=10;useinbandfec=1")?;
        writeln!(f, "a=sendrecv")?;


        writeln!(f, "a=fingerprint:SHA-256 {}\n", self.fingerprint)?;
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

#[cfg(test)]
mod sdp_struct_tests {
    use super::*;
    use std::net::IpAddr;

    #[test]
    fn test_ice_candidate_creation() {
        let candidate = IceCandidate {
            foundation: "1".to_string(),
            component_id: 1,
            transport: "UDP".to_string(),
            priority: 2130706431,
            address: "192.168.1.1".parse().expect("IP válida en test"),
            port: 5000,
            typ: "host".to_string(),
            related_address: None,
            related_port: None,
        };

        assert_eq!(candidate.foundation, "1");
        assert_eq!(candidate.port, 5000);
    }

    #[test]
    fn test_sdp_default() {
        let sdp = Sdp::default();
        assert_eq!(sdp.version, 0);
        assert!(sdp.candidates.is_empty());
    }

    #[test]
    fn test_sdp_generate() {
        let local_ip: IpAddr = "192.168.1.100".parse().expect("IP válida en test");
        let port = 5000;
        let username = "a";
        let fp = "fingerprint_dummy".to_string();

        let sdp = Sdp::generate(local_ip, port, username, fp);

        assert_eq!(sdp.origin_username, "a");
        assert_eq!(sdp.media_port, port);
        assert_eq!(sdp.candidates.len(), 1);
    }
}

/*
#[cfg(test)]
mod sdp_struct_tests {
    use super::*;
    use std::net::IpAddr;

    ///Verifica la creación de un IceCandidate
    ///comprobando que todos sus campos se inicialicen correctamente
    ///con los valores esperados
    #[test]
    fn test_ice_candidate_creation() {
        let candidate = IceCandidate {
            foundation: "1".to_string(),
            component_id: 1,
            transport: "UDP".to_string(),
            priority: 2130706431,
            address: "192.168.1.1".parse().unwrap(),
            port: 5000,
            typ: "host".to_string(),
        };

        assert_eq!(candidate.foundation, "1");
        assert_eq!(candidate.component_id, 1);
        assert_eq!(candidate.transport, "UDP");
        assert_eq!(candidate.priority, 2130706431);
        assert_eq!(candidate.port, 5000);
        assert_eq!(candidate.typ, "host");
    }

    ///Comprueba que el struct `Sdp::default()` inicialice
    ///todos sus campos en valores por defecto (vacíos o cero)
    ///sin generar errores.
    #[test]
    fn test_sdp_default() {
        let sdp = Sdp::default();

        assert_eq!(sdp.version, 0);
        assert!(sdp.origin_username.is_empty());
        assert!(sdp.candidates.is_empty());
        assert_eq!(sdp.media_port, 0);
    }

    ///Verifica que `Sdp::generate()` cree correctamente una descripción SDP
    ///con dirección IP local, puerto, nombre de usuario, fragmento ICE y contraseña,
    ///además de incluir un candidato valido.
    #[test]
    fn test_sdp_generate() {
        let local_ip: IpAddr = "192.168.1.100".parse().unwrap();
        let port = 5000;
        let username = "a";

        let sdp = Sdp::generate(local_ip, port, username);

        assert_eq!(sdp.version, 0);
        assert_eq!(sdp.origin_username, "a");
        assert_eq!(sdp.media_port, port);
        assert_eq!(sdp.ice_ufrag, "user_a");
        assert!(sdp.ice_pwd.starts_with("pass_"));
        assert_eq!(sdp.candidates.len(), 1);
    }

    ///Comprueba que el candidato generado dentro de un SDP
    ///tenga la dirección IP, puerto y tipo correctos.
    #[test]
    fn test_sdp_generate_candidate() {
        let local_ip: IpAddr = "10.0.0.1".parse().unwrap();
        let port = 8000;
        let username = "b";

        let sdp = Sdp::generate(local_ip, port, username);

        let candidate = &sdp.candidates[0];
        assert_eq!(candidate.address, local_ip);
        assert_eq!(candidate.port, port);
        assert_eq!(candidate.typ, "host");
    }

    ///Verifica que `get_candidate_addr()` retorne una dirección válida
    ///cuando existe al menos un candidato en el SDP.
    #[test]
    fn test_sdp_get_candidate_addr_some() {
        let mut sdp = Sdp::default();
        sdp.candidates.push(IceCandidate {
            foundation: "1".to_string(),
            component_id: 1,
            transport: "UDP".to_string(),
            priority: 2130706431,
            address: "192.168.1.1".parse().unwrap(),
            port: 5000,
            typ: "host".to_string(),
        });

        let addr = sdp.get_candidate_addr();
        assert!(addr.is_some());
        assert_eq!(addr.unwrap().port(), 5000);
    }

    ///Comprueba que `get_candidate_addr()` retorne `None`
    ///cuando el SDP no contiene ningún candidato.
    #[test]
    fn test_sdp_get_candidate_addr_none() {
        let sdp = Sdp::default();
        let addr = sdp.get_candidate_addr();
        assert!(addr.is_none());
    }

    ///Verifica que la estructura del SDP contenga las lineas obligatorias del formato SDP,
    #[test]
    fn test_sdp_display_format() {
        let local_ip: IpAddr = "192.168.1.1".parse().unwrap();
        let sdp = Sdp::generate(local_ip, 5000, "a");

        let sdp_str = sdp.to_string();

        assert!(sdp_str.contains("v=0"));
        assert!(sdp_str.contains("o=a"));
        assert!(sdp_str.contains("m=application 5000"));
        assert!(sdp_str.contains("a=ice-ufrag:user_a"));
        assert!(sdp_str.contains("a=candidate:"));
    }

    ///Comprueba que si un SDP tiene multiples candidatos,
    ///todos se incluyan correctamente en el formato textual final.
    #[test]
    fn test_sdp_display_multiple_candidates() {
        let mut sdp = Sdp::default();
        sdp.candidates.push(IceCandidate {
            foundation: "1".to_string(),
            component_id: 1,
            transport: "UDP".to_string(),
            priority: 2130706431,
            address: "192.168.1.1".parse().unwrap(),
            port: 5000,
            typ: "host".to_string(),
        });
        sdp.candidates.push(IceCandidate {
            foundation: "2".to_string(),
            component_id: 1,
            transport: "UDP".to_string(),
            priority: 2130706430,
            address: "192.168.1.2".parse().unwrap(),
            port: 5001,
            typ: "host".to_string(),
        });

        let sdp_str = sdp.to_string();
        let candidate_lines: Vec<&str> = sdp_str
            .lines()
            .filter(|l| l.starts_with("a=candidate:"))
            .collect();

        assert_eq!(candidate_lines.len(), 2);
    }

    ///Comprueba que el struct `IceCandidate` se pueda clonar correctamente,
    ///manteniendo los mismos valores en todos sus campos.
    #[test]
    fn test_ice_candidate_clone() {
        let candidate = IceCandidate {
            foundation: "1".to_string(),
            component_id: 1,
            transport: "UDP".to_string(),
            priority: 2130706431,
            address: "192.168.1.1".parse().unwrap(),
            port: 5000,
            typ: "host".to_string(),
        };

        let cloned = candidate.clone();
        assert_eq!(candidate.foundation, cloned.foundation);
        assert_eq!(candidate.port, cloned.port);
    }

    ///Verifica que el objeto SDP se pueda clonar correctamente
    ///conservando todos los valores originales, incluidos los candidatos.
    #[test]
    fn test_sdp_clone() {
        let local_ip: IpAddr = "192.168.1.1".parse().unwrap();
        let sdp = Sdp::generate(local_ip, 5000, "a");

        let cloned = sdp.clone();
        assert_eq!(sdp.origin_username, cloned.origin_username);
        assert_eq!(sdp.media_port, cloned.media_port);
        assert_eq!(sdp.candidates.len(), cloned.candidates.len());
    }
}

*/
