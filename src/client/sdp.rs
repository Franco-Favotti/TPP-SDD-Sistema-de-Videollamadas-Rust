use std::{
    fs::File,
    io::{self, BufRead},
};

pub struct Sdp {
    // Nombre
    pub owner: String,

    // Ip
    pub candidato: String,
    // Añadir mas campos del SDP y cambiar por ahora es solamente para la prueba
}

// esto tampoco iria
pub fn parse_sdp(path: &String) -> Sdp {
    let file = File::open(path).expect("No se pudo abrir el archivo SDP");
    let reader = io::BufReader::new(file);

    let mut owner = String::new();
    let mut candidato = String::new();

    for line in reader.lines() {
        let line = line.expect("Error leyendo línea");
        if line.starts_with("owner:") {
            if let Some(s) = line.strip_prefix("owner:") {
                owner = s.trim().to_string();
            }
        } else if line.starts_with("candidato:")
            && let Some(s) = line.strip_prefix("candidato:")
        {
            candidato = s.trim().to_string();
        }
    }

    Sdp { owner, candidato }
}

impl Sdp {
    pub fn new(owner: String, candidato: String) -> Self {
        Sdp { owner, candidato }
    }
}
