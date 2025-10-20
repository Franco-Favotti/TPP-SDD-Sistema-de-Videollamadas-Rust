use crate::client::rand::generate_random_bytes;
use crate::errors::Error;

pub fn create_binding_request() -> Result<Vec<u8>, Error> {
    let mut msg = Vec::new();
    msg.extend_from_slice(&[0x00, 0x01]);
    msg.extend_from_slice(&[0x00, 0x00]);
    msg.extend_from_slice(&[0x21, 0x12, 0xA4, 0x42]);
    let transaction_id = generate_random_bytes::<12>();
    msg.extend_from_slice(&transaction_id);
    Ok(msg)
}
