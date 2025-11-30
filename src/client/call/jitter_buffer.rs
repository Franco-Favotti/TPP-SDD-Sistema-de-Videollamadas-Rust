use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use crate::client::packets::rtp::RtpPacket;

/// Número de secuencia es 16 bits → 0..=65535
const MAX_SEQ: u16 = u16::MAX;

fn seq_span(first: u16, last: u16) -> u32 {
    if last >= first {
        (last - first + 1) as u32
    } else {
        // Ejemplo: first = 65530, last = 3
        (MAX_SEQ - first + 1) as u32 + (last as u32) + 1
    }
}

pub struct FrameBucket {
    packets: BTreeMap<u16, RtpPacket>,
    has_marker: bool,
    last_seq: Option<u16>,
    first_arrival: Instant,
}

pub struct JitterBuffer {
    frames: HashMap<(u32, u32), FrameBucket>, // (ssrc, timestamp)
    timeout: Duration,
}

impl JitterBuffer {
    /// `timeout_ms` es el tiempo máximo que esperamos a que llegue
    /// **todos** los paquetes de un frame antes de descartarlo.
    pub fn new(timeout_ms: u64) -> Self {
        Self {
            frames: HashMap::new(),
            timeout: Duration::from_millis(timeout_ms),
        }
    }

    pub fn insert(&mut self, ssrc: u32, pkt: RtpPacket) {
        let ts = pkt.header.timestamp;
        let seq = pkt.header.sequence_number;

        let key = (ssrc, ts);
        let bucket = self.frames.entry(key).or_insert_with(|| FrameBucket {
            packets: BTreeMap::new(),
            has_marker: false,
            last_seq: None,
            first_arrival: Instant::now(),
        });

        bucket.packets.insert(seq, pkt.clone());

        if pkt.header.marker {
            bucket.has_marker = true;
            bucket.last_seq = Some(seq);
        }
    }

    /// Devuelve frames completos listo para usar.
    pub fn get_frame_ready(&mut self) -> Option<(u32, Vec<u8>)> {
        let now = Instant::now();

        // Buscar el frame con el TIMESTAMP MÁS BAJO que esté completo
        let mut ready_key: Option<(u32, u32)> = None;
        let mut min_timestamp = u32::MAX;

        for (key, bucket) in self.frames.iter() {
            if !bucket.has_marker {
                continue;
            }

            if let Some(last_seq) = bucket.last_seq {
                let first_seq = *bucket.packets.keys().next().unwrap();
                let expected = seq_span(first_seq, last_seq);
                let received = bucket.packets.len() as u32;

                if expected == received {
                    let (_ssrc, timestamp) = *key;
                    if timestamp < min_timestamp {
                        min_timestamp = timestamp;
                        ready_key = Some(*key);
                    }
                }
            }
        }

        // Si encontramos un frame completo, enviarlo
        if let Some(key) = ready_key {
            let bucket = self.frames.remove(&key).unwrap();
            // println!("[JB] Sending COMPLETE frame SSRC {} TS {}", key.0, key.1);
            return Some(assemble_frame(bucket));
        }

        // No hay frames completos listos - limpiar buckets expirados
        let mut to_drop = Vec::new();

        for (key, bucket) in self.frames.iter() {
            if now.duration_since(bucket.first_arrival) > self.timeout {
                to_drop.push(*key);
            }
        }

        // Eliminar frames incompletos expirados
        for key in to_drop {
            self.frames.remove(&key);
        }

        None
    }
}

fn assemble_frame(bucket: FrameBucket) -> (u32, Vec<u8>) {
    // El SSRC está en la clave del hashmap, pero lo pasamos por aquí
    // para mantener la firma original.
    let ssrc = bucket
        .packets
        .values()
        .next()
        .map(|p| p.header.ssrc)
        .unwrap_or(0);
    let mut data = Vec::new();
    for pkt in bucket.packets.values() {
        data.extend_from_slice(&pkt.payload);
    }
    (ssrc, data)
}
