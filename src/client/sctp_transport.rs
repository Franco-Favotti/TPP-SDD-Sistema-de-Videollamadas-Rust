use crate::logger::Logger;
use std::sync::{Arc, Mutex};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};

/// Transport layer para SCTP sobre DTLS
#[derive(Debug)]
pub struct SctpTransport {
    logger: Logger,
    outgoing_queue: Arc<Mutex<VecDeque<Vec<u8>>>>,
    is_ready: Arc<Mutex<bool>>,
    has_pending: Arc<AtomicBool>, 
}

impl SctpTransport {
    pub fn new(logger: Logger) -> Self {
        Self {
            logger,
            outgoing_queue: Arc::new(Mutex::new(VecDeque::new())),
            is_ready: Arc::new(Mutex::new(false)),
            has_pending: Arc::new(AtomicBool::new(false)),
        }
    }
    
    /// Marca el canal como listo después del handshake DTLS
    pub fn mark_ready(&self) {
        *self.is_ready.lock().unwrap() = true;
        self.logger.info("[SCTP Transport] Canal listo para transmitir".to_string());
    }
    
    /// Enviar datos SCTP (serán enviados por DTLS)
    pub fn send(&self, data: Vec<u8>) -> Result<(), String> {
        if !*self.is_ready.lock().unwrap() {
            return Err("Canal SCTP no está listo".to_string());
        }
        
        let mut queue = self.outgoing_queue.lock().unwrap();
        
        const MAX_QUEUE_SIZE: usize = 500;
        
        if queue.len() >= MAX_QUEUE_SIZE {
            if queue.len() % 100 == 0 {
                self.logger.info(format!(
                    "[SCTP Transport] Cola en {} elementos (máx: {})",
                    queue.len(),
                    MAX_QUEUE_SIZE
                ));
            }
            return Err("Cola de envío llena".to_string());
        }
        
        queue.push_back(data);
        
        if queue.len() > 100 {
            self.logger.info(format!(
                "[SCTP Transport] Encolando (queue size: {})",
                queue.len()
            ));
        }
        
        self.has_pending.store(true, Ordering::Release);
        Ok(())
    }
    
    /// Obtener datos pendientes para enviar por DTLS
    pub fn poll_outgoing(&self) -> Option<Vec<u8>> {
        let result = self.outgoing_queue.lock().unwrap().pop_front();
        
        if result.is_some() {
            self.logger.info(format!(
                "[SCTP Transport] poll_outgoing devolvió {} bytes (quedan: {})",
                result.as_ref().unwrap().len(),
                self.outgoing_queue.lock().unwrap().len()
            ));
        } else {
            self.has_pending.store(false, Ordering::Release);
        }
        
        result
    }
    
    pub fn has_pending_data(&self) -> bool {
        self.has_pending.load(Ordering::Acquire)
    }
    
    /// Procesar datos SCTP recibidos desde DTLS
    pub fn handle_incoming(&self, data: Vec<u8>) {
        self.logger.info(format!(
            "[SCTP Transport] Recibido {} bytes",
            data.len()
        ));
    }

    pub fn push_front(&self, data: Vec<u8>) {
        let mut queue = self.outgoing_queue.lock().unwrap();
        queue.push_front(data);
        self.has_pending.store(true, Ordering::Release);
        
        self.logger.info(format!(
            "[SCTP Transport] Paquete devuelto a cola (size: {})",
            queue.len()
        ));
    }
}