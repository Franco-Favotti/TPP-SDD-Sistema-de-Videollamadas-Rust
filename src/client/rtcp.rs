use std::io::{self};
use std::net::UdpSocket;

///Tipos de paquetes RTCP según RFC 3550
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RtcpPacketType {
    Sr = 200,   // Sender Report
    Rr = 201,   // Receiver Report
    Sdes = 202, // Source Description
    Bye = 203,  // Goodbye
    App = 204,  // Application-defined
}

///Cabecera genérica de RTCP (común a todos los tipos)
#[derive(Debug, Clone)]
pub struct RtcpHeader {
    pub version: u8, // normalmente 2
    pub padding: bool,
    pub report_count: u8, // número de bloques de reporte o SSRCs
    pub packet_type: RtcpPacketType,
    pub length: u16, // longitud en palabras de 32 bits menos 1
}

///Paquete RTCP genérico (por ahora solo usamos BYE)
#[derive(Debug, Clone)]
pub struct RtcpPacket {
    pub header: RtcpHeader,
    pub ssrc: u32, // identificadores de las fuentes
    pub reason: Option<String>,
}

impl RtcpPacket {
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

    ///Envía el paquete RTCP a una dirección UDP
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
                let r = &bytes[9..9 + reason_len];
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

///Envia un paquete RTCP BYE
pub fn send_bye(
    socket: &UdpSocket,
    addr: &str,
    ssrc: u32,
    reason: Option<String>,
) -> io::Result<()> {
    let bye_packet = RtcpPacket::new_bye(ssrc, reason);
    bye_packet.send(socket, addr)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::UdpSocket;

    ///Crea un paquete RTCP BYE sin razón y verifica los valores por defecto.
    #[test]
    fn test_new_bye_without_reason() {
        let ssrc = 0x12345678;
        let packet = RtcpPacket::new_bye(ssrc, None);

        assert_eq!(packet.header.version, 2);
        assert!(!packet.header.padding);
        assert_eq!(packet.header.report_count, 1);
        assert_eq!(packet.header.packet_type, RtcpPacketType::Bye);
        assert_eq!(packet.ssrc, ssrc);
        assert_eq!(packet.reason, None);
    }

    ///Crea un paquete RTCP BYE con una razón y verifica que se calcule correctamente la longitud.
    #[test]
    fn test_new_bye_with_reason() {
        let reason = Some("Cierre de sesion".to_string());
        let packet = RtcpPacket::new_bye(0x11223344, reason.clone());

        assert_eq!(packet.header.packet_type, RtcpPacketType::Bye);
        assert_eq!(packet.reason, reason);

        let total_bytes = 4 + 4 + ("Cierre de sesion".len() + 1);
        let expected_length = (total_bytes.div_ceil(4) - 1) as u16;
        assert_eq!(packet.header.length, expected_length);
    }

    ///Verifica que la serialización genere los bytes esperados (sin razón).
    #[test]
    fn test_to_bytes_no_reason() {
        let packet = RtcpPacket::new_bye(0xAABBCCDD, None);
        let bytes = packet.to_bytes();

        assert_eq!(bytes[0], 0b10000001);

        assert_eq!(bytes[1], 203);

        assert_eq!(&bytes[4..8], &0xAABBCCDDu32.to_be_bytes());
    }

    ///Verifica que la serialización incluya la razón con padding a múltiplos de 4.
    #[test]
    fn test_to_bytes_with_reason_padding() {
        let reason = Some("Bye".to_string());
        let packet = RtcpPacket::new_bye(0x01020304, reason.clone());
        let bytes = packet.to_bytes();

        assert_eq!(bytes[0] >> 6, 2);
        assert_eq!(bytes[1], 203);

        let reason_len = bytes[8] as usize;
        assert_eq!(reason_len, 3);
        let reason_str = std::str::from_utf8(&bytes[9..9 + reason_len]).unwrap();
        assert_eq!(reason_str, "Bye");

        assert_eq!(bytes.len() % 4, 0);
    }

    ///Prueba que se pueda reconstruir correctamente un paquete desde bytes
    #[test]
    fn test_from_bytes() {
        let original = RtcpPacket::new_bye(0x55667788, None);
        let bytes = original.to_bytes();
        let parsed = RtcpPacket::from_bytes(&bytes);

        assert_eq!(parsed.header.version, 2);
        assert_eq!(parsed.header.packet_type, RtcpPacketType::Bye);
        assert_eq!(parsed.ssrc, 0x55667788);
        assert_eq!(parsed.reason, None);
    }

    ///Verifica que la detección de paquete RTCP funcione correctamente.
    #[test]
    fn test_is_rtcp_valid_and_invalid() {
        let packet = RtcpPacket::new_bye(0xDEADBEEF, None);
        let bytes = packet.to_bytes();

        assert!(RtcpPacket::is_rtcp(&bytes));

        let mut invalid_bytes = bytes.clone();
        invalid_bytes[0] = 0b00000001;
        assert!(!RtcpPacket::is_rtcp(&invalid_bytes));

        let short = vec![1, 2];
        assert!(!RtcpPacket::is_rtcp(&short));
    }

    ///Test del envío real usando un socket UDP local
    #[test]
    fn test_send_bye_over_udp() {
        let recv_socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let local_addr = recv_socket.local_addr().unwrap();

        let send_socket = UdpSocket::bind("127.0.0.1:0").unwrap();

        send_bye(
            &send_socket,
            &local_addr.to_string(),
            0x10203040,
            Some("Test".into()),
        )
        .unwrap();

        let mut buf = [0u8; 1500];
        let (size, _) = recv_socket.recv_from(&mut buf).unwrap();
        let received = &buf[..size];

        assert!(RtcpPacket::is_rtcp(received));

        let parsed = RtcpPacket::from_bytes(received);
        assert_eq!(parsed.ssrc, 0x10203040);
        assert_eq!(parsed.reason, Some("Test".into()));
    }
}
