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
    timeout: Duration,             // Tiempo máximo de espera (buffer depth)
    max_packet_loss_percent: f32,  // Tolerancia a pérdida para emitir frames incompletos
    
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
            max_packet_loss_percent: 15.0, // Permitir hasta 15% de pérdida en modo normal
            ordered_timestamps: VecDeque::new(),
            last_emitted_ts: HashMap::new(),
            frames_emitted: HashMap::new(),
            next_expected_seq: HashMap::new(),
            strict_mode: true,
            max_frames_in_buffer: 10,   // Evitar acumulación infinita si el decoder se traba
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
                eprintln!("[JITTER] Reset detectado para SSRC {}: seq {} -> {}", 
                    ssrc, expected_seq, seq);
                self.flush_ssrc(ssrc);
                self.next_expected_seq.insert(ssrc, seq.wrapping_sub(1)); 
            }
        }

        // 3. Crear o recuperar el bucket para este frame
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

        // Protección contra frames gigantes
        if bucket.packets.len() >= self.max_packets_per_frame {
            // Si un frame tiene demasiados paquetes, probablemente sea basura o ataque
            self.frames.remove(&key);
            self.ordered_timestamps.retain(|k| k != &key);
            return;
        }

        // Actualizar el rango de secuencias del frame
        if bucket.first_seq.is_none() {
            bucket.first_seq = Some(seq);
        } else if let Some(first) = bucket.first_seq {
            if seq_less_than(seq, first) {
                bucket.first_seq = Some(seq);
            }
        }

        // Insertar paquete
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
            let in_strict_mode = emitted_frames_count < 5; // Primeros 5 frames requieren perfección

            let is_ready = if bucket.has_marker && bucket.first_seq.is_some() && bucket.last_seq.is_some() { 
                // CASO 1: Frame potencialmente completo (tiene inicio y fin conocidos)
                let first_seq = bucket.first_seq.unwrap();
                let last_seq = bucket.last_seq.unwrap();
                let expected = seq_span(first_seq, last_seq);
                let received = bucket.packets.len() as u32;
                
                if expected > 1000 {
                    // Cálculo absurdo, descartar
                    false
                } else {
                    let loss_percent = if expected > 0 {
                        ((expected - received) as f32 / expected as f32) * 100.0
                    } else {
                        0.0
                    };

                    if in_strict_mode {
                        // Al inicio: Solo frames casi perfectos y con un mínimo de buffer
                        loss_percent <= 5.0 && age >= Duration::from_millis(50)
                    } else {
                        // Funcionamiento normal: Tolerancia configurada O timeout expirado
                        loss_percent <= self.max_packet_loss_percent || age > self.timeout
                    }
                }
            } else { 
                // CASO 2: Frame incompleto (sin marker bit aún)
                // Solo emitir si ya expiró el timeout y NO estamos en modo estricto
                !in_strict_mode && age > self.timeout && !bucket.packets.is_empty()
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