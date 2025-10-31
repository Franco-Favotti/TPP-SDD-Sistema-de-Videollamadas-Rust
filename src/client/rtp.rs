use crate::errors::Error;
use std::sync::atomic::{AtomicU16, AtomicU32, Ordering};

// https://datatracker.ietf.org/doc/html/rfc3550#section-5
#[derive(Debug, Clone)]
pub struct RtpHeader {
    /// Version del protocol (2 bits)
    pub version: u8,
    /// Si el header tiene padding o no (1 bit)
    pub padding: bool,
    /// Si tiene alguna extension o no (1 bit)
    pub extension: bool,
    /// Cuenta la cantidad de mezclas de fuentes (4 bits)
    pub csrc_count: u8,
    /// Si existe un marker para ver donde termina o empieza un nuevo frame (1 bit)
    pub marker: bool,
    /// Identifica el tipo de payload que va a tener (7 bits)
    pub payload_type: u8,
    /// Numero incremental por cada paquete RTP enviado (16 bits)
    pub sequence_number: u16,
    /// Momento de reproducción de los paquetes (32 bits)
    pub timestamp: u32,
    /// Numero identificador del emisor (32 bits)
    pub ssrc: u32,
}

impl RtpHeader {
    pub fn new(sequence_number: u16, timestamp: u32, ssrc: u32) -> Self {
        RtpHeader {
            version: 2,
            padding: false,
            extension: false,
            csrc_count: 0,
            marker: false,
            payload_type: 96, // Dynamic payload type para datos de aplicación
            sequence_number,
            timestamp,
            ssrc,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RtpPacket {
    pub header: RtpHeader,
    pub payload: Vec<u8>,
}

impl RtpPacket {
    pub fn new(sequence_number: u16, timestamp: u32, ssrc: u32, payload: Vec<u8>) -> Self {
        let header = RtpHeader::new(sequence_number, timestamp, ssrc);
        RtpPacket { header, payload }
    }

    /// Convierte el paquete RTP a bytes listos para enviar
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut rtp_packet = Vec::new();

        // Byte 0: V(2) | P(1) | X(1) | CC(4)
        let b0 = (self.header.version << 6)
            | ((self.header.padding as u8) << 5)
            | ((self.header.extension as u8) << 4)
            | (self.header.csrc_count & 0b0000_1111);

        // Byte 1: M(1) | PT(7)
        let b1 = ((self.header.marker as u8) << 7) | (self.header.payload_type & 0b0111_1111);

        rtp_packet.push(b0);
        rtp_packet.push(b1);

        // Sequence number (2 bytes)
        rtp_packet.extend_from_slice(&self.header.sequence_number.to_be_bytes());

        // Timestamp (4 bytes)
        rtp_packet.extend_from_slice(&self.header.timestamp.to_be_bytes());

        // SSRC (4 bytes)
        rtp_packet.extend_from_slice(&self.header.ssrc.to_be_bytes());

        // Payload
        rtp_packet.extend_from_slice(&self.payload);

        rtp_packet
    }

    /// Recibe los bytes y devuelve un paquete Rtp
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() < 12 {
            return Err(Error::CriticalIO(String::from(
                "Paquete RTP demasiado corto (mínimo 12 bytes)",
            )));
        }

        let b0 = bytes[0];
        let b1 = bytes[1];

        // Extraer campos del primer byte
        let version = b0 >> 6;
        let padding = (b0 & 0b0010_0000) != 0;
        let extension = (b0 & 0b0001_0000) != 0;
        let csrc_count = b0 & 0b0000_1111;

        // Extraer campos del segundo byte
        let marker = (b1 & 0b1000_0000) != 0;
        let payload_type = b1 & 0b0111_1111;

        // Extraer sequence number
        let sequence_number = u16::from_be_bytes([bytes[2], bytes[3]]);

        // Extraer timestamp
        let timestamp = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);

        // Extraer SSRC
        let ssrc = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);

        // El payload empieza desde el byte 12
        let payload = bytes[12..].to_vec();

        let header = RtpHeader {
            version,
            padding,
            extension,
            csrc_count,
            marker,
            payload_type,
            sequence_number,
            timestamp,
            ssrc,
        };

        Ok(RtpPacket { header, payload })
    }

    /// Verifica si un paquete de bytes es RTP válido
    pub fn is_rtp(bytes: &[u8]) -> bool {
        if bytes.len() < 12 {
            return false;
        }

        let version = bytes[0] >> 6;
        if version != 2 {
            return false;
        }

        let pt = bytes[1] & 0x7F; // RTCP usa valores > 127 si se interpretara igual

        // RTP usa payload types fuera del rango RTCP
        !(200..=204).contains(&pt)
    }

}

/// Sesión RTP que mantiene el estado para enviar/recibir paquetes
pub struct RtpSession {
    ssrc: u32,
    sequence_number: AtomicU16,
    timestamp: AtomicU32,
    clock_rate: u32, // Hz - para calcular timestamps
}

impl RtpSession {
    /// Crea una nueva sesión RTP
    pub fn new(ssrc: u32, clock_rate: u32) -> Self {
        RtpSession {
            ssrc,
            sequence_number: AtomicU16::new(rand::random_u16()),
            timestamp: AtomicU32::new(0),
            clock_rate,
        }
    }

    /// Genera un SSRC aleatorio basado en timestamp y otras fuentes de entropía
    pub fn generate_ssrc() -> u32 {
        use std::time::{SystemTime, UNIX_EPOCH};

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);

        // Mezclar varios componentes para generar SSRC único
        ((nanos & 0xFFFFFFFF) as u32)
            .wrapping_mul(2654435761) // Número primo para mejor distribución
            .wrapping_add(rand::random_u32())
    }

    /// Crea un paquete RTP con el payload dado
    pub fn create_packet(&self, payload: Vec<u8>) -> RtpPacket {
        let seq = self.sequence_number.fetch_add(1, Ordering::SeqCst);
        let ts = self.timestamp.load(Ordering::SeqCst);

        RtpPacket::new(seq, ts, self.ssrc, payload)
    }

    /// Avanza el timestamp según el tiempo transcurrido
    /// duration_ms: duración en milisegundos desde el último paquete
    pub fn advance_timestamp(&self, duration_ms: u32) {
        let increment = (self.clock_rate * duration_ms) / 1000;
        self.timestamp.fetch_add(increment, Ordering::SeqCst);
    }

    /// Obtiene el sequence number actual sin incrementarlo
    pub fn current_sequence(&self) -> u16 {
        self.sequence_number.load(Ordering::SeqCst)
    }

    /// Obtiene el timestamp actual
    pub fn current_timestamp(&self) -> u32 {
        self.timestamp.load(Ordering::SeqCst)
    }

    /// Obtiene el SSRC de esta sesión
    pub fn ssrc(&self) -> u32 {
        self.ssrc
    }
}

mod rand {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn xorshift_state() -> u64 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);

        let counter = COUNTER.fetch_add(1, Ordering::SeqCst);
        let ptr = &counter as *const _ as u64;

        nanos as u64 ^ counter ^ ptr
    }

    pub fn random_u16() -> u16 {
        let mut x = xorshift_state();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x & 0xFFFF) as u16
    }

    pub fn random_u32() -> u32 {
        let mut x = xorshift_state();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x & 0xFFFFFFFF) as u32
    }
}
