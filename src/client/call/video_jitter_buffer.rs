use std::collections::{BTreeMap, HashMap, VecDeque};
use std::time::{Duration, Instant};

use crate::client::packets::rtp::RtpPacket;

const MAX_SEQ: u16 = u16::MAX;

fn seq_span(first: u16, last: u16) -> u32 {
    if last >= first {
        (last - first + 1) as u32
    } else {
        (MAX_SEQ - first + 1) as u32 + (last as u32) + 1
    }
}

fn seq_less_than(a: u16, b: u16) -> bool {
    let diff = b.wrapping_sub(a);
    diff < 32768
}

fn seq_distance(from: u16, to: u16) -> u16 {
    to.wrapping_sub(from)
}

fn has_continuous_sequence(bucket: &FrameBucket) -> bool {
    if bucket.packets.is_empty() {
        return false;
    }
    let seqs: Vec<u16> = bucket.packets.keys().copied().collect();
    for i in 1..seqs.len() {
        if seqs[i] != seqs[i - 1].wrapping_add(1) {
            return false;
        }
    }
    true
}

fn is_valid_vp8_start(payload: &[u8]) -> bool {
    if payload.len() < 3 {
        return false;
    }
    let tag = payload[0];
    let key_frame = (tag & 1) == 0;
    let version = (tag >> 1) & 7;
    if version > 3 {
        return false;
    }
    if key_frame {
        if payload.len() < 10 {
            return false;
        }
        if payload[3] != 0x9d || payload[4] != 0x01 || payload[5] != 0x2a {
            return false;
        }
    }
    true
}

pub struct FrameBucket {
    packets: BTreeMap<u16, RtpPacket>,
    has_marker: bool,
    last_seq: Option<u16>,
    first_seq: Option<u16>,
    first_arrival: Instant,
}

pub struct VideoJitterBuffer {
    frames: HashMap<(u32, u32), FrameBucket>,
    timeout: Duration,
    ordered_timestamps: VecDeque<(u32, u32)>,
    last_emitted_ts: HashMap<u32, u32>,
    frames_emitted: HashMap<u32, u32>,
    next_expected_seq: HashMap<u32, u16>,
    last_emitted_end_seq: HashMap<u32, u16>, // FIX SRTP
    max_frames_in_buffer: usize,
    max_packets_per_frame: usize,
}

impl VideoJitterBuffer {
    pub fn new(timeout_ms: u64) -> Self {
        Self {
            frames: HashMap::new(),
            timeout: Duration::from_millis(timeout_ms),
            ordered_timestamps: VecDeque::new(),
            last_emitted_ts: HashMap::new(),
            frames_emitted: HashMap::new(),
            next_expected_seq: HashMap::new(),
            last_emitted_end_seq: HashMap::new(),
            max_frames_in_buffer: 50,
            max_packets_per_frame: 600,
        }
    }

    pub fn insert(&mut self, ssrc: u32, pkt: RtpPacket) {
        let ts = pkt.header.timestamp;
        let seq = pkt.header.sequence_number;
        let key = (ssrc, ts);

        // FIX SRTP: descartar paquetes viejos
        if let Some(last_end) = self.last_emitted_end_seq.get(&ssrc) {
            if !seq_less_than(*last_end, seq) {
                return;
            }
        }

        if self.frames.len() >= self.max_frames_in_buffer {
            self.cleanup_oldest_frame();
        }

        let bucket = self.frames.entry(key).or_insert_with(|| FrameBucket {
            packets: BTreeMap::new(),
            has_marker: false,
            last_seq: None,
            first_seq: None,
            first_arrival: Instant::now(),
        });

        let first_seq = match bucket.first_seq {
            Some(s) => s,
            None => seq,
        };
        if bucket.first_seq.is_none() || seq_less_than(seq, first_seq) {
            bucket.first_seq = Some(seq);
        }

        if bucket.packets.len() >= self.max_packets_per_frame {
            self.frames.remove(&key);
            return;
        }

        bucket.packets.insert(seq, pkt.clone());

        if pkt.header.marker {
            bucket.has_marker = true;
            bucket.last_seq = Some(seq);
        }

        if !self.ordered_timestamps.contains(&key) {
            self.ordered_timestamps.push_back(key);
        }
    }

