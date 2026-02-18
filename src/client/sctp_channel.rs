// client/sctp_channel.rs
use crate::logger::Logger;
//use datachannel::{DataChannelInit, RtcDataChannel, DataChannelHandler};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{mpsc::Sender, Arc, Mutex},
    time::Instant,
};
use crate::client::peer::SharedPeerState;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

// ============================================================================
// EVENTOS PÚBLICOS (hacia UI)
// ============================================================================

#[derive(Debug, Clone)]
pub enum SctpEvent {
    ChannelReady,
    FileOfferReceived {
        file_id: String,
        filename: String,
        file_size: u64,
        mime_type: String,
    },
    FileTransferProgress {
        file_id: String,
        bytes_received: u64,
        total_bytes: u64,
    },
    FileTransferComplete {
        file_id: String,
        local_path: String,
    },
    FileTransferFailed {
        file_id: String,
        error: String,
    },
    TextMessageReceived {
        text: String,
    },
}

// ============================================================================
// MENSAJES INTERNOS DEL PROTOCOLO
// ============================================================================

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum SctpMessage {
    FileOffer {
        file_id: String,
        filename: String,
        file_size: u64,
        mime_type: String,
    },
    FileAccept {
        file_id: String,
    },
    FileReject {
        file_id: String,
    },
    FileData {
        file_id: String,
        data: Vec<u8>,
    },
    FileComplete {
        file_id: String,
    },
    TextMessage {
        text: String,
    },
}

// ============================================================================
// HANDLER DEL DATA CHANNEL
// ============================================================================
/* 
pub struct SctpDcHandler {
    pub logger: Logger,
    pub event_tx: Sender<SctpEvent>,
    pub active_receives: Arc<Mutex<HashMap<String, ActiveReceive>>>,
}

impl DataChannelHandler for SctpDcHandler {
    fn on_open(&mut self) {
        self.logger.info("[SCTP] ✓✓✓ Data Channel ABIERTO ✓✓✓".to_string());
        // ✅ Notificar que está listo
        let _ = self.event_tx.send(SctpEvent::ChannelReady);
    }

    fn on_closed(&mut self) {
        self.logger.info("[SCTP] ⚠️ Data Channel cerrado".to_string());
    }

    fn on_error(&mut self, err: &str) {
        self.logger.error(format!("[SCTP] ERROR: {}", err));
    }

    fn on_message(&mut self, msg: &[u8]) {
        self.logger.info(format!(
            "[SCTP] ← Mensaje binario recibido: {} bytes",
            msg.len()
        ));

        match bincode::deserialize::<SctpMessage>(msg) {
            Ok(sctp_msg) => {
                SctpChannelManager::handle_incoming_message(
                    sctp_msg,
                    self.event_tx.clone(),
                    self.logger.clone(),
                    self.active_receives.clone(),
                );
            }
            Err(e) => {
                self.logger.error(format!(
                    "[SCTP] Error deserializando binario: {}",
                    e
                ));
            }
        }
    }

    fn on_buffered_amount_low(&mut self) {
        // Control de flujo: buffer disponible para escritura
    }

    fn on_available(&mut self) {
        self.logger.info("[SCTP] Canal disponible para escritura".to_string());
    }
}
*/
// ============================================================================
// ESTRUCTURAS INTERNAS
// ============================================================================

#[derive(Debug)] 
pub struct PendingSend {
    file_path: PathBuf,
    file_size: u64,
    filename: String,
}

#[derive(Debug)] 
pub struct ActiveReceive {
    filename: String,
    file_size: u64,
    mime_type: String,
    data_received: Vec<u8>,
    started_at: Instant,
}

// ============================================================================
// MANAGER PRINCIPAL
// ============================================================================


