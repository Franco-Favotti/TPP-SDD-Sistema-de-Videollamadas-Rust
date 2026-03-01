use crate::client::{packets::rtp::RtpPacket, rtcp::packet::RtcpPacket};

/// Representa un paquete de red que puede ser RTP, RTCP o Data Channel
#[derive(Debug, Clone)]
pub enum NetworkPacket {
    Rtp(RtpPacket),
    Rtcp(RtcpPacket),
    DataChannel(Vec<u8>), // ← AGREGADO para soporte de Data Channel
}

impl NetworkPacket {
    /// Convierte el paquete a bytes para enviar por la red
    pub fn to_bytes(&self) -> Vec<u8> {
        match self {
            NetworkPacket::Rtp(rtp) => rtp.to_bytes(),
            NetworkPacket::Rtcp(rtcp) => rtcp.to_bytes(),
            NetworkPacket::DataChannel(data) => {
                // ✅ FIX: Validar tamaño ANTES de enviar
                if data.len() > 65535 {
                    eprintln!(
                        "[CRITICAL] DC payload too large: {} bytes (max 65535)",
                        data.len()
                    );
                    return Vec::new(); // No enviar
                }

                let mut bytes = Vec::with_capacity(3 + data.len());
                bytes.push(0xDC);
                let len = data.len() as u16;
                bytes.extend_from_slice(&len.to_be_bytes());
                bytes.extend_from_slice(data);
                bytes
            }
        }
    }

    /// ← AGREGADO: Verificar si un paquete es Data Channel
    pub fn is_data_channel(data: &[u8]) -> bool {
        !data.is_empty() && data[0] == 0xDC
    }

    /// ← AGREGADO: Extraer payload de un paquete Data Channel
    pub fn from_data_channel_bytes(data: &[u8]) -> Result<Vec<u8>, String> {
        if data.len() < 3 {
            return Err("Data Channel packet too short".to_string());
        }
        if data[0] != 0xDC {
            return Err("Not a Data Channel packet".to_string());
        }

        let len = u16::from_be_bytes([data[1], data[2]]) as usize;

        // ✅ FIX: Validar longitud declarada vs real
        if data.len() < 3 + len {
            return Err(format!(
                "Data Channel packet truncated: declared {} bytes, got {} bytes",
                len,
                data.len() - 3
            ));
        }

        // ✅ FIX: Solo extraer los bytes declarados
        Ok(data[3..3 + len].to_vec())
    }
}
