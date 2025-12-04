use std::collections::{BTreeMap, HashMap, VecDeque};
use std::time::{Duration, Instant};

use crate::client::packets::rtp::RtpPacket;

const MAX_SEQ: u16 = u16::MAX;

/// Calcula la distancia entre dos números de secuencia considerando el wrap-around
fn seq_span(first: u16, last: u16) -> u32 {
    if last >= first {
        (last - first + 1) as u32
    } else {
        (MAX_SEQ - first + 1) as u32 + (last as u32) + 1
    }
}

/// Retorna true si a < b considerando wrap-around
fn seq_less_than(a: u16, b: u16) -> bool {
    let diff = b.wrapping_sub(a);
    diff < 32768
}

/// Retorna true si a > b considerando wrap-around
fn seq_greater_than(a: u16, b: u16) -> bool {
    !seq_less_than(a, b) && a != b
}

/// Distancia absoluta entre secuencias
fn seq_distance(from: u16, to: u16) -> u16 {
    to.wrapping_sub(from)
}

/// Verifica si el bucket tiene una secuencia continua de paquetes
/// Esto es CRÍTICO para VP8 raw: si falta un paquete en el medio, el offset de los siguientes
/// será incorrecto y el decoder fallará o mostrará basura.
fn has_continuous_sequence(bucket: &FrameBucket) -> bool {
    if bucket.packets.is_empty() {
        return false;
    }

    let seqs: Vec<u16> = bucket.packets.keys().copied().collect();

    // Verificar que cada paquete es consecutivo al anterior
    for i in 1..seqs.len() {
        if seqs[i] != seqs[i - 1].wrapping_add(1) {
            return false; // Hay un hueco en la secuencia
        }
    }

    true
}

/// Verifica si el bucket tiene suficientes paquetes para intentar decodificar
/// Verifica si el payload parece comenzar con un header VP8 válido
/// RFC 6386 Section 9.1
fn is_valid_vp8_start(payload: &[u8]) -> bool {
    if payload.len() < 3 {
        return false;
    }

    let tag = payload[0];
    let key_frame = (tag & 1) == 0;
    let version = (tag >> 1) & 7;
    let show_frame = (tag >> 4) & 1;

    // Versión debe ser 0-3 (usualmente 0)
    if version > 3 {
        return false;
    }

    if key_frame {
        // Keyframe: Bytes 3, 4, 5 deben ser Start Code 0x9d 0x01 0x2a
        if payload.len() < 10 {
            return false;
        }
        // Check Sync Code
        if payload[3] != 0x9d || payload[4] != 0x01 || payload[5] != 0x2a {
            return false; // No es un keyframe válido (probablemente paquete intermedio)
        }
    }

    true
}

/// Agrupa los paquetes de un mismo frame (mismo timestamp)
pub struct FrameBucket {
    packets: BTreeMap<u16, RtpPacket>, // Ordenados por número de secuencia
    has_marker: bool,                  // Si se recibió el paquete con bit marker
    last_seq: Option<u16>,             // Secuencia del paquete con marker
    first_seq: Option<u16>,            // Secuencia más baja recibida para este frame
    first_arrival: Instant,            // Cuándo llegó el primer paquete de este frame
}

pub struct JitterBuffer {
    // Almacenamiento: (SSRC, Timestamp) -> Bucket de paquetes
    frames: HashMap<(u32, u32), FrameBucket>,

    // Configuración
    timeout: Duration,            // Tiempo máximo de espera (buffer depth)
    max_packet_loss_percent: f32, // Tolerancia a pérdida para emitir frames incompletos

    // Estado y ordenamiento
    ordered_timestamps: VecDeque<(u32, u32)>, // Para mantener orden de llegada global
    last_emitted_ts: HashMap<u32, u32>,       // Último timestamp emitido por SSRC
    frames_emitted: HashMap<u32, u32>,        // Contador de frames emitidos por SSRC
    next_expected_seq: HashMap<u32, u16>,     // Siguiente secuencia esperada por SSRC

    // Flags de control
    strict_mode: bool, // Modo estricto al inicio para evitar artifacts

    // Límites de seguridad (Hard limits)
    max_frames_in_buffer: usize,
    max_packets_per_frame: usize,
}

impl JitterBuffer {
    /// Crea un nuevo Jitter Buffer con el timeout especificado (jitter_buffer_ms)
    pub fn new(timeout_ms: u64) -> Self {
        Self {
            frames: HashMap::new(),
            timeout: Duration::from_millis(timeout_ms),
            max_packet_loss_percent: 30.0, // Permitir hasta 30% de pérdida para redes 4G
            ordered_timestamps: VecDeque::new(),
            last_emitted_ts: HashMap::new(),
            frames_emitted: HashMap::new(),
            next_expected_seq: HashMap::new(),
            strict_mode: true,
            max_frames_in_buffer: 10, // Evitar acumulación infinita si el decoder se traba
            max_packets_per_frame: 600, // Protección contra ataques de memoria
        }
    }

    /// Inserta un paquete RTP en el buffer
    pub fn insert(&mut self, ssrc: u32, pkt: RtpPacket) {
        let ts = pkt.header.timestamp;
        let seq = pkt.header.sequence_number;
        let key = (ssrc, ts);

        // 1. Limpieza preventiva si el buffer está lleno
        if self.frames.len() >= self.max_frames_in_buffer {
            self.cleanup_oldest_frame();
        }

        // 2. Lógica de reset por salto de secuencia
        self.next_expected_seq.entry(ssrc).or_insert(seq);

        if let Some(expected_seq) = self.next_expected_seq.get(&ssrc) {
            // Si hay un salto enorme (ej: > 1000 paquetes), asumimos reinicio del stream
            if seq_greater_than(seq, *expected_seq) && seq_distance(*expected_seq, seq) > 1000 {
                self.flush_ssrc(ssrc);
                self.next_expected_seq.insert(ssrc, seq.wrapping_sub(1));
            }
        }

        // 3. Crear o recuperar el bucket para este frame
        let is_new = !self.frames.contains_key(&key);

        let bucket = self.frames.entry(key).or_insert_with(|| FrameBucket {
            packets: BTreeMap::new(),
            has_marker: false,
            last_seq: None,
            first_seq: None,
            first_arrival: Instant::now(),
        });

        // 4. Actualizar first_seq
        if bucket.first_seq.is_none() || seq_less_than(seq, bucket.first_seq.unwrap()) {
            bucket.first_seq = Some(seq);
        }

        // 5. Protección contra paquetes duplicados o fuera de orden masivo
        if bucket.packets.len() >= self.max_packets_per_frame {
            eprintln!(
                "[JITTER] ERROR: Frame con demasiados paquetes (>{}) para SSRC {} TS {}",
                self.max_packets_per_frame, ssrc, ts
            );
            self.frames.remove(&key);
            return;
        }

        // 6. Insertar paquete
        bucket.packets.insert(seq, pkt.clone());

        // Si tiene el bit marker, es el último paquete del frame
        if pkt.header.marker {
            bucket.has_marker = true;
            bucket.last_seq = Some(seq);
            // Esperamos que el siguiente paquete sea seq + 1
            self.next_expected_seq.insert(ssrc, seq.wrapping_add(1));
        }

        // Registrar orden de llegada para limpieza FIFO
        if is_new {
            self.ordered_timestamps.push_back(key);
        }
    }