pub struct SctpChannelManager {
    pub event_tx: Sender<SctpEvent>,
    pub peer_state: SharedPeerState,
    logger: Logger,
    pub pending_sends: Arc<Mutex<HashMap<String, PendingSend>>>,
    pub active_receives: Arc<Mutex<HashMap<String, ActiveReceive>>>,
    is_ready: Arc<AtomicBool>, // ✅ NUEVO
}

impl std::fmt::Debug for SctpChannelManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SctpChannelManager")
            .field("event_tx", &self.event_tx)
            .field("peer_state", &"<SharedPeerState>")
            .field("logger", &self.logger)
            .field("data_channel", &"<RtcDataChannel>")
            .field("pending_sends", &self.pending_sends)
            .field("active_receives", &self.active_receives)
            .finish()
    }
}

impl SctpChannelManager {
    pub fn new(
        event_tx: Sender<SctpEvent>, 
        peer_state: SharedPeerState,
        logger: Logger
    ) -> Self {
        // ✅ Log ANTES de crear la instancia
        logger.info("[SCTP] Creando nuevo SctpChannelManager...".to_string());
        
        let instance = Self {
            event_tx,
            peer_state,
            logger: logger.clone(),
            pending_sends: Arc::new(Mutex::new(HashMap::new())),
            active_receives: Arc::new(Mutex::new(HashMap::new())),
            is_ready: Arc::new(AtomicBool::new(false)),
        };
        
        // ✅ Log dirección de memoria para debugging
        logger.info(format!(
            "[SCTP] Manager creado en dirección: {:p}",
            &instance as *const _
        ));
        
        instance
    }
    
    // ========================================================================
    // ✅ MÉTODO PRINCIPAL: CONECTAR DATA CHANNEL
    // ========================================================================
    
    /*pub fn attach_data_channel(&self, dc: Box<RtcDataChannel<SctpDcHandler>>) {
        self.logger.info("[SCTP] 🔌 Conectando Data Channel...".to_string());
        
        // ✅ El handler ya maneja on_open(), on_message(), etc.
        // libdatachannel-rs los llama automáticamente
        
        *self.data_channel.lock().unwrap() = Some(dc);
        
        self.logger.info("[SCTP] ✓ Data Channel registrado".to_string());
    }*/
    
    // ========================================================================
    // MANEJO DE MENSAJES ENTRANTES
    // ========================================================================
    
