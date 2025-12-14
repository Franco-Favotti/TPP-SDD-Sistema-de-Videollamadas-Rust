use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// Jitter buffer especializado para audio RTP (Opus).
///
/// - Opera a nivel de paquetes individuales (no frames).
/// - Prioriza continuidad temporal y baja latencia.
/// - Tolera pérdida de paquetes sin bloquear la reproducción.
/// - No depende de marker bits ni validaciones de códec.
pub struct AudioJitterBuffer {
    buffer: BTreeMap<u16, AudioPacket>,
    expected_seq: u16,
    max_delay: Duration,
    max_buffer_size: usize,
    initialized: bool,
}

struct AudioPacket {
    arrival: Instant,
    payload: Vec<u8>,
}

impl AudioJitterBuffer {
    /// Crea un nuevo AudioJitterBuffer.
    ///
    /// `max_delay_ms` indica cuánto tiempo se espera un paquete faltante
    /// antes de descartarlo y avanzar la secuencia.
    pub fn new(max_delay_ms: u64) -> Self {
        Self {
            buffer: BTreeMap::new(),
            expected_seq: 0,
            max_delay: Duration::from_millis(max_delay_ms),
            max_buffer_size: 200, // ~4s a 20ms por paquete
            initialized: false,
        }
    }

    /// Inserta un paquete RTP de audio en el buffer.
    pub fn insert(&mut self, seq: u16, payload: Vec<u8>) {
        if self.buffer.len() >= self.max_buffer_size {
            // Evitar crecimiento infinito
            self.drop_oldest();
        }

        if !self.initialized {
            self.expected_seq = seq;
            self.initialized = true;
        }

        self.buffer.insert(
            seq,
            AudioPacket {
                arrival: Instant::now(),
                payload,
            },
        );
    }

    /// Obtiene el próximo paquete de audio listo para reproducir.
    ///
    /// Devuelve `Some(payload)` cuando:
    /// - llega el paquete esperado
    /// - o se excede el tiempo de espera (se considera pérdida)
    ///
    /// Devuelve `None` si aún debe esperar.
    pub fn pop(&mut self) -> Option<Vec<u8>> {
        if !self.initialized {
            return None;
        }

        // Caso ideal: llegó el paquete esperado
        if let Some(pkt) = self.buffer.remove(&self.expected_seq) {
            self.expected_seq = self.expected_seq.wrapping_add(1);
            return Some(pkt.payload);
        }

        // Verificar si se excedió el delay máximo esperando este paquete
        if let Some((_, oldest)) = self.buffer.iter().next() {
            if oldest.arrival.elapsed() > self.max_delay {
                // Se considera pérdida del paquete esperado
                self.expected_seq = self.expected_seq.wrapping_add(1);
                return Some(Vec::new()); // silencio / frame vacío
            }
        }

        None
    }

    /// Limpia paquetes demasiado viejos.
    pub fn cleanup(&mut self) {
        let now = Instant::now();
        let max_delay = self.max_delay;

        self.buffer
            .retain(|_, pkt| now.duration_since(pkt.arrival) <= max_delay);
    }

    /// Reinicia el buffer (por ejemplo, ante cambio de SSRC).
    pub fn reset(&mut self) {
        self.buffer.clear();
        self.initialized = false;
    }

    fn drop_oldest(&mut self) {
        if let Some((&seq, _)) = self.buffer.iter().next() {
            self.buffer.remove(&seq);
        }
    }
}
