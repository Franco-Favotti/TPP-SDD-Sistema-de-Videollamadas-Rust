use crate::client::rtcp::rtcp::{RtcpHeader, RtcpPacketType};

#[derive(Debug, Clone)]
pub struct ByePacket {
    pub header: RtcpHeader,
    pub ssrc: u32,
    pub reason: Option<String>,
}

impl ByePacket {
    ///Crea un paquete RTCP BYE listo para enviar
    pub fn new_bye(ssrc: u32, reason: Option<String>) -> Self {
        let reason_bytes = reason
            .as_ref()
            .map(|r| r.len() + 1) // 1 byte para len
            .unwrap_or(0);

        // 4 bytes header + 4 bytes SSRC + razón
        let total_bytes = 4 + 4 + reason_bytes;

        let length_words = total_bytes.div_ceil(4);
        let length = (length_words - 1) as u16;

        let header = RtcpHeader {
            version: 2,
            padding: false,
            report_count: 1, // un solo SSRC
            packet_type: RtcpPacketType::Bye,
            length,
        };

        ByePacket {
            header,
            ssrc,
            reason,
        }
    }

    /// Deserializa el paquete RTCP BYE desde bytes
    pub fn from_bytes(bytes: &[u8]) -> Self {
        // [1] Parsear Header (4 bytes)
        let first = bytes[0];
        let version = first >> 6;
        let padding = ((first >> 5) & 1) == 1;
        let report_count = first & 0x1F;
        let length = u16::from_be_bytes([bytes[2], bytes[3]]);

        // [2] Parsear SSRC (4 bytes)
        let ssrc = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);

        // [3] Parsear Razón (Si existe)
        let mut reason = None;
        let mut offset: usize = 8;

        if bytes.len() > offset {
            let reason_len = bytes[offset] as usize;
            offset += 1;

            if bytes.len() >= offset + reason_len {
                let r = &bytes[offset..offset + reason_len];
                reason = Some(String::from_utf8_lossy(r).to_string());
            }
        }

        ByePacket {
            header: RtcpHeader {
                version,
                padding,
                report_count,
                packet_type: RtcpPacketType::Bye,
                length,
            },
            ssrc,
            reason,
        }
    }

    ///Serializa el paquete RTCP a bytes
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();

        // Primer byte: version (2 bits), padding (1 bit), report_count (5 bits)
        let first_byte = (self.header.version << 6)
            | ((self.header.padding as u8) << 5)
            | (self.header.report_count & 0x1F);
        bytes.push(first_byte);

        // Segundo byte: tipo de paquete
        bytes.push(self.header.packet_type as u8);

        // Longitud (16 bits, big endian)
        bytes.extend_from_slice(&self.header.length.to_be_bytes());

        // SSRC
        bytes.extend_from_slice(&self.ssrc.to_be_bytes());

        // Razón del BYE si existe
        if let Some(reason) = &self.reason {
            let reason_bytes = reason.as_bytes();
            bytes.push(reason_bytes.len() as u8);
            bytes.extend_from_slice(reason_bytes);
            if bytes.len() % 4 != 0 {
                // Padding a múltiplo de 4 bytes
                let padding = 4 - (bytes.len() % 4);
                bytes.extend(vec![0; padding]);
            }
        }
        bytes
    }

    // ///Envía el paquete RTCP a una dirección UDP
    // pub fn send(&self, socket: &UdpSocket, addr: &str) -> io::Result<()> {
    //     let packet_bytes = self.to_bytes();
    //     socket.send_to(&packet_bytes, addr)?;
    //     Ok(())
    // }

    // ///Envia un paquete RTCP BYE
    // pub fn send_bye(
    //     socket: &UdpSocket,
    //     addr: &str,
    //     ssrc: u32,
    //     reason: Option<String>,
    // ) -> io::Result<()> {
    //     let bye_packet = RtcpPacket::new_bye(ssrc, reason);
    //     bye_packet.send(socket, addr)
    // }
}