    pub fn handle_incoming_message(
        msg: SctpMessage,
        event_tx: Sender<SctpEvent>,
        logger: Logger,
        active_receives: Arc<Mutex<HashMap<String, ActiveReceive>>>,
        // ✅ NUEVO: Necesitamos pending_sends para manejar FileAccept
        pending_sends: Arc<Mutex<HashMap<String, PendingSend>>>,
        manager: Arc<SctpChannelManager>,  // ✅ NUEVO: Para spawnar thread
    ) {
        match msg {
            SctpMessage::FileOffer {
                file_id,
                filename,
                file_size,
                mime_type,
            } => {
                logger.info(format!(
                    "[SCTP] 📥 Oferta: {} ({:.2} MB, {})",
                    filename,
                    file_size as f64 / 1_048_576.0,
                    mime_type
                ));
                
                active_receives.lock().unwrap().insert(
                    file_id.clone(),
                    ActiveReceive {
                        filename: filename.clone(),
                        file_size,
                        mime_type: mime_type.clone(),
                        data_received: Vec::with_capacity(file_size as usize),
                        started_at: Instant::now(),
                    },
                );
                
                let _ = event_tx.send(SctpEvent::FileOfferReceived {
                    file_id,
                    filename,
                    file_size,
                    mime_type,
                });
            }
            
            // ✅ NUEVO: Manejar FileAccept correctamente
            SctpMessage::FileAccept { file_id } => {
                logger.info(format!("[SCTP] ✓ FileAccept recibido: {}", file_id));
                
                // Verificar si somos el emisor
                let pending = {
                    let mut sends = pending_sends.lock().unwrap();
                    sends.remove(&file_id)
                };
                
                if let Some(pending) = pending {
                    logger.info(format!(
                        "[SCTP] 📤 Iniciando envío de {} ({:.2} MB)",
                        pending.filename,
                        pending.file_size as f64 / 1_048_576.0
                    ));
                    
                    // ✅ Spawnar thread de envío
                    let manager_clone = manager.clone();
                    let logger_clone = logger.clone();
                    
                    std::thread::spawn(move || {
                        if let Err(e) = SctpChannelManager::send_file_data_thread(
                            file_id.clone(),
                            pending,
                            manager_clone,
                            logger_clone.clone(),
                        ) {
                            logger_clone.error(format!(
                                "[SCTP Thread] ❌ Error enviando archivo: {}",
                                e
                            ));
                        }
                    });
                } else {
                    logger.error(format!(
                        "[SCTP] ⚠️ FileAccept para ID desconocido: {}",
                        file_id
                    ));
                }
            }
            
            SctpMessage::FileData { file_id, data } => {
                let mut receives = active_receives.lock().unwrap();
                
                if let Some(transfer) = receives.get_mut(&file_id) {
                    transfer.data_received.extend_from_slice(&data);
                    
                    let progress = transfer.data_received.len() as u64;
                    let total = transfer.file_size;
                    
                    logger.info(format!(
                        "[SCTP] 📊 {}: {:.1}% ({} / {} bytes)",
                        file_id,
                        (progress as f64 / total as f64) * 100.0,
                        progress,
                        total
                    ));
                    
                    let _ = event_tx.send(SctpEvent::FileTransferProgress {
                        file_id: file_id.clone(),
                        bytes_received: progress,
                        total_bytes: total,
                    });
                } else {
                    logger.error(format!(
                        "[SCTP] ⚠️ FileData para transferencia desconocida: {}",
                        file_id
                    ));
                }
            }
            
            SctpMessage::FileComplete { file_id } => {
                logger.info(format!("[SCTP] 🏁 Completo: {}", file_id));
                
                let mut receives = active_receives.lock().unwrap();
                
                if let Some(transfer) = receives.remove(&file_id) {
                    if transfer.data_received.len() as u64 != transfer.file_size {
                        logger.error(format!(
                            "[SCTP] ❌ Tamaño incorrecto: {} bytes (esperado: {})",
                            transfer.data_received.len(),
                            transfer.file_size
                        ));
                        
                        let _ = event_tx.send(SctpEvent::FileTransferFailed {
                            file_id,
                            error: "Tamaño de archivo incorrecto".to_string(),
                        });
                        return;
                    }
                    
                    match SctpChannelManager::save_file(
                        &transfer.filename, 
                        &transfer.data_received, 
                        &logger
                    ) {
                        Ok(path) => {
                            logger.info(format!("[SCTP] ✓ Guardado: {:?}", path));
                            
                            let _ = event_tx.send(SctpEvent::FileTransferComplete {
                                file_id,
                                local_path: path.to_string_lossy().to_string(),
                            });
                        }
                        Err(e) => {
                            logger.error(format!("[SCTP] ❌ Error guardando: {}", e));
                            
                            let _ = event_tx.send(SctpEvent::FileTransferFailed {
                                file_id,
                                error: e,
                            });
                        }
                    }
                }
            }
            
            SctpMessage::FileReject { file_id } => {
                logger.info(format!("[SCTP] ✗ Rechazado: {}", file_id));
                
                // Limpiar ambos lados
                pending_sends.lock().unwrap().remove(&file_id);
                active_receives.lock().unwrap().remove(&file_id);
            }
            
            SctpMessage::TextMessage { text } => {
                logger.info(format!("[SCTP] 💬 Mensaje: {}", text));
                let _ = event_tx.send(SctpEvent::TextMessageReceived { text });
            }
        }
    }
    
    // ========================================================================
    // GUARDAR ARCHIVO EN DISCO
    // ========================================================================
    
    fn save_file(filename: &str, data: &[u8], logger: &Logger) -> Result<PathBuf, String> {
        let downloads_dir = dirs::download_dir()
            .or_else(|| {
                dirs::home_dir().and_then(|h| {
                    let descargas = h.join("Descargas");
                    if descargas.exists() {
                        Some(descargas)
                    } else {
                        Some(h.join("Downloads"))
                    }
                })
            })
            .unwrap_or_else(|| PathBuf::from("./downloads"));
        
        logger.info(format!("[SCTP] Directorio: {:?}", downloads_dir));
        
        std::fs::create_dir_all(&downloads_dir)
            .map_err(|e| format!("Error creando directorio: {}", e))?;
        
        let mut path = downloads_dir.join(filename);
        let mut counter = 1;
        let filename_path = PathBuf::from(filename);
        
        while path.exists() {
            let stem = filename_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("file");
            
            let ext = filename_path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            
            let new_name = if ext.is_empty() {
                format!("{} ({})", stem, counter)
            } else {
                format!("{} ({}).{}", stem, counter, ext)
            };
            
            path = downloads_dir.join(&new_name);
            counter += 1;
            
            if counter > 1000 {
                return Err("Demasiados archivos duplicados".to_string());
            }
        }
        
        std::fs::write(&path, data)
            .map_err(|e| format!("Error escribiendo archivo: {}", e))?;
        
        Ok(path)
    }
    
    // ========================================================================
    // API PÚBLICA: ENVIAR ARCHIVO
    // ========================================================================
    
     pub fn send_file(&self, file_path: PathBuf) -> Result<String, String> {
        // ✅ Log para debugging
        self.logger.info(format!(
            "[SCTP] send_file() llamado en manager {:p}",
            self as *const _
        ));
        
        let file_id = uuid::Uuid::new_v4().to_string();
        
        self.logger.info(format!("[SCTP] 📤 Preparando: {:?}", file_path));
        
        let filename = file_path
            .file_name()
            .ok_or("Nombre de archivo inválido")?
            .to_string_lossy()
            .to_string();
        
        let metadata = std::fs::metadata(&file_path)
            .map_err(|e| format!("Error leyendo metadata: {}", e))?;
        
        let file_size = metadata.len();
        
        if file_size > 100_000_000 {
            return Err(format!(
                "Archivo demasiado grande: {:.2} MB (máximo 100 MB)",
                file_size as f64 / 1_048_576.0
            ));
        }
        
        let mime_type = mime_guess::from_path(&file_path)
            .first_or_octet_stream()
            .to_string();
        
        self.logger.info(format!(
            "[SCTP] Archivo: {} ({:.2} MB, {})",
            filename,
            file_size as f64 / 1_048_576.0,
            mime_type
        ));
        
        self.pending_sends.lock().unwrap().insert(
            file_id.clone(),
            PendingSend {
                file_path,
                file_size,
                filename: filename.clone(),
            },
        );
        
        let offer = SctpMessage::FileOffer {
            file_id: file_id.clone(),
            filename,
            file_size,
            mime_type,
        };
        
        self.send_message(offer)?;
        
        self.logger.info(format!("[SCTP] ✓ Oferta enviada: {}", file_id));
        
        Ok(file_id)
    }
    
    // ========================================================================
    // API PÚBLICA: ACEPTAR ARCHIVO
    // ========================================================================
    
