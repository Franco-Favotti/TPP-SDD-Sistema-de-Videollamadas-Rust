use crate::client::rtcp::rtcp::{ReceptionReportBlock, RtcpHeader, RtcpPacketType};

/// Representa las estadisticas locales de los paquetes RTP enviados, se usa en el SR (Sender Report)
#[derive(Debug, Default, Clone)]
pub struct LocalRtcpStats {
    pub packets_sent: u32,
    pub bytes_sent: u32,
    pub last_rtp_timestamp: u32,
}

/// Son los bits que se utilizan para serializar/deserializar la informacion de los SR
#[derive(Debug, Clone)]
pub struct RtcpSenderInfo {
    pub ntp_timestamp: u64, // 64 bits (8 bytes)
    pub rtp_timestamp: u32, // 32 bits (4 bytes)
    pub packet_count: u32,  // 32 bits (4 bytes)
    pub octet_count: u32,   // 32 bits (4 bytes)
}

#[derive(Debug, Clone)]
pub struct SrPacket {
    pub header: RtcpHeader,
    pub ssrc: u32,
    pub sender_info: RtcpSenderInfo,
    pub reports: Vec<ReceptionReportBlock>,
}

impl SrPacket {
    pub fn to_bytes(&self) -> Vec<u8> {
        let report_count = self.reports.len() as u8;

        // 4 (header) + 4 (ssrc) + 20 (sender_info) + 24 * report_count
        let rtcp_body_len = 4 + 4 + 20 + 24 * self.reports.len();
        debug_assert_eq!(rtcp_body_len % 4, 0);
        let length_words = (rtcp_body_len / 4) as u16;
        let length_field = length_words - 1;

        // Clonamos el header y ajustamos report_count + length
        let mut header = self.header.clone();
        header.report_count = report_count;
        header.length = length_field;

        let mut bytes = Vec::with_capacity(rtcp_body_len);

        // --- Header RTCP ---
        let first_byte =
            (header.version << 6) | ((header.padding as u8) << 5) | (header.report_count & 0x1F);
        bytes.push(first_byte);
        bytes.push(header.packet_type as u8);
        bytes.extend_from_slice(&header.length.to_be_bytes());

        // --- SSRC del sender ---
        bytes.extend_from_slice(&self.ssrc.to_be_bytes());

        // --- SenderInfo ---
        bytes.extend_from_slice(&self.sender_info.ntp_timestamp.to_be_bytes());
        bytes.extend_from_slice(&self.sender_info.rtp_timestamp.to_be_bytes());
        bytes.extend_from_slice(&self.sender_info.packet_count.to_be_bytes());
        bytes.extend_from_slice(&self.sender_info.octet_count.to_be_bytes());

        // --- Report blocks ---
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

        let mut idx = 4;

        let ssrc = u32::from_be_bytes(bytes[idx..idx + 4].try_into().unwrap());
        idx += 4;

        let ntp_timestamp = u64::from_be_bytes(bytes[idx..idx + 8].try_into().unwrap());
        idx += 8;

        let rtp_timestamp = u32::from_be_bytes(bytes[idx..idx + 4].try_into().unwrap());
        idx += 4;

        let packet_count = u32::from_be_bytes(bytes[idx..idx + 4].try_into().unwrap());
        idx += 4;

        let octet_count = u32::from_be_bytes(bytes[idx..idx + 4].try_into().unwrap());
        idx += 4;

        let sender_info = RtcpSenderInfo {
            ntp_timestamp,
            rtp_timestamp,
            packet_count,
            octet_count,
        };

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

        SrPacket {
            header: RtcpHeader {
                version,
                padding,
                report_count,
                packet_type: RtcpPacketType::Sr,
                length,
            },
            ssrc,
            sender_info,
            reports,
        }
    }
}
