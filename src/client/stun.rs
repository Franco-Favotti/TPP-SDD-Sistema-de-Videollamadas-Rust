use crate::{client::rand::generate_random_bytes, logger::Logger};
use crate::errors::Error;

/// Crea un STUN Binding Request según RFC 5389
/// Retorna el mensaje completo y el transaction ID
pub fn create_binding_request() -> Result<(Vec<u8>, [u8; 12]), Error> {
    let mut msg = Vec::new();

    // STUN Message Type: Binding Request (0x0001)
    msg.extend_from_slice(&[0x00, 0x01]);

    // Message Length: 0 (no attributes)
    msg.extend_from_slice(&[0x00, 0x00]);

    // Magic Cookie: 0x2112A442 (RFC 5389)
    msg.extend_from_slice(&[0x21, 0x12, 0xA4, 0x42]);

    // Transaction ID: 96 bits (12 bytes) aleatorios
    let transaction_id = generate_random_bytes::<12>();
    msg.extend_from_slice(&transaction_id);

    Ok((msg, transaction_id))
}

/// Valida que el buffer sea una respuesta STUN válida
/// Verifica el tipo de mensaje, magic cookie y transaction ID
pub fn is_valid_binding_response(buf: &[u8], tx_id: &[u8; 12], logger: &Logger) -> bool {
    // Mínimo: 20 bytes para el header STUN
    if buf.len() < 20 {
        return false;
    }

    // Message Type: Binding Success Response (0x0101)
    if buf[0] != 0x01 || buf[1] != 0x01 {
        logger.error(format!(
            "[STUN] Tipo de mensaje incorrecto: {:02x}{:02x}",
            buf[0], buf[1]
        ));
        return false;
    }

    // Magic Cookie: 0x2112A442
    if &buf[4..8] != [0x21, 0x12, 0xA4, 0x42] {
        logger.error("[STUN] Magic cookie inválido".to_string());
        return false;
    }

    // Transaction ID debe coincidir
    if &buf[8..20] != tx_id {
        logger.error("[STUN] Transaction ID no coincide".to_string());
        return false;
    }

    true
}

use std::net::{IpAddr, Ipv4Addr};

/// Parsea el atributo XOR-MAPPED-ADDRESS de una respuesta STUN
/// Retorna la IP pública y puerto del cliente según el servidor STUN
pub fn parse_xor_mapped_address(buf: &[u8], logger: &Logger) -> Option<(IpAddr, u16)> {
    if buf.len() < 20 {
        return None;
    }

    let mut i = 20; // Saltar header STUN (20 bytes)
    let magic_cookie = [0x21, 0x12, 0xA4, 0x42];

    // Iterar sobre los atributos
    while i + 4 <= buf.len() {
        let attr_type = u16::from_be_bytes([buf[i], buf[i + 1]]);
        let attr_len = u16::from_be_bytes([buf[i + 2], buf[i + 3]]) as usize;
        i += 4;

        // Verificar que no excedamos el buffer
        if i + attr_len > buf.len() {
            logger.error("[STUN] Atributo excede el tamaño del buffer".to_string());
            return None;
        }

        // XOR-MAPPED-ADDRESS (0x0020)
        if attr_type == 0x0020 {
            if attr_len < 8 {
                logger.error("[STUN] XOR-MAPPED-ADDRESS demasiado corto".to_string());
                return None;
            }

            // Byte 0: reservado, Byte 1: familia (0x01 = IPv4)
            let family = buf[i + 1];

            if family == 0x01 {
                // IPv4
                let xor_port = u16::from_be_bytes([buf[i + 2], buf[i + 3]]);
                let port = xor_port ^ 0x2112; // XOR con los primeros 16 bits del magic cookie

                // XOR de la dirección IP con el magic cookie completo
                let ip = [
                    buf[i + 4] ^ magic_cookie[0],
                    buf[i + 5] ^ magic_cookie[1],
                    buf[i + 6] ^ magic_cookie[2],
                    buf[i + 7] ^ magic_cookie[3],
                ];

                let ipv4 = Ipv4Addr::new(ip[0], ip[1], ip[2], ip[3]);
                return Some((IpAddr::V4(ipv4), port));
            } else if family == 0x02 {
                // IPv6 (no implementado, pero podría agregarse)
                logger.error("[STUN] IPv6 no soportado aún".to_string());
                return None;
            }
        }

        // Avanzar al siguiente atributo (con padding a múltiplo de 4)
        i += attr_len;
        let padding = (4 - (attr_len % 4)) % 4;
        i += padding;
    }

    logger.error("[STUN] No se encontró XOR-MAPPED-ADDRESS en la respuesta".to_string());
    None
}