    pub fn accept_file(&self, file_id: String) {
        self.logger.info(format!("[SCTP] 👍 Aceptando: {}", file_id));
        
        let accept = SctpMessage::FileAccept {
            file_id: file_id.clone(),
        };
        
        if let Err(e) = self.send_message(accept) {
            self.logger.error(format!("[SCTP] Error enviando accept: {}", e));
            return;
        }
        
        // ✅ FIX CRÍTICO: Verificar DÓNDE está el archivo
        // - Si estamos RECIBIENDO (active_receives): solo marcar como aceptado
        // - Si estamos ENVIANDO (pending_sends): iniciar thread de envío
        
        let is_sender = {
            let sends = self.pending_sends.lock().unwrap();
            sends.contains_key(&file_id)
        };
        
        let is_receiver = {
            let receives = self.active_receives.lock().unwrap();
            receives.contains_key(&file_id)
        };
        
        self.logger.info(format!(
            "[SCTP] Estado de archivo {}: sender={}, receiver={}",
            file_id, is_sender, is_receiver
        ));
        
        // ========================================================================
        // CASO 1: Somos el EMISOR - Iniciar envío de datos
        // ========================================================================
        if is_sender {
            self.logger.info(format!(
                "[SCTP] 📤 Iniciando envío como SENDER para: {}",
                file_id
            ));
            
            let pending_sends = self.pending_sends.clone();
            let manager = Arc::new(self.clone());
            let logger = self.logger.clone();
            
            std::thread::spawn(move || {
                let pending = {
                    let mut sends = pending_sends.lock().unwrap();
                    sends.remove(&file_id)
                };
                
                if let Some(pending) = pending {
                    logger.info(format!(
                        "[SCTP Thread] ✓ Archivo encontrado: {} ({} bytes)",
                        pending.filename,
                        pending.file_size
                    ));
                    
                    if let Err(e) = Self::send_file_data_thread(
                        file_id.clone(), 
                        pending, 
                        manager, 
                        logger.clone()
                    ) {
                        logger.error(format!("[SCTP] ❌ Error enviando: {}", e));
                    }
                } else {
                    logger.error(format!(
                        "[SCTP] ⚠️ No se encontró archivo pendiente: {}", 
                        file_id
                    ));
                }
            });
            
            return;
        }
        
        // ========================================================================
        // CASO 2: Somos el RECEPTOR - Solo confirmar (datos llegarán por RX)
        // ========================================================================
        if is_receiver {
            self.logger.info(format!(
                "[SCTP] 📥 Esperando datos como RECEIVER para: {}",
                file_id
            ));
            return;
        }
        
        // ========================================================================
        // CASO 3: ERROR - Archivo no encontrado en ningún lado
        // ========================================================================
        self.logger.error(format!(
            "[SCTP] ❌ CRÍTICO: accept_file() llamado para ID desconocido: {}",
            file_id
        ));
    }
    
    // ========================================================================
    // THREAD DE ENVÍO DE DATOS
    // ========================================================================
    
