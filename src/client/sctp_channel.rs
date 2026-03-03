// client/sctp_channel.rs
use crate::client::peer::SharedPeerState;
use crate::logger::Logger;
use crate::sync_utils::secure_lock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{mpsc::Sender, Arc, Mutex},
    time::Instant,
};

// ============================================================================
// SERIALIZACIÓN MANUAL
// ============================================================================

// Identificadores de tipo de mensaje (1 byte)
const MSG_FILE_OFFER:    u8 = 0x01;
const MSG_FILE_ACCEPT:   u8 = 0x02;
const MSG_FILE_REJECT:   u8 = 0x03;
const MSG_FILE_DATA:     u8 = 0x04;
const MSG_FILE_COMPLETE: u8 = 0x05;
const MSG_TEXT_MESSAGE:  u8 = 0x06;

/// Escribe un string con prefijo de longitud (4 bytes big-endian)
fn write_string(buf: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    buf.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
    buf.extend_from_slice(bytes);
}

/// Lee un string con prefijo de longitud desde un slice
fn read_string(data: &[u8], offset: &mut usize) -> Result<String, String> {
    if *offset + 4 > data.len() {
        return Err("Buffer insuficiente para leer longitud de string".to_string());
    }
    let len = u32::from_be_bytes([
        data[*offset],
        data[*offset + 1],
        data[*offset + 2],
        data[*offset + 3],
    ]) as usize;
    *offset += 4;

    if *offset + len > data.len() {
        return Err(format!(
            "Buffer insuficiente: se necesitan {} bytes, hay {}",
            len,
            data.len() - *offset
        ));
    }

    let s = std::str::from_utf8(&data[*offset..*offset + len])
        .map_err(|e| format!("UTF-8 inválido: {}", e))?
        .to_string();
    *offset += len;
    Ok(s)
}

/// Lee un u64 big-endian
fn read_u64(data: &[u8], offset: &mut usize) -> Result<u64, String> {
    if *offset + 8 > data.len() {
        return Err("Buffer insuficiente para u64".to_string());
    }
    let val = u64::from_be_bytes([
        data[*offset],     data[*offset + 1],
        data[*offset + 2], data[*offset + 3],
        data[*offset + 4], data[*offset + 5],
        data[*offset + 6], data[*offset + 7],
    ]);
    *offset += 8;
    Ok(val)
}

// ============================================================================
// MENSAJES INTERNOS DEL PROTOCOLO
// ============================================================================

#[derive(Debug, Clone)]
pub enum SctpMessage {
    FileOffer    { file_id: String, filename: String, file_size: u64, mime_type: String },
    FileAccept   { file_id: String },
    FileReject   { file_id: String },
    FileData     { file_id: String, data: Vec<u8> },
    FileComplete { file_id: String },
    TextMessage  { text: String },
}

impl SctpMessage {
    /// Serializa el mensaje a bytes (reemplaza bincode::serialize)
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::new();

        match self {
            SctpMessage::FileOffer { file_id, filename, file_size, mime_type } => {
                buf.push(MSG_FILE_OFFER);
                write_string(&mut buf, file_id);
                write_string(&mut buf, filename);
                buf.extend_from_slice(&file_size.to_be_bytes());
                write_string(&mut buf, mime_type);
            }

            SctpMessage::FileAccept { file_id } => {
                buf.push(MSG_FILE_ACCEPT);
                write_string(&mut buf, file_id);
            }

            SctpMessage::FileReject { file_id } => {
                buf.push(MSG_FILE_REJECT);
                write_string(&mut buf, file_id);
            }

            SctpMessage::FileData { file_id, data } => {
                buf.push(MSG_FILE_DATA);
                write_string(&mut buf, file_id);
                buf.extend_from_slice(&(data.len() as u32).to_be_bytes());
                buf.extend_from_slice(data);
            }

            SctpMessage::FileComplete { file_id } => {
                buf.push(MSG_FILE_COMPLETE);
                write_string(&mut buf, file_id);
            }

            SctpMessage::TextMessage { text } => {
                buf.push(MSG_TEXT_MESSAGE);
                write_string(&mut buf, text);
            }
        }

