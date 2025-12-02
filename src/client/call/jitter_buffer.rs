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

fn seq_greater_than(a: u16, b: u16) -> bool {
    !seq_less_than(a, b) && a != b
}

fn seq_distance(from: u16, to: u16) -> u16 {
    to.wrapping_sub(from)
}

pub struct FrameBucket {
    packets: BTreeMap<u16, RtpPacket>,
    has_marker: bool,
    last_seq: Option<u16>,
    first_seq: Option<u16>,
    first_arrival: Instant,
}

pub struct JitterBuffer {
    // Estructura de frames por (ssrc, timestamp)
    frames: HashMap<(u32, u32), FrameBucket>,
    
    // Configuración de timeouts y tolerancias
    timeout: Duration,
    max_packet_loss_percent: f32,
    
    // Tracking de orden y estado
    ordered_timestamps: VecDeque<(u32, u32)>,
    last_emitted_ts: HashMap<u32, u32>,
    frames_emitted: HashMap<u32, u32>,
    next_expected_seq: HashMap<u32, u16>, // Por SSRC
    
    // Modo estricto para inicio
    strict_mode: bool,
    
    // Límites de seguridad
    max_frames_in_buffer: usize,
    max_packets_per_frame: usize,
}

impl JitterBuffer {
    pub fn new(timeout_ms: u64) -> Self {
        Self {
            frames: HashMap::new(),
            timeout: Duration::from_millis(timeout_ms),
            max_packet_loss_percent: 15.0,
            ordered_timestamps: VecDeque::new(),
            last_emitted_ts: HashMap::new(),
            frames_emitted: HashMap::new(),
            next_expected_seq: HashMap::new(),
            strict_mode: true,
            max_frames_in_buffer: 10, // Máximo 10 frames en buffer
            max_packets_per_frame: 600, // Límite por frame (protección)
        }
    }

    pub fn insert(&mut self, ssrc: u32, pkt: RtpPacket) {
        let ts = pkt.header.timestamp;
        let seq = pkt.header.sequence_number;
        let key = (ssrc, ts);

        // PROTECCIÓN: Si hay demasiados frames en buffer, limpiar los más antiguos
        if self.frames.len() >= self.max_frames_in_buffer {
            self.cleanup_oldest_frame();
        }

        // Tracking de secuencia esperada
        self.next_expected_seq.entry(ssrc).or_insert(seq);

        // Detectar saltos grandes de secuencia (posible reset)
        if let Some(expected_seq) = self.next_expected_seq.get(&ssrc) {
            // Si el paquete actual es mucho mayor que el esperado, o mucho menor (wrap-around)
            if seq_greater_than(seq, *expected_seq) && seq_distance(*expected_seq, seq) > 1000 {
                // Salto muy grande - probablemente reinicio de stream
                eprintln!("[JITTER] Reset detectado para SSRC {}: seq {} -> {}", 
                    ssrc, expected_seq, seq);
                self.flush_ssrc(ssrc);
                self.next_expected_seq.insert(ssrc, seq.wrapping_sub(1)); // Establecer el esperado justo antes del actual
            }
        }

        // Crear o actualizar el bucket
        let is_new = !self.frames.contains_key(&key);
        
        let bucket = self.frames.entry(key).or_insert_with(|| {
            FrameBucket {
                packets: BTreeMap::new(),
                has_marker: false,
                last_seq: None,
                first_seq: None,
                first_arrival: Instant::now(),
            }
        });

        // PROTECCIÓN: Limitar paquetes por frame
        if bucket.packets.len() >= self.max_packets_per_frame {
            eprintln!("[JITTER] Frame ts={} tiene demasiados paquetes ({}), descartando frame", 
                ts, bucket.packets.len());
            self.frames.remove(&key);
            self.ordered_timestamps.retain(|k| k != &key);
            return;
        }

        // Actualizar first_seq si es el primer paquete
        if bucket.first_seq.is_none() {
            bucket.first_seq = Some(seq);
        } else if let Some(first) = bucket.first_seq {
            if seq_less_than(seq, first) {
                bucket.first_seq = Some(seq);
            }
        }

        bucket.packets.insert(seq, pkt.clone());

        if pkt.header.marker {
            bucket.has_marker = true;
            bucket.last_seq = Some(seq);
            
            // Actualizar secuencia esperada al siguiente después del marker
            self.next_expected_seq.insert(ssrc, seq.wrapping_add(1)); // Actualizar solo si es un paquete con marker
        }

        // Mantener registro de orden de llegada
        if is_new {
            self.ordered_timestamps.push_back(key);
        }
    }