    fn send_file_data_thread(
        file_id: String,
        pending: PendingSend,
        manager: Arc<SctpChannelManager>,
        logger: Logger,
    ) -> Result<(), String> {
        logger.info(format!(
            "[SCTP] → Iniciando envío: {} ({:.2} MB)",
            pending.filename,
            pending.file_size as f64 / 1_048_576.0
        ));

        let file_data = std::fs::read(&pending.file_path)
            .map_err(|e| format!("Error leyendo archivo: {}", e))?;

        const CHUNK_SIZE: usize = 1024;
        let chunks: Vec<&[u8]> = file_data.chunks(CHUNK_SIZE).collect();
        let total_chunks = chunks.len();

        let start = Instant::now();
        let mut bytes_sent = 0u64;

        for (i, chunk) in chunks.iter().enumerate() {
            let msg = SctpMessage::FileData {
                file_id: file_id.clone(),
                data: chunk.to_vec(),
            };

            // ✅ Backpressure con timeout más largo
            let mut attempts = 0;
            let max_attempts = 200; // Aumentar de 100 a 200
            
            loop {
                match manager.send_message(msg.clone()) {
                    Ok(_) => {
                        bytes_sent += chunk.len() as u64;
                        break;
                    }
                    
                    Err(e) if e.contains("llena") => {
                        attempts += 1;
                        
                        if attempts >= max_attempts {
                            logger.error(format!(
                                "[SCTP] ❌ Timeout en chunk {}/{} después de {} intentos",
                                i + 1, total_chunks, max_attempts
                            ));
                            return Err(format!(
                                "Cola saturada en chunk {}/{}",
                                i + 1, total_chunks
                            ));
                        }
                        
                        // ✅ Espera más larga para dejar que DTLS vacíe su cola
                        let wait_ms = if attempts < 10 {
                            20  // 20ms primeros 10 intentos
                        } else if attempts < 50 {
                            50  // 50ms siguientes 40 intentos
                        } else {
                            100 // 100ms después de 50 intentos
                        };
                        
                        if attempts % 20 == 0 {
                            logger.info(format!(
                                "[SCTP] Cola llena, esperando {}ms (intento {}, chunk {}/{})",
                                wait_ms, attempts, i + 1, total_chunks
                            ));
                        }
                        
                        std::thread::sleep(Duration::from_millis(wait_ms));
                    }
                    
                    Err(e) => {
                        logger.error(format!(
                            "[SCTP] ❌ Error enviando chunk {}/{}: {}",
                            i + 1, total_chunks, e
                        ));
                        return Err(e);
                    }
                }
            }

            // ✅ Logging de progreso
            if (i + 1) % (total_chunks / 10).max(1) == 0 {
                let progress = ((i + 1) as f64 / total_chunks as f64) * 100.0;
                let elapsed = start.elapsed().as_secs_f64();
                let speed_kbps = if elapsed > 0.0 {
                    (bytes_sent as f64 / 1024.0) / elapsed
                } else {
                    0.0
                };
                
                logger.info(format!(
                    "[SCTP] → {:.1}% ({}/{} chunks, {:.1} KB/s)",
                    progress, i + 1, total_chunks, speed_kbps
                ));
            }
            
            // ✅ CRÍTICO: Yield cada 10 chunks (antes era cada 50)
            if (i + 1) % 10 == 0 {
                std::thread::sleep(Duration::from_millis(10));
            }
        }

        // Resto del código igual (enviar FileComplete)...
        
        let complete = SctpMessage::FileComplete {
            file_id: file_id.clone(),
        };

        let mut attempts = 0;
        loop {
            match manager.send_message(complete.clone()) {
                Ok(_) => break,
                Err(e) if e.contains("llena") => {
                    attempts += 1;
                    if attempts > 100 {
                        return Err("Timeout enviando FileComplete".to_string());
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(e) => return Err(e),
            }
        }

        let duration = start.elapsed();
        let speed_kbps = (bytes_sent as f64 / 1024.0) / duration.as_secs_f64();
        
        logger.info(format!(
            "[SCTP] ✓ Transferencia completa en {:.2}s ({:.1} KB/s, {} chunks)",
            duration.as_secs_f64(),
            speed_kbps,
            total_chunks
        ));

        Ok(())
    }
    
    // ========================================================================
    // API PÚBLICA: RECHAZAR ARCHIVO
    // ========================================================================
    
    pub fn reject_file(&self, file_id: String) {
        self.logger.info(format!("[SCTP] 👎 Rechazando: {}", file_id));
        
        let reject = SctpMessage::FileReject {
            file_id: file_id.clone(),
        };
        
        let _ = self.send_message(reject);
        
        self.pending_sends.lock().unwrap().remove(&file_id);
        self.active_receives.lock().unwrap().remove(&file_id);
    }
    
    pub fn on_channel_ready(&self) -> Result<(), String> {
        // ✅ Log dirección para confirmar que es la misma instancia
        self.logger.info(format!(
            "[SCTP] 🟢 on_channel_ready() llamado en manager {:p}",
            self as *const _
        ));
        
        self.is_ready.store(true, Ordering::SeqCst);
        
        self.logger.info(
            "[SCTP] ✓ is_ready = true establecido".to_string()
        );
        
        self.event_tx.send(SctpEvent::ChannelReady)
            .map_err(|e| {
                self.logger.error(format!(
                    "[SCTP] ❌ Error enviando ChannelReady: {}",
                    e
                ));
                format!("Error enviando evento: {}", e)
            })?;
        
        self.logger.info(
            "[SCTP] ✓✓✓ Evento ChannelReady enviado a UI".to_string()
        );
        
        Ok(())
    }

    // ========================================================================
    // ENVIAR MENSAJE GENÉRICO
    // ========================================================================
    
    fn send_message(&self, msg: SctpMessage) -> Result<(), String> {
        // ✅ Log dirección para debugging
        self.logger.info(format!(
            "[SCTP] send_message() llamado en manager {:p}",
            self as *const _
        ));
        
        // ✅ Verificar estado
        let is_ready = self.is_ready.load(Ordering::SeqCst);
        
        self.logger.info(format!(
            "[SCTP] Estado del canal: is_ready = {}",
            is_ready
        ));
        
        if !is_ready {
            self.logger.error(
                "[SCTP] ❌ send_message: Canal NO está listo".to_string()
            );
            return Err("Canal SCTP no está listo - espera a que DTLS complete el handshake".to_string());
        }

        self.logger.info("[SCTP] ✓ Canal verificado como listo".to_string());

        let bin = bincode::serialize(&msg)
            .map_err(|e| {
                self.logger.error(format!("[SCTP] Error serializando: {}", e));
                format!("Error serializando: {}", e)
            })?;

        self.logger.info(format!(
            "[SCTP] ✓ Mensaje serializado: {} bytes (tipo: {:?})",
            bin.len(),
            std::mem::discriminant(&msg)
        ));

        let state = self.peer_state.lock().map_err(|e| {
            self.logger.error(format!("[SCTP] Error lockeando peer_state: {}", e));
            format!("Error de lock: {}", e)
        })?;
        
        self.logger.info(format!(
            "[SCTP] Buscando peer activo entre {} peers",
            state.peers.len()
        ));
        
        for (peer_id, peer) in state.peers.iter() {
            self.logger.info(format!(
                "[SCTP] Evaluando peer '{}': active={}, has_transport={}",
                peer.ice_ufrag,
                peer.is_active,
                peer.sctp_transport.is_some()
            ));
            
            if !peer.is_active {
                continue;
            }
            
            if let Some(transport) = &peer.sctp_transport {
                self.logger.info(format!(
                    "[SCTP] ✓ Usando transport de peer '{}'",
                    peer.ice_ufrag
                ));
                
                return transport.send(bin).map_err(|e| {
                    self.logger.error(format!(
                        "[SCTP] ❌ transport.send() falló: {}",
                        e
                    ));
                    format!("Error en transport.send(): {}", e)
                }).map(|_| {
                    self.logger.info(format!(
                        "[SCTP] ✓✓✓ Mensaje enviado exitosamente por peer '{}'",
                        peer.ice_ufrag
                    ));
                });
            } else {
                self.logger.error(format!(
                    "[SCTP] Peer '{}' activo pero sin sctp_transport",
                    peer.ice_ufrag
                ));
            }
        }

        self.logger.error(
            "[SCTP] ❌ No se encontró ningún peer activo con transport disponible".to_string()
        );
        
        for (peer_id, peer) in state.peers.iter() {
            self.logger.error(format!(
                "[SCTP DEBUG] Peer '{}': active={}, has_transport={}",
                peer.ice_ufrag,
                peer.is_active,
                peer.sctp_transport.is_some()
            ));
        }
        
        Err("No hay peer activo con transport disponible".to_string())
    }

}

impl Clone for SctpChannelManager {
    fn clone(&self) -> Self {
        Self {
            event_tx: self.event_tx.clone(),
            peer_state: self.peer_state.clone(),
            logger: self.logger.clone(),
            pending_sends: self.pending_sends.clone(),
            active_receives: self.active_receives.clone(),
            is_ready: self.is_ready.clone(),
        }
    }
}