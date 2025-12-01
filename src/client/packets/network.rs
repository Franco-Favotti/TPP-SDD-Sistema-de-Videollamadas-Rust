use crate::client::{packets::rtp::RtpPacket, rtcp::rtcp::RtcpPacket};

/// Representa un paquete de red que puede ser RTP o RTCP
#[derive(Debug, Clone)]
pub enum NetworkPacket {
    Rtp(RtpPacket),
    Rtcp(RtcpPacket),
}

impl NetworkPacket {
    /// Convierte el paquete a bytes para enviar por la red
    pub fn to_bytes(&self) -> Vec<u8> {
        match self {
            NetworkPacket::Rtp(rtp) => rtp.to_bytes(),
            NetworkPacket::Rtcp(rtcp) => rtcp.to_bytes(),
        }
    }
}