    /// Intenta obtener un frame completo y listo para decodificar
    pub fn get_frame_ready(&mut self) -> Option<(u32, Vec<u8>)> {
        let now = Instant::now();
        let mut candidates = Vec::new();

        // Buscar candidatos listos en todos los buckets
        for (key, bucket) in self.frames.iter() {
            let (ssrc, timestamp) = *key;
            let age = now.duration_since(bucket.first_arrival);

            // Determinar si estamos en "Arranque en frío" (Modo estricto)
            let emitted_frames_count = self.frames_emitted.get(&ssrc).copied().unwrap_or(0);
            let in_strict_mode = emitted_frames_count < 2; // Solo primeros 2 frames en modo estricto

            let is_ready = if bucket.has_marker {
                // Frame con marker bit = sabemos dónde termina
                // Calculamos la pérdida de paquetes
                if let (Some(first), Some(last)) = (bucket.first_seq, bucket.last_seq) {
                    let expected_packets = seq_distance(first, last).wrapping_add(1) as usize;
                    let received_packets = bucket.packets.len();

                    // 1. Verificar continuidad de secuencia (huecos internos)
                    let is_continuous = has_continuous_sequence(bucket);

                    // 2. Verificar que el primer paquete parece un inicio de frame VP8 válido
                    // Si perdimos el paquete #1 pero tenemos 2,3,4, is_continuous da true,
                    // pero el frame está "decapitado".
                    let has_valid_header = if let Some(first_pkt) = bucket.packets.get(&first) {
                        is_valid_vp8_start(&first_pkt.payload)
                    } else {
                        false
                    };

                    if !has_valid_header {
                        eprintln!("[JITTER] Dropping frame SSRC {} TS {}: Invalid VP8 Header (Missing start?)", 
                            ssrc, timestamp);
                    }

                    if in_strict_mode {
                        received_packets == expected_packets && is_continuous && has_valid_header
                    } else {
                        // Modo normal:
                        // - Continuidad interna requerida
                        // - Header válido requerido (CRÍTICO)
                        // - Tolerancia a pérdida de paquetes finales (si timeout)
                        if !is_continuous && age > self.timeout {
                            eprintln!("[JITTER] Dropping frame SSRC {} TS {}: Discontinuous (Recv {}/Exp {})", 
                                ssrc, timestamp, received_packets, expected_packets);
                        }
                        is_continuous
                            && has_valid_header
                            && (received_packets == expected_packets || age > self.timeout)
                    }
                } else {
                    false
                }
            } else {
                // Frame incompleto (sin marker bit)
                // Nunca emitir si no sabemos si terminó, a menos que sea un timeout extremo
                // y tengamos continuidad (aunque es arriesgado)
                !in_strict_mode && age > self.timeout && bucket.packets.len() >= 3
            };

            if is_ready {
                candidates.push((ssrc, timestamp, in_strict_mode));
            }
        }

        if candidates.is_empty() {
            return None;
        }

        // Ordenar candidatos: Primero los timestamps más antiguos
        candidates.sort_by_key(|(ssrc_c, ts_c, _)| (*ts_c, *ssrc_c));

        // Extraer el mejor candidato
        let (ssrc, timestamp, _) = candidates[0];
        let key = (ssrc, timestamp);

        if let Some(bucket) = self.frames.remove(&key) {
            // Actualizar contadores
            let count = self.frames_emitted.entry(ssrc).or_insert(0);
            *count += 1;

            self.last_emitted_ts.insert(ssrc, timestamp);

            // Limpiar referencia de orden
            self.ordered_timestamps.retain(|k| k != &key);

            return Some(assemble_frame(ssrc, bucket));
        }

        None
    }

    /// Elimina el frame más antiguo si nos quedamos sin memoria/espacio
    fn cleanup_oldest_frame(&mut self) {
        if let Some(key) = self.ordered_timestamps.pop_front() {
            // Log opcional para debugging
            // eprintln!("[JITTER] Buffer lleno, eliminando frame antiguo: ssrc={}, ts={}", key.0, key.1);
            self.frames.remove(&key);
        }
    }

    /// Limpieza periódica de frames zombies (muy antiguos que nunca se completaron)
    pub fn cleanup_old_frames(&mut self) {
        let now = Instant::now();
        let max_age = self.timeout * 3; // 3 veces el timeout es basura segura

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

    /// Retorna estadísticas para el logger
    pub fn stats(&self) -> JitterBufferStats {
        let total_frames = self.frames.len();
        let mut total_packets = 0;
        let mut complete_frames = 0;

        for bucket in self.frames.values() {
            total_packets += bucket.packets.len();
            if bucket.has_marker {
                // Estimación rápida de completitud
                if let (Some(first), Some(last)) = (bucket.first_seq, bucket.last_seq) {
                    let expected = seq_span(first, last);
                    let received = bucket.packets.len() as u32;
                    if expected == received {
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

    /// Limpia todo el estado asociado a un SSRC (usuario desconectado o reinicio)
    pub fn flush_ssrc(&mut self, ssrc: u32) {
        self.frames.retain(|(s, _), _| *s != ssrc);
        self.ordered_timestamps.retain(|(s, _)| *s != ssrc);
        self.last_emitted_ts.remove(&ssrc);
        self.frames_emitted.remove(&ssrc);
    }

    /// Reseteo total
    pub fn reset(&mut self) {
        self.frames.clear();
        self.ordered_timestamps.clear();
        self.last_emitted_ts.clear();
        self.frames_emitted.clear();
        self.next_expected_seq.clear();
        self.strict_mode = true;
    }
}

#[derive(Debug)]
pub struct JitterBufferStats {
    pub total_frames: usize,
    pub complete_frames: usize,
    pub total_packets: usize,
}

/// Helper para ensamblar los payloads de RTP en un solo buffer VP8
fn assemble_frame(ssrc: u32, bucket: FrameBucket) -> (u32, Vec<u8>) {
    let mut data = Vec::new();

    // Iteramos el BTreeMap, que ya nos garantiza orden por Sequence Number
    for (_seq, pkt) in bucket.packets.iter() {
        data.extend_from_slice(&pkt.payload);
    }

    (ssrc, data)
}