        buf
    }

    /// Deserializa bytes a mensaje (reemplaza bincode::deserialize)
    pub fn from_bytes(data: &[u8]) -> Result<Self, String> {
        if data.is_empty() {
            return Err("Buffer vacío".to_string());
        }

        let msg_type = data[0];
        let mut offset = 1;

        match msg_type {
            MSG_FILE_OFFER => {
                let file_id   = read_string(data, &mut offset)?;
                let filename  = read_string(data, &mut offset)?;
                let file_size = read_u64(data, &mut offset)?;
                let mime_type = read_string(data, &mut offset)?;
                Ok(SctpMessage::FileOffer { file_id, filename, file_size, mime_type })
            }

            MSG_FILE_ACCEPT => {
                let file_id = read_string(data, &mut offset)?;
                Ok(SctpMessage::FileAccept { file_id })
            }

            MSG_FILE_REJECT => {
                let file_id = read_string(data, &mut offset)?;
                Ok(SctpMessage::FileReject { file_id })
            }

            MSG_FILE_DATA => {
                let file_id = read_string(data, &mut offset)?;

                if offset + 4 > data.len() {
                    return Err("Buffer insuficiente para longitud de data".to_string());
                }
                let data_len = u32::from_be_bytes([
                    data[offset], data[offset+1],
                    data[offset+2], data[offset+3],
                ]) as usize;
                offset += 4;

                if offset + data_len > data.len() {
                    return Err(format!(
                        "Buffer insuficiente para datos: necesita {} bytes",
                        data_len
                    ));
                }
                let payload = data[offset..offset + data_len].to_vec();
                Ok(SctpMessage::FileData { file_id, data: payload })
            }

            MSG_FILE_COMPLETE => {
                let file_id = read_string(data, &mut offset)?;
                Ok(SctpMessage::FileComplete { file_id })
            }

            MSG_TEXT_MESSAGE => {
                let text = read_string(data, &mut offset)?;
                Ok(SctpMessage::TextMessage { text })
            }

            other => Err(format!("Tipo de mensaje desconocido: 0x{:02X}", other)),
        }
    }
}

// ============================================================================
// EVENTOS PÚBLICOS (hacia UI)  — sin cambios
// ============================================================================

#[derive(Debug, Clone)]
pub enum SctpEvent {
    ChannelReady,
    FileOfferReceived  { file_id: String, filename: String, file_size: u64, mime_type: String },
    FileTransferProgress { file_id: String, bytes_received: u64, total_bytes: u64 },
    FileTransferComplete { file_id: String, local_path: String },
    FileTransferFailed   { file_id: String, error: String },
    TextMessageReceived  { text: String },
}

// ============================================================================
// ESTRUCTURAS INTERNAS — sin cambios
// ============================================================================

#[derive(Debug)]
pub struct PendingSend {
    file_path: PathBuf,
    file_size: u64,
    filename:  String,
}

#[derive(Debug)]
pub struct ActiveReceive {
    pub filename:      String,
    pub file_size:     u64,
    pub _mime_type:    String,
    pub data_received: Vec<u8>,
    pub _started_at:   Instant,
}

// ============================================================================
// MANAGER PRINCIPAL
// ============================================================================

pub struct SctpChannelManager {
    pub event_tx:       Sender<SctpEvent>,
    pub peer_state:     SharedPeerState,
    logger:             Logger,
    pub pending_sends:  Arc<Mutex<HashMap<String, PendingSend>>>,
    pub active_receives: Arc<Mutex<HashMap<String, ActiveReceive>>>,
    is_ready:           Arc<AtomicBool>,
}

impl std::fmt::Debug for SctpChannelManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SctpChannelManager")
            .field("pending_sends",  &self.pending_sends)
            .field("active_receives", &self.active_receives)
            .finish()
    }
}

// ============================================================================
// MANAGER PRINCIPAL
// ============================================================================


impl SctpChannelManager {
    pub fn new(event_tx: Sender<SctpEvent>, peer_state: SharedPeerState, logger: Logger) -> Self {
        //  Log ANTES de crear la instancia
        logger.info("[SCTP] Creando  SctpChannelManager...".to_string());

        let instance = Self {
            event_tx,
            peer_state,
            logger: logger.clone(),
            pending_sends: Arc::new(Mutex::new(HashMap::new())),
            active_receives: Arc::new(Mutex::new(HashMap::new())),
            is_ready: Arc::new(AtomicBool::new(false)),
        };

        //  Log dirección de memoria para debugging
        logger.info(format!(
            "[SCTP] Manager creado en dirección: {:p}",
            &instance as *const _
        ));

        instance
    }

    // ========================================================================
    // MANEJO DE MENSAJES ENTRANTES
    // ========================================================================

    pub fn handle_incoming_message(
        msg:             SctpMessage,
        event_tx:        Sender<SctpEvent>,
        logger:          Logger,
        active_receives: Arc<Mutex<HashMap<String, ActiveReceive>>>,
        pending_sends:   Arc<Mutex<HashMap<String, PendingSend>>>,
        manager:         Arc<SctpChannelManager>,
    ) {
        match msg {
            SctpMessage::FileOffer { file_id, filename, file_size, mime_type } => {
                logger.info(format!(
                    "[SCTP] Oferta: {} ({:.2} MB, {})",
                    filename, file_size as f64 / 1_048_576.0, mime_type
                ));

                secure_lock(&active_receives).insert(
                    file_id.clone(),
                    ActiveReceive {
                        filename:      filename.clone(),
                        file_size,
                        _mime_type:    mime_type.clone(),
                        data_received: Vec::with_capacity(file_size as usize),
                        _started_at:   Instant::now(),
                    },
                );

                let _ = event_tx.send(SctpEvent::FileOfferReceived {
                    file_id, filename, file_size, mime_type,
                });
            }

            SctpMessage::FileAccept { file_id } => {
                logger.info(format!("[SCTP] ✓ FileAccept recibido: {}", file_id));

                let pending = secure_lock(&pending_sends).remove(&file_id);

                if let Some(pending) = pending {
                    logger.info(format!(
                        "[SCTP] Iniciando envío de {} ({:.2} MB)",
                        pending.filename,
                        pending.file_size as f64 / 1_048_576.0
                    ));

                    let manager_clone = manager.clone();
                    let logger_clone  = logger.clone();

                    std::thread::spawn(move || {
                        if let Err(e) = SctpChannelManager::send_file_data_thread(
                            file_id.clone(), pending, manager_clone, logger_clone.clone(),
                        ) {
                            logger_clone.error(format!(
                                "[SCTP Thread] Error enviando archivo: {}", e
                            ));
                        }
                    });
                } else {
                    logger.error(format!(
                        "[SCTP] FileAccept para ID desconocido: {}", file_id
                    ));
                }
            }

            SctpMessage::FileData { file_id, data } => {
                let mut receives = secure_lock(&active_receives);

                if let Some(transfer) = receives.get_mut(&file_id) {
                    transfer.data_received.extend_from_slice(&data);

                    let progress = transfer.data_received.len() as u64;
                    let total    = transfer.file_size;

                    logger.info(format!(
                        "[SCTP] {}: {:.1}% ({}/{})",
                        file_id,
                        (progress as f64 / total as f64) * 100.0,
                        progress, total
                    ));

                    let _ = event_tx.send(SctpEvent::FileTransferProgress {
                        file_id: file_id.clone(),
                        bytes_received: progress,
                        total_bytes: total,
                    });
                } else {
                    logger.error(format!(
                        "[SCTP] FileData para transferencia desconocida: {}", file_id
                    ));
                }
            }

            SctpMessage::FileComplete { file_id } => {
                logger.info(format!("[SCTP] Completo: {}", file_id));

                let mut receives = secure_lock(&active_receives);

                if let Some(transfer) = receives.remove(&file_id) {
                    if transfer.data_received.len() as u64 != transfer.file_size {
                        logger.error(format!(
                            "[SCTP] Tamaño incorrecto: {} (esperado: {})",
                            transfer.data_received.len(), transfer.file_size
                        ));
                        let _ = event_tx.send(SctpEvent::FileTransferFailed {
                            file_id,
                            error: "Tamaño de archivo incorrecto".to_string(),
                        });
                        return;
                    }

                    match Self::save_file(&transfer.filename, &transfer.data_received, &logger) {
                        Ok(path) => {
                            let _ = event_tx.send(SctpEvent::FileTransferComplete {
                                file_id,
                                local_path: path.to_string_lossy().to_string(),
                            });
                        }
                        Err(e) => {
                            let _ = event_tx.send(SctpEvent::FileTransferFailed {
                                file_id, error: e,
                            });
                        }
                    }
                }
            }

            SctpMessage::FileReject { file_id } => {
                logger.info(format!("[SCTP] Rechazado: {}", file_id));
                secure_lock(&pending_sends).remove(&file_id);
                secure_lock(&active_receives).remove(&file_id);
            }

            SctpMessage::TextMessage { text } => {
                logger.info(format!("[SCTP] Mensaje: {}", text));
                let _ = event_tx.send(SctpEvent::TextMessageReceived { text });
            }
        }
    }

    // ========================================================================
    // GUARDAR ARCHIVO EN DISCO
    // ========================================================================

    fn save_file(filename: &str, data: &[u8], logger: &Logger) -> Result<PathBuf, String> {
        let downloads_dir = match dirs::download_dir().or_else(|| {
            dirs::home_dir().map(|h| {
                let descargas = h.join("Descargas");
                if descargas.exists() {
                    descargas
                } else {
                    h.join("Downloads")
                }
            })
        }) {
            Some(dir) => dir,
            None => PathBuf::from("./downloads"),
        };

        logger.info(format!("[SCTP] Directorio: {:?}", downloads_dir));

        std::fs::create_dir_all(&downloads_dir)
            .map_err(|e| format!("Error creando directorio: {}", e))?;

        let mut path = downloads_dir.join(filename);
        let mut counter = 1;
        let filename_path = PathBuf::from(filename);

        while path.exists() {
            let mut stem = "file";
            if let Some(s) = filename_path.file_stem() {
                if let Some(s_str) = s.to_str() {
                    stem = s_str;
                }
            }

            let mut ext = "";
            if let Some(e) = filename_path.extension() {
                if let Some(e_str) = e.to_str() {
                    ext = e_str;
                }
            }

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

        std::fs::write(&path, data).map_err(|e| format!("Error escribiendo archivo: {}", e))?;

        Ok(path)
    }

    // ========================================================================
    // API PÚBLICA: ENVIAR ARCHIVO
    // ========================================================================

    pub fn send_file(&self, file_path: PathBuf) -> Result<String, String> {
        let file_id = uuid::Uuid::new_v4().to_string();

        let filename = file_path.file_name()
            .ok_or("Nombre de archivo inválido")?
            .to_string_lossy().to_string();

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
            .first_or_octet_stream().to_string();

        secure_lock(&self.pending_sends).insert(
            file_id.clone(),
            PendingSend { file_path, file_size, filename: filename.clone() },
        );

        self.send_message(SctpMessage::FileOffer {
            file_id: file_id.clone(), filename, file_size, mime_type,
        })?;

        Ok(file_id)
    }


    // ========================================================================
    // API PÚBLICA: ACEPTAR ARCHIVO
    // ========================================================================

    pub fn accept_file(&self, file_id: String) {
        if let Err(e) = self.send_message(SctpMessage::FileAccept { file_id: file_id.clone() }) {
            self.logger.error(format!("[SCTP] Error enviando accept: {}", e));
            return;
        }

        let is_sender   = secure_lock(&self.pending_sends).contains_key(&file_id);
        let is_receiver = secure_lock(&self.active_receives).contains_key(&file_id);

        if is_sender {
            let pending_sends = self.pending_sends.clone();
            let manager       = Arc::new(self.clone());
            let logger        = self.logger.clone();

            std::thread::spawn(move || {
                let pending = secure_lock(&pending_sends).remove(&file_id);
                if let Some(pending) = pending {
                    if let Err(e) = Self::send_file_data_thread(
                        file_id.clone(), pending, manager, logger.clone(),
                    ) {
                        logger.error(format!("[SCTP] Error enviando: {}", e));
                    }
                }
            });
            return;
        }

        if is_receiver {
            self.logger.info(format!(
                "[SCTP] Esperando datos como RECEIVER para: {}", file_id
            ));
            return;
        }

        self.logger.error(format!(
            "[SCTP] accept_file() para ID desconocido: {}", file_id
        ));
    }

    // ========================================================================
    // THREAD DE ENVÍO DE DATOS
    // ========================================================================

    fn send_file_data_thread(
        file_id: String,
        pending: PendingSend,
        manager: Arc<SctpChannelManager>,
        logger:  Logger,
    ) -> Result<(), String> {
        logger.info(format!(
            "[SCTP] Iniciando envío: {} ({:.2} MB)",
            pending.filename, pending.file_size as f64 / 1_048_576.0
        ));

        let file_data = std::fs::read(&pending.file_path)
            .map_err(|e| format!("Error leyendo archivo: {}", e))?;

        const CHUNK_SIZE: usize = 1024;
        let chunks      = file_data.chunks(CHUNK_SIZE);
        let total_chunks = (file_data.len() + CHUNK_SIZE - 1) / CHUNK_SIZE;

        let start      = Instant::now();
        let mut bytes_sent = 0u64;

        for (i, chunk) in chunks.enumerate() {
            let msg = SctpMessage::FileData {
                file_id: file_id.clone(),
                data: chunk.to_vec(),
            };

            // sctp_proto maneja retransmisión internamente,
            // el backoff aquí es solo para presión de cola local
            let mut attempts = 0;
            loop {
                match manager.send_message(msg.clone()) {
                    Ok(_) => {
                        bytes_sent += chunk.len() as u64;
                        break;
                    }
                    Err(e) if e.contains("llena") => {
                        attempts += 1;
                        if attempts >= 200 {
                            return Err(format!(
                                "Cola saturada en chunk {}/{}", i + 1, total_chunks
                            ));
                        }
                        let wait_ms = if attempts < 10 { 20 }
                                      else if attempts < 50 { 50 }
                                      else { 100 };
                        std::thread::sleep(Duration::from_millis(wait_ms));
                    }
                    Err(e) => return Err(e),
                }
            }

            // Yield periódico para que el thread DTLS pueda consumir
            if (i + 1) % 10 == 0 {
                std::thread::sleep(Duration::from_millis(10));
            }
        }

        // Señal de fin
        let complete = SctpMessage::FileComplete { file_id: file_id.clone() };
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

        let duration   = start.elapsed();
        let speed_kbps = (bytes_sent as f64 / 1024.0) / duration.as_secs_f64();

        logger.info(format!(
            "[SCTP] Transferencia completa: {:.2}s, {:.1} KB/s, {} chunks",
            duration.as_secs_f64(), speed_kbps, total_chunks
        ));

        Ok(())
    }

    // ========================================================================
    // API PÚBLICA: RECHAZAR ARCHIVO
    // ========================================================================

    pub fn reject_file(&self, file_id: String) {
        self.logger.info(format!("[SCTP] Rechazando: {}", file_id));

        let reject = SctpMessage::FileReject {
            file_id: file_id.clone(),
        };

        let _ = self.send_message(reject);

        secure_lock(&self.pending_sends).remove(&file_id);
        secure_lock(&self.active_receives).remove(&file_id);
    }

    pub fn on_channel_ready(&self) -> Result<(), String> {
        self.is_ready.store(true, Ordering::SeqCst);
        self.logger.info("[SCTP] Canal listo".to_string());

        self.event_tx.send(SctpEvent::ChannelReady)
            .map_err(|e| format!("Error enviando ChannelReady: {}", e))
    }


    // ========================================================================
    // ENVIAR MENSAJE GENÉRICO
    // ========================================================================

    fn send_message(&self, msg: SctpMessage) -> Result<(), String> {
        if !self.is_ready.load(Ordering::SeqCst) {
            return Err("Canal SCTP no está listo".to_string());
        }

        // Serialización manual (reemplaza bincode::serialize)
        let bin = msg.to_bytes();

        self.logger.info(format!(
            "[SCTP] Mensaje serializado: {} bytes",
            bin.len()
        ));

        let state = self.peer_state.lock()
            .map_err(|e| format!("Error de lock: {}", e))?;

        for (_peer_id, peer) in state.peers.iter() {
            if !peer.is_active { continue; }

            if let Some(transport) = &peer.sctp_transport {
                return transport.send(bin).map_err(|e| {
                    format!("Error en transport.send(): {}", e)
                });
            }
        }


        self.logger
            .error("[SCTP] No se encontró ningún peer activo con transport disponible".to_string());

        for (_peer_id, peer) in state.peers.iter() {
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