    pub fn get_frame_ready(&mut self) -> Option<(u32, Vec<u8>, bool)> {
        let mut candidates = Vec::new();
        let mut rejected_keys = Vec::new();

        for (key, bucket) in self.frames.iter() {
            let (ssrc, timestamp) = *key;

            if !bucket.has_marker {
                continue;
            }

            if let (Some(first), Some(last)) = (bucket.first_seq, bucket.last_seq) {
                // FIX SRTP: no permitir volver atrás
                if let Some(prev_end) = self.last_emitted_end_seq.get(&ssrc) {
                    if !seq_less_than(*prev_end, first) {
                        rejected_keys.push(*key);
                        continue;
                    }
                }

                let expected_packets = seq_span(first, last) as usize;

                let is_complete = bucket.packets.len() == expected_packets;
                let timed_out = bucket.first_arrival.elapsed() > self.timeout;

                if !is_complete && !timed_out {
                    continue;
                }

                if !has_continuous_sequence(bucket) && !timed_out {
                    continue;
                }

                if let Some(first_pkt) = bucket.packets.get(&first) {
                    if is_valid_vp8_start(&first_pkt.payload) {
                        candidates.push((ssrc, timestamp));
                    } else {
                        rejected_keys.push(*key);
                    }
                }
            }
        }

        for key in rejected_keys {
            self.frames.remove(&key);
            self.ordered_timestamps.retain(|k| k != &key);
        }

        if candidates.is_empty() {
            return None;
        }

        candidates.sort_by_key(|(_, ts)| *ts);
        let (ssrc, timestamp) = candidates[0];
        let key = (ssrc, timestamp);

        let bucket = self.frames.remove(&key)?;
        self.ordered_timestamps.retain(|k| k != &key);

        let start_seq = bucket.first_seq?;
        let end_seq = bucket.last_seq?;

        let discontinuity = match self.last_emitted_end_seq.get(&ssrc) {
            Some(prev) => seq_distance(*prev, start_seq) != 1,
            None => true,
        };

        self.last_emitted_end_seq.insert(ssrc, end_seq);
        self.last_emitted_ts.insert(ssrc, timestamp);
        *self.frames_emitted.entry(ssrc).or_insert(0) += 1;

        let frame = assemble_frame(ssrc, bucket).1;
        Some((ssrc, frame, discontinuity))
    }

    fn cleanup_oldest_frame(&mut self) {
        if let Some(key) = self.ordered_timestamps.pop_front() {
            self.frames.remove(&key);
        }
    }

    pub fn cleanup_old_frames(&mut self) {
        let now = Instant::now();
        let max_age = self.timeout;

        let mut to_remove = Vec::new();
        for (key, bucket) in self.frames.iter() {
            if now.duration_since(bucket.first_arrival) > max_age {
                to_remove.push(*key);
            }
        }

        for key in to_remove {
            self.frames.remove(&key);
            self.ordered_timestamps.retain(|k| k != &key);
        }
    }

    pub fn flush_ssrc(&mut self, ssrc: u32) {
        self.frames.retain(|(s, _), _| *s != ssrc);
        self.ordered_timestamps.retain(|(s, _)| *s != ssrc);
        self.last_emitted_ts.remove(&ssrc);
        self.frames_emitted.remove(&ssrc);
        self.last_emitted_end_seq.remove(&ssrc);
    }

    pub fn reset(&mut self) {
        self.frames.clear();
        self.ordered_timestamps.clear();
        self.last_emitted_ts.clear();
        self.frames_emitted.clear();
        self.next_expected_seq.clear();
        self.last_emitted_end_seq.clear();
    }
}

#[derive(Debug)]
pub struct JitterBufferStats {
    pub total_frames: usize,
    pub complete_frames: usize,
    pub total_packets: usize,
}

fn assemble_frame(ssrc: u32, bucket: FrameBucket) -> (u32, Vec<u8>) {
    let mut data = Vec::new();
    for (_seq, pkt) in bucket.packets.iter() {
        data.extend_from_slice(&pkt.payload);
    }
    (ssrc, data)
}
