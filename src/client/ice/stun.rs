/// funcionalidades de STUN

use crate::client::ice::utils;
use crate::errors::Error;

pub fn create_binding_request() -> Result<Vec<u8>, Error> {
    let mut msg = Vec::new();

    msg.extend_from_slice(&[0x00, 0x01]); // Binding Request
    msg.extend_from_slice(&[0x00, 0x00]); // Length
    msg.extend_from_slice(&[0x21, 0x12, 0xA4, 0x42]); // Magic cookie

    let transaction_id = utils::generate_random_bytes::<12>();
    msg.extend_from_slice(&transaction_id);

    Ok(msg)
}

pub fn is_valid_binding_response(data: &[u8]) -> bool {
    if data.len() < 20 {
        return false;
    }

    data[0] == 0x01 && data[1] == 0x01
}
