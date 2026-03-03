use crate::logger::Logger;
use bytes::Bytes;
use sctp_proto::{
    Association, AssociationHandle, ClientConfig, DatagramEvent,
    Endpoint, EndpointConfig, Event, Payload,
    PayloadProtocolIdentifier, ServerConfig, StreamEvent, Transmit,
};
use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Debug, Clone, PartialEq)]
pub enum SctpHandshakeState {
    Idle,
    Connecting,
    CookieEchoed,
    Established,
    Failed,
}

pub struct SctpTransport {
    logger: Logger,
    outgoing_queue: Arc<Mutex<VecDeque<Vec<u8>>>>,
    endpoint: Arc<Mutex<Option<Endpoint>>>,
    association: Arc<Mutex<Option<Association>>>,
    handshake_state: Arc<Mutex<SctpHandshakeState>>,
    has_pending: Arc<AtomicBool>,
    remote_addr: Arc<Mutex<Option<SocketAddr>>>,
    is_client: Arc<Mutex<bool>>,
}

impl std::fmt::Debug for SctpTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SctpTransport")
            .field("handshake_state", &self.handshake_state)
            .field("has_pending", &self.has_pending)
            .finish()
    }
}

impl SctpTransport {
    pub fn new(logger: Logger) -> Self {
        Self {
            logger,
            outgoing_queue: Arc::new(Mutex::new(VecDeque::new())),
            endpoint: Arc::new(Mutex::new(None)),
            association: Arc::new(Mutex::new(None)),
            handshake_state: Arc::new(Mutex::new(SctpHandshakeState::Idle)),
            has_pending: Arc::new(AtomicBool::new(false)),
            remote_addr: Arc::new(Mutex::new(None)),
            is_client: Arc::new(Mutex::new(false)),
        }
    }

    // =========================================================================
    // HANDSHAKE SCTP
    // =========================================================================

    pub fn start_handshake_client(&self, remote_addr: SocketAddr) -> Result<(), String> {
        self.logger.info(format!(
            "[SCTP] Iniciando handshake como CLIENT hacia {}", remote_addr
        ));

        *self.remote_addr.lock().unwrap() = Some(remote_addr);
        *self.is_client.lock().unwrap() = true;

        let mut endpoint = Endpoint::new(
            Arc::new(EndpointConfig::default()),
            None,
        );

        let (_handle, assoc) = endpoint
            .connect(ClientConfig::default(), remote_addr)
            .map_err(|e| format!("[SCTP] Error en connect: {:?}", e))?;

        // Flush transmisiones iniciales del endpoint (contiene el INIT)
        self.flush_endpoint_transmits(&mut endpoint)?;

        *self.association.lock().unwrap() = Some(assoc);
        *self.endpoint.lock().unwrap() = Some(endpoint);
        *self.handshake_state.lock().unwrap() = SctpHandshakeState::Connecting;

        self.logger.info("[SCTP] INIT encolado — esperando INIT-ACK".to_string());
        Ok(())
    }

    fn start_handshake_server(
        &self,
        remote_addr: SocketAddr,
        data: &[u8],
    ) -> Result<(), String> {
        self.logger.info(format!(
            "[SCTP] Aceptando handshake como SERVER desde {}", remote_addr
        ));

        *self.remote_addr.lock().unwrap() = Some(remote_addr);
        *self.is_client.lock().unwrap() = false;

        let mut endpoint = Endpoint::new(
            Arc::new(EndpointConfig::default()),
            Some(Arc::new(ServerConfig::default())),
        );

        // Entregar el INIT al endpoint y recoger el resultado directamente
        // handle() retorna Option<(AssociationHandle, DatagramEvent)>
        let result = endpoint.handle(
            Instant::now(),
            remote_addr,
            None,
            None,
            Bytes::copy_from_slice(data),
        );

        let mut new_assoc: Option<Association> = None;

        if let Some((_handle, event)) = result {
            match event {
                DatagramEvent::NewAssociation(assoc) => {
                    new_assoc = Some(assoc);
                }
                // En sctp-proto 0.2.2 solo existe NewAssociation como variante
                // que produce una Association nueva. AssociationEvent se maneja
                // pasándolo directamente a la Association existente.
                _ => {}
            }
        }

        // Flush transmits del endpoint (INIT-ACK)
        self.flush_endpoint_transmits(&mut endpoint)?;

        if let Some(mut assoc) = new_assoc {
            self.flush_assoc_transmits(&mut assoc)?;
            *self.association.lock().unwrap() = Some(assoc);
        }

        *self.endpoint.lock().unwrap() = Some(endpoint);
        *self.handshake_state.lock().unwrap() = SctpHandshakeState::Connecting;

        self.logger.info("[SCTP] INIT-ACK encolado — esperando COOKIE-ECHO".to_string());
        Ok(())
    }

    // =========================================================================
    // PROCESAMIENTO ENTRANTE
    // =========================================================================

    pub fn handle_incoming(
        &self,
        data: &[u8],
        remote_addr: SocketAddr,
    ) -> Result<Option<Vec<u8>>, String> {
        // Si no hay endpoint todavía, somos servidor recibiendo el INIT
        {
            let ep_guard = self.endpoint.lock().unwrap();
            if ep_guard.is_none() {
                drop(ep_guard);
                self.start_handshake_server(remote_addr, data)?;
                return Ok(None);
            }
        }

        // Entregar datos al endpoint
        // handle() retorna Option<(AssociationHandle, DatagramEvent)>
        let event_opt = {
            let mut ep_guard = self.endpoint.lock().unwrap();
            if let Some(ep) = ep_guard.as_mut() {
                ep.handle(
                    Instant::now(),
                    remote_addr,
                    None,
                    None,
                    Bytes::copy_from_slice(data),
                )
            } else {
                None
            }
        };

        // Procesar el evento retornado por handle()
        if let Some((_handle, event)) = event_opt {
            match event {
                DatagramEvent::NewAssociation(new_assoc) => {
                    // Servidor: nueva asociación creada
                    *self.association.lock().unwrap() = Some(new_assoc);
                }
                DatagramEvent::AssociationEvent(assoc_event) => {
                    // Evento para la asociación existente
                    let mut assoc_guard = self.association.lock().unwrap();
                    if let Some(assoc) = assoc_guard.as_mut() {
                        assoc.handle_event(assoc_event);
                    }
                }
            }
        }

        // Flush transmits del endpoint (ACKs de handshake, etc.)
        {
            let mut ep_guard = self.endpoint.lock().unwrap();
            if let Some(ep) = ep_guard.as_mut() {
                self.flush_endpoint_transmits(ep)?;
            }
        }

        // Procesar eventos de la asociación (poll de eventos internos)
        let mut app_data: Option<Vec<u8>> = None;
        {
            let mut assoc_guard = self.association.lock().unwrap();
            if let Some(assoc) = assoc_guard.as_mut() {
                loop {
                    match assoc.poll() {
                        Some(Event::Connected) => {
                            *self.handshake_state.lock().unwrap() =
                                SctpHandshakeState::Established;
                            self.logger.info(
                                "[SCTP] ✓ Handshake completado — ESTABLISHED".to_string(),
                            );
                        }

                        Some(Event::Stream(StreamEvent::Readable { id })) => {
                            if let Ok(mut stream) = assoc.stream(id) {
                                let mut buf = Vec::new();
                                // read() retorna Result<Option<Chunks>, Error>
                                match stream.read() {
                                    Ok(Some(mut chunks)) => {
                                        while let Some(chunk) = chunks.next(65536) {
                                            buf.extend_from_slice(&chunk.bytes);
                                        }
                                    }
                                    Ok(None) => {
                                        // No hay datos disponibles aún, no es error
                                    }
                                    Err(e) => {
                                        self.logger.error(format!(
                                            "[SCTP] Error leyendo stream {}: {:?}", id, e
                                        ));
                                    }
                                }
                                if !buf.is_empty() {
                                    self.logger.info(format!(
                                        "[SCTP] Datos app: {} bytes (stream {})",
                                        buf.len(), id
                                    ));
                                    app_data = Some(buf);
                                }
                            }
                        }

                        Some(Event::Stream(StreamEvent::Finished { id })) => {
                            self.logger.info(format!("[SCTP] Stream {} finalizado", id));
                        }

                        Some(other) => {
                            self.logger.info(format!("[SCTP] Evento: {:?}", other));
                        }

                        None => break,
                    }
                }

                self.flush_assoc_transmits(assoc)?;
            }
        }

        Ok(app_data)
    }

    // =========================================================================
    // ENVÍO DE DATOS
    // =========================================================================

    pub fn send(&self, data: Vec<u8>) -> Result<(), String> {
        let state = self.handshake_state.lock().unwrap().clone();
        if state != SctpHandshakeState::Established {
            return Err(format!("Canal SCTP no establecido (estado: {:?})", state));
        }

        let mut assoc_guard = self.association.lock().unwrap();
        let assoc = assoc_guard
            .as_mut()
            .ok_or("Asociación SCTP no inicializada")?;

        let mut stream = assoc
            .stream(0u16)
            .map_err(|e| format!("[SCTP] Error obteniendo stream: {:?}", e))?;

        // write_with_ppi espera &[u8], no Bytes
        stream
            .write_with_ppi(&data, PayloadProtocolIdentifier::Binary)
            .map_err(|e| format!("[SCTP] Error enviando datos: {:?}", e))?;

        self.flush_assoc_transmits(assoc)?;
        Ok(())
    }

    // =========================================================================
    // POLLING Y COLA
    // =========================================================================

    pub fn poll_timeout(&self) -> Result<(), String> {
        let mut assoc_guard = self.association.lock().unwrap();
        if let Some(assoc) = assoc_guard.as_mut() {
            assoc.handle_timeout(Instant::now());
            self.flush_assoc_transmits(assoc)?;
        }
        Ok(())
    }

    pub fn poll_outgoing(&self) -> Option<Vec<u8>> {
        let result = self.outgoing_queue.lock().unwrap().pop_front();
        if result.is_none() {
            self.has_pending.store(false, Ordering::Release);
        }
        result
    }

    pub fn has_pending_data(&self) -> bool {
        self.has_pending.load(Ordering::Acquire)
    }

    pub fn push_front(&self, data: Vec<u8>) {
        let mut queue = self.outgoing_queue.lock().unwrap();
        queue.push_front(data);
        self.has_pending.store(true, Ordering::Release);
    }

    pub fn is_established(&self) -> bool {
        *self.handshake_state.lock().unwrap() == SctpHandshakeState::Established
    }

    pub fn handshake_state(&self) -> SctpHandshakeState {
        self.handshake_state.lock().unwrap().clone()
    }

    // =========================================================================
    // HELPERS PRIVADOS
    // =========================================================================

    fn flush_endpoint_transmits(&self, endpoint: &mut Endpoint) -> Result<(), String> {
        while let Some(transmit) = endpoint.poll_transmit() {
            self.enqueue_transmit(transmit)?;
        }
        Ok(())
    }

    fn flush_assoc_transmits(&self, assoc: &mut Association) -> Result<(), String> {
        while let Some(transmit) = assoc.poll_transmit(Instant::now()) {
            self.enqueue_transmit(transmit)?;
        }
        Ok(())
    }

    fn enqueue_transmit(&self, transmit: Transmit) -> Result<(), String> {
        let bytes = match transmit.payload {
            Payload::RawEncode(data) => {
                let mut buf = Vec::new();
                for chunk in data {
                    buf.extend_from_slice(&chunk);
                }
                buf
            }
            Payload::PartialDecode(_) => {
                self.logger.error(
                    "[SCTP] PartialDecode inesperado en transmit — ignorando".to_string()
                );
                return Ok(());
            }
        };

        if bytes.is_empty() {
            return Ok(());
        }

        const MAX_QUEUE_SIZE: usize = 500;
        let mut queue = self.outgoing_queue.lock().unwrap();

        if queue.len() >= MAX_QUEUE_SIZE {
            return Err("Cola de envío SCTP llena".to_string());
        }

        queue.push_back(bytes);
        self.has_pending.store(true, Ordering::Release);
        Ok(())
    }
}