use std::time::Instant;

use crate::client::rtcp::rtcp::{ReceptionReportBlock, RtcpHeader, RtcpPacketType};

/// Representa las estadisticas remotas de los paquetes RTP recibidos de cada peer (asociado a un ssrc), se usa en el RR (Receiver Report)
#[derive(Debug, Clone)]
pub struct RemoteRtcpStats {
    pub base_seq: u32,
    pub highest_seq: u32,
    pub packets_received: u32,
    pub cumulative_lost: i32,
    pub jitter: u32,
    pub transit: i64,

    pub last_sr_ntp: u32,
    pub last_sr_arrival: Instant,

    // Para jitter/tiempo
    pub clock_rate: u32,
    pub first_arrival: Instant,
    pub first_rtp_timestamp: u32,
}

#[derive(Debug, Clone)]
pub struct RrPacket {
    pub header: RtcpHeader,
    pub ssrc: u32,
    pub reports: Vec<ReceptionReportBlock>,
}

impl RrPacket {
    pub fn to_bytes(&self) -> Vec<u8> {
        let report_count = self.reports.len() as u8;

        // 4 (header) + 4 (ssrc) + 24 * report_count
        let rtcp_body_len = 4 + 4 + 24 * self.reports.len();
        debug_assert_eq!(rtcp_body_len % 4, 0);
        let length_words = (rtcp_body_len / 4) as u16;
        let length_field = length_words - 1;

        let mut header = self.header.clone();
        header.report_count = report_count;
        header.length = length_field;

        let mut bytes = Vec::with_capacity(rtcp_body_len);

        let first_byte =
            (header.version << 6) | ((header.padding as u8) << 5) | (header.report_count & 0x1F);
        bytes.push(first_byte);
        bytes.push(header.packet_type as u8);
        bytes.extend_from_slice(&header.length.to_be_bytes());

        // SSRC del receiver (tu SSRC local)
        bytes.extend_from_slice(&self.ssrc.to_be_bytes());

        // Report blocks
        for rb in &self.reports {
            bytes.extend_from_slice(&rb.to_bytes());
        }

        debug_assert_eq!(bytes.len(), rtcp_body_len);
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Self {
        let first = bytes[0];
        let version = first >> 6;
        let padding = ((first >> 5) & 1) == 1;
        let report_count = first & 0x1F;

        let length = u16::from_be_bytes([bytes[2], bytes[3]]);
        let ssrc = u32::from_be_bytes(bytes[4..8].try_into().unwrap());

        let mut idx = 8;
        let mut reports = Vec::new();

        for _ in 0..report_count {
            if idx + 24 > bytes.len() {
                break;
            }

            let rb = ReceptionReportBlock {
                ssrc: u32::from_be_bytes(bytes[idx..idx + 4].try_into().unwrap()),
                fraction_lost: bytes[idx + 4],
                cumulative_lost: (((bytes[idx + 5] as i32) << 16)
                    | ((bytes[idx + 6] as i32) << 8)
                    | (bytes[idx + 7] as i32)),
                highest_seq: u32::from_be_bytes(bytes[idx + 8..idx + 12].try_into().unwrap()),
                jitter: u32::from_be_bytes(bytes[idx + 12..idx + 16].try_into().unwrap()),
                lsr: u32::from_be_bytes(bytes[idx + 16..idx + 20].try_into().unwrap()),
                dlsr: u32::from_be_bytes(bytes[idx + 20..idx + 24].try_into().unwrap()),
            };

            reports.push(rb);
            idx += 24;
        }

        RrPacket {
            header: RtcpHeader {
                version,
                padding,
                report_count,
                packet_type: RtcpPacketType::Rr,
                length,
            },
            ssrc,
            reports,
        }
    }
}
