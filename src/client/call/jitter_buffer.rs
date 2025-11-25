use std::collections::BTreeMap;

use std::collections::HashMap;
use std::time::Duration;
use std::time::Instant;

use crate::client::packets::rtp::RtpPacket;

pub struct FrameBucket {
    packets: BTreeMap<u16, RtpPacket>,
    has_marker: bool,
    last_seq: Option<u16>,
    first_arrival: Instant,
}
pub struct JitterBuffer { 
    frames: HashMap<(u32, u32), FrameBucket>, // (timestamp, ssrc)
    timeout: Duration,
}

impl JitterBuffer {

    pub fn new(timeout_ms: u64) -> Self {
        let frames = HashMap::new();
        let timeout = Duration::from_millis(timeout_ms);
        Self { 
            frames,
            timeout,
        }
    }


    pub fn insert(&mut self, ssrc: u32, pkt: RtpPacket) {
        let ts = pkt.header.timestamp;
        let seq = pkt.header.sequence_number;

        let key = (ssrc, ts);

        let bucket = self.frames.entry(key)
            .or_insert_with(|| FrameBucket {
                packets: BTreeMap::new(),
                has_marker: false,
                last_seq: None,
                first_arrival: Instant::now(),
            });

        bucket.packets.insert(seq, pkt.clone());

        // Si tiene marker bit → registrar último seq
        if pkt.header.marker {
            bucket.has_marker = true;
            bucket.last_seq = Some(seq);
        }
    }


    pub fn get_frame_ready(&mut self) -> Option<(u32, Vec<u8>)> {
        let now = Instant::now();
        let mut ready_key: Option<(u32, u32)> = None;

        // 1) Buscar frame listo (solo lectura)
        for (&key, bucket) in self.frames.iter() {
            // key = (ssrc, timestamp)

            // Si el timeout ya paso se entrega como este el frame
            if now.duration_since(bucket.first_arrival) > self.timeout {
                ready_key = Some(key);
                break;
            }

            // Si todavia no llego el marker esperamos
            if !bucket.has_marker {
                continue;
            }

            // Si llegó marker, revisar si están todos los seq
            if let Some(last_seq) = bucket.last_seq {
                let first_seq = *bucket.packets.keys().next().unwrap();
                let expected = (first_seq..=last_seq).count();
                let received = bucket.packets.len();

                if expected == received {
                    ready_key = Some(key);
                    break;
                }
            }
        }

        let key = ready_key?;

        // Removerlo del hashmap
        let bucket = self.frames.remove(&key)?;
        let (ssrc, _timestamp) = key;

        let mut data = Vec::new();
        for pkt in bucket.packets.values() {
            data.extend_from_slice(&pkt.payload);
        }

        Some((ssrc, data))
    }


}