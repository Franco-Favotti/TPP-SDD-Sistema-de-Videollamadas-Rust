use std::io::{self};
use std::net::UdpSocket;

/// Tipos de paquetes RTCP según RFC 3550
#[derive(Debug, Clone, Copy,PartialEq, Eq)]
pub enum RtcpPacketType {
    Sr = 200,   // Sender Report
    Rr = 201,   // Receiver Report
    Sdes = 202, // Source Description
    Bye = 203,  // Goodbye
    App = 204,  // Application-defined
}

/// Cabecera genérica de RTCP (común a todos los tipos)
#[derive(Debug, Clone)]
pub struct RtcpHeader {
    pub version: u8,        // normalmente 2
    pub padding: bool,
    pub report_count: u8,   // número de bloques de reporte o SSRCs
    pub packet_type: RtcpPacketType,
    pub length: u16,        // longitud en palabras de 32 bits menos 1
}

/// Paquete RTCP genérico (por ahora solo usamos BYE)
#[derive(Debug, Clone)]
pub struct RtcpPacket {
    pub header: RtcpHeader,
    pub ssrc: u32,    // identificadores de las fuentes
    pub reason: Option<String>,
}

impl RtcpPacket {
    /// Crea un paquete RTCP BYE listo para enviar
      pub fn new_bye(ssrc: u32, reason: Option<String>) -> Self {
        let reason_bytes = reason
            .as_ref()
            .map(|r| r.as_bytes().len() + 1) // 1 byte para len
            .unwrap_or(0);

        // 4 bytes header + 4 bytes SSRC + razón
        let total_bytes = 4 + 4 + reason_bytes;

        let length_words = (total_bytes + 3) / 4; // redondeo
        let length = (length_words - 1) as u16;

        Self {
            header: RtcpHeader {
                version: 2,
                padding: false,
                report_count: 1, // un solo SSRC
                packet_type: RtcpPacketType::Bye,
                length,
            },
            ssrc,
            reason,
        }
    }

    /// Serializa el paquete RTCP a bytes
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

    /// Envía el paquete RTCP a una dirección UDP
    pub fn send(&self, socket: &UdpSocket, addr: &str) -> io::Result<()> {
        let packet_bytes = self.to_bytes();
        socket.send_to(&packet_bytes, addr)?;
        Ok(())
    }

    pub fn from_bytes(bytes: &[u8]) -> Self {
        let first = bytes[0];
        let version = first >> 6;
        let padding = ((first >> 5) & 1) == 1;
        let report_count = first & 0x1F;

        let packet_type = match bytes[1] {
            200 => RtcpPacketType::Sr,
            201 => RtcpPacketType::Rr,
            202 => RtcpPacketType::Sdes,
            203 => RtcpPacketType::Bye,
            204 => RtcpPacketType::App,
            _ => RtcpPacketType::Bye, // no validación estricta
        };

        let length = u16::from_be_bytes([bytes[2], bytes[3]]);
        let ssrc = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);

        let mut reason = None;
        if packet_type == RtcpPacketType::Bye && bytes.len() > 8 {
            let reason_len = bytes[8] as usize;
            if bytes.len() >= 9 + reason_len {
                let r = &bytes[9 .. 9 + reason_len];
                reason = Some(String::from_utf8_lossy(r).to_string());
            }
        }

        Self {
            header: RtcpHeader {
                version,
                padding,
                report_count,
                packet_type,
                length,
            },
            ssrc,
            reason,
        }
    }


    pub fn is_rtcp(bytes: &[u8]) -> bool {
        if bytes.len() < 4 {
            return false;
        }

        let version = bytes[0] >> 6;
        if version != 2 {
            return false;
        }

        let pt = bytes[1];
        (200..=204).contains(&pt)
    }

}

/// Envia un paquete RTCP BYE
pub fn send_bye(socket: &UdpSocket, addr: &str, ssrc: u32, reason: Option<String>) -> io::Result<()> {
    let bye_packet = RtcpPacket::new_bye(ssrc, reason);
    bye_packet.send(socket, addr)
}