    pub fn get_frame_ready(&mut self) -> Option<(u32, Vec<u8>)> {
        let now = Instant::now();

        // Buscar frames que están listos
        let mut candidates = Vec::new();

        for (key, bucket) in self.frames.iter() {
            let (ssrc, timestamp) = *key;
            let age = now.duration_since(bucket.first_arrival);

            // Determinar si estamos en modo estricto para este SSRC
            let emitted_frames_count = self.frames_emitted.get(&ssrc).copied().unwrap_or(0);
            let in_strict_mode = emitted_frames_count < 5; // Primeros 5 frames en modo estricto

            let is_ready = if bucket.has_marker && bucket.first_seq.is_some() && bucket.last_seq.is_some() { // Si tiene marker, es un frame completo
                let first_seq = bucket.first_seq.unwrap();
                let last_seq = bucket.last_seq.unwrap();
                let expected = seq_span(first_seq, last_seq);
                let received = bucket.packets.len() as u32;
                
                // Validación básica: asegurar que no hay un error de cálculo
                if expected > 1000 {
                    // Algo está mal, probablemente wrap-around incorrecto
                    eprintln!("[JITTER] Frame ts={} tiene expected={} (sospechoso), descartando", 
                        timestamp, expected);
                    false
                } else {
                    let loss_percent = if expected > 0 {
                        ((expected - received) as f32 / expected as f32) * 100.0
                    } else {
                        0.0
                    };

                    if in_strict_mode {
                        // MODO ESTRICTO: Solo frames casi perfectos y con espera mínima (para evitar artifacts al inicio)
                        loss_percent <= 5.0 && age >= Duration::from_millis(50)
                    } else {
                        // MODO NORMAL: Tolerante a pérdida o timeout
                        loss_percent <= self.max_packet_loss_percent || age > self.timeout
                    }
                }
            } else { // Frame sin marker bit (incompleto)
                // Frame sin marker bit: solo si expiró (y no en modo estricto)
                !in_strict_mode && age > self.timeout && !bucket.packets.is_empty()
            };

            if is_ready {
                candidates.push((ssrc, timestamp, age, in_strict_mode));
            }
        }

        if candidates.is_empty() {
            return None;
        }

        // Elegir el frame más antiguo que esté listo (mantiene orden temporal)
        candidates.sort_by_key(|(ssrc_candidate, ts_candidate, _age, _strict)| {
            // Priorizar frames con timestamp más bajo (más antiguos)
            // Y luego por SSRC para una ordenación consistente
            (*ts_candidate, *ssrc_candidate)
        });

        let (ssrc, timestamp, _, in_strict_mode) = candidates[0];
        let key = (ssrc, timestamp);

        if let Some(bucket) = self.frames.remove(&key) {
            // Actualizar contador de frames emitidos
            let count = self.frames_emitted.entry(ssrc).or_insert(0);
            *count += 1;

            // Actualizar último timestamp emitido
            self.last_emitted_ts.insert(ssrc, timestamp);
            
            // Remover de la cola ordenada
            self.ordered_timestamps.retain(|k| k != &key);

            // Log de diagnóstico para frames con pérdida o cuando se emiten muchos frames
            if let (Some(first), Some(last)) = (bucket.first_seq, bucket.last_seq) {
                let expected = seq_span(first, last);
                let received = bucket.packets.len() as u32;
                let lost = expected - received;
                
                if lost > 0 {
                    let mode_str = if in_strict_mode { "STRICT" } else { "NORMAL" };
                    eprintln!("[JITTER][{}] Frame ts={} perdió {} de {} paquetes ({:.1}%)", 
                        mode_str, timestamp, lost, expected, (lost as f32 / expected as f32) * 100.0);
                } else if (*count).is_multiple_of(30) {
                    // Log cada 30 frames cuando todo está perfecto (para no saturar)
                    // eprintln!("[JITTER] SSRC {}: {} frames completos emitidos", ssrc, count);
                }
            }

            return Some(assemble_frame(ssrc, bucket));
        }

        None
    }

    /// Limpia el frame más antiguo del buffer
    fn cleanup_oldest_frame(&mut self) {
        if let Some(key) = self.ordered_timestamps.pop_front() {
            eprintln!("[JITTER] Buffer lleno, eliminando frame antiguo: ssrc={}, ts={}", 
                key.0, key.1);
            self.frames.remove(&key);
        }
    }

    /// Limpia frames muy antiguos que nunca se completarán
    pub fn cleanup_old_frames(&mut self) {
        let now = Instant::now();
        let max_age = self.timeout * 3;

        let mut to_remove = Vec::new();
        for (key, bucket) in self.frames.iter() {
            if now.duration_since(bucket.first_arrival) > max_age {
                to_remove.push(*key);
            }
        }

        for key in to_remove {
            eprintln!("[JITTER] Descartando frame antiguo: ssrc={}, ts={}", key.0, key.1);
            self.frames.remove(&key);
            self.ordered_timestamps.retain(|k| k != &key);
        }
    }

    /// Estadísticas del buffer
    pub fn stats(&self) -> JitterBufferStats {
        let total_frames = self.frames.len();
        let mut total_packets = 0;
        let mut complete_frames = 0;

        for bucket in self.frames.values() {
            total_packets += bucket.packets.len();
            if bucket.has_marker {
                if let (Some(first), Some(last)) = (bucket.first_seq, bucket.last_seq) {
                    let expected = seq_span(first, last);
                    let received = bucket.packets.len() as u32;
                    if expected == received && expected < 1000 {
                        complete_frames += 1;
                    }
                }
            }
        }

        JitterBufferStats {
            total_frames,
            complete_frames,
            total_packets,
        }
    }

    /// Verifica si hay frames problemáticos
    pub fn needs_keyframe(&self, ssrc: u32) -> bool {
        let incomplete = self.frames
            .iter()
            .filter(|((s, _), bucket)| {
                *s == ssrc && bucket.has_marker && {
                    if let (Some(first), Some(last)) = (bucket.first_seq, bucket.last_seq) {
                        let expected = seq_span(first, last);
                        let received = bucket.packets.len() as u32;
                        expected != received && expected < 1000 // Validar expected
                    } else {
                        true
                    }
                }
            })
            .count();
        
        incomplete >= 3
    }

    /// Descarta todos los frames de un SSRC
    pub fn flush_ssrc(&mut self, ssrc: u32) {
        let removed_count = self.frames.iter().filter(|((s, _), _)| *s == ssrc).count();
        
        self.frames.retain(|(s, _), _| *s != ssrc);
        self.ordered_timestamps.retain(|(s, _)| *s != ssrc);
        self.last_emitted_ts.remove(&ssrc);
        self.frames_emitted.remove(&ssrc);
        
        if removed_count > 0 {
            eprintln!("[JITTER] Flushed {} frames para SSRC {}", removed_count, ssrc);
        }
    }

    /// Resetea completamente el buffer (útil para cambios de resolución)
    pub fn reset(&mut self) {
        self.frames.clear();
        self.ordered_timestamps.clear();
        self.last_emitted_ts.clear();
        self.frames_emitted.clear();
        self.next_expected_seq.clear();
        self.strict_mode = true;
        eprintln!("[JITTER] Buffer completamente reseteado");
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
    
    // Ensamblar en orden de secuencia
    for (_seq, pkt) in bucket.packets.iter() {
        data.extend_from_slice(&pkt.payload);
    }

    (ssrc, data)
}