use std::{
    collections::{HashMap, HashSet},
    net::{SocketAddr, UdpSocket},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use crate::errors::Error;
use crate::{
    client::{
        crypto::dtls::DtlsCertificateWrapper, ice::IceAgent, rtcp::rr::RemoteRtcpStats, sdp::Sdp,
    },
    logger::Logger,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PeerId(pub String);

use crate::client::crypto::srtp::SrtpContext;

/// **Cambios principales:**
/// - `ssrc` (Option<u32>) => `ssrcs` (HashSet<u32>) para soportar múltiples SSRCs (audio + video).
/// - `remote_stats` (Option<RemoteRtcpStats>) => `remote_stats` (HashMap<u32, RemoteRtcpStats>)
///   para mantener estadísticas por SSRC.

#[derive(Debug, Clone)]
pub struct PeerInfo {
    pub id: PeerId,
    pub remote_addr: SocketAddr,
    pub ice_ufrag: String,
    pub last_seen: Instant,
    pub is_active: bool,

    /// Conjunto de SSRCs que este peer está enviando (puede ser audio y video).
    pub ssrcs: HashSet<u32>,

    pub ice_agent: Option<Arc<IceAgent>>,

    /// Estadísticas remotas por SSRC (key = SSRC).
    pub remote_stats: HashMap<u32, RemoteRtcpStats>,

    pub srtp_context: Arc<Mutex<Option<SrtpContext>>>,
    pub dtls_tx: Option<std::sync::mpsc::Sender<Vec<u8>>>,
}

#[derive(Debug)]
pub struct PeerState {
    pub local_sdp: Sdp,
    pub socket: Arc<UdpSocket>,
    pub peers: HashMap<PeerId, PeerInfo>,
    pub stun_tx: Option<std::sync::mpsc::Sender<Vec<u8>>>,
    pub last_event: Option<(String, Instant)>,
    pub dtls_cert: DtlsCertificateWrapper,
    pub logger: Logger,
}

impl PeerState {
    pub fn new(
        local_sdp: Sdp,
        socket: Arc<UdpSocket>,
        dtls_cert: DtlsCertificateWrapper,
        logger: Logger,
    ) -> Self {
        PeerState {
            local_sdp,
            socket,
            peers: HashMap::new(),
            stun_tx: None,
            last_event: None,
            dtls_cert,
            logger,
        }
    }

    pub fn add_peer(&mut self, remote_sdp: &Sdp) -> Result<PeerId, Error> {
        let peer_id = PeerId(remote_sdp.ice_ufrag.clone());

        let (stun_tx, stun_rx) = std::sync::mpsc::channel();
        self.stun_tx = Some(stun_tx);

        let socket = self.socket.clone();
        let ice_agent = Arc::new(IceAgent::new_with_socket(
            self.local_sdp.clone(),
            remote_sdp.clone(),
            true,
            socket.clone(),
            self.logger.clone(),
        )?);

        ice_agent.set_stun_response_channel(stun_rx);

        ice_agent.generate_candidate_pairs()?;

        let remote_addr = remote_sdp
            .get_candidate_addr()
            .ok_or(Error::ConnectionFailed(
                "No hay candidatos remotos".to_string(),
            ))?;

        let srtp_context = Arc::new(Mutex::new(None));
        let srtp_context_clone = srtp_context.clone();

        let (dtls_tx, dtls_rx) = std::sync::mpsc::channel();

        let peer_info = PeerInfo {
            id: peer_id.clone(),
            remote_addr,
            ice_ufrag: remote_sdp.ice_ufrag.clone(),
            last_seen: Instant::now(),
            is_active: false,
            ssrcs: HashSet::new(),
            ice_agent: Some(ice_agent.clone()),
            remote_stats: HashMap::new(),
            srtp_context,
            dtls_tx: Some(dtls_tx),
        };

        self.peers.insert(peer_id.clone(), peer_info);
        self.logger.info(format!(
            "[Peer] Agregado peer '{}' ({})",
            remote_sdp.ice_ufrag, remote_addr
        ));

        let ice_agent_clone = ice_agent.clone();
        let remote_ufrag = remote_sdp.ice_ufrag.clone();
        let cert_wrapper = self.dtls_cert.clone();
        let logger_clone = self.logger.clone();

        thread::spawn(move || {
            logger_clone.info(format!(
                "[ICE Background] Iniciando connectivity checks con '{}'",
                remote_ufrag
            ));

            match ice_agent_clone.start_connectivity_checks() {
                Ok(_) => {
                    logger_clone.info(format!("[ICE Background] Conectado con '{}'", remote_ufrag));

                    // Socket solo para ENVIAR paquetes DTLS
                    let dtls_socket = socket.try_clone().expect("No se pudo clonar el socket");

                    // Determinar rol DTLS (client/server basado en ice_ufrag)
                    let is_client = ice_agent_clone.local_sdp.ice_ufrag > remote_ufrag;
                    logger_clone.info(format!(
                        "[DTLS] Role: {}",
                        if is_client { "Client" } else { "Server" }
                    ));

                    // Configurar dimpl DTLS
                    use dimpl::{Config, Dtls, Output, SrtpProfile};

                    let config = Arc::new(Config::default());
                    let mut dtls = Dtls::new(config, cert_wrapper.cert);
                    dtls.set_active(is_client);

                    let mut out_buf = vec![0u8; 2048];
                    let mut next_timeout: Option<Instant> = None;

                    logger_clone.info("[DTLS] Iniciando handshake".to_string());

                    // dimpl requiere handle_timeout antes del primer poll_output
                    if let Err(e) = dtls.handle_timeout(Instant::now()) {
                        logger_clone.error(format!("[DTLS] Error en inicialización: {:?}", e));
                        return;
                    }

                    // Event loop Sans-IO
                    loop {
                        // 1. Poll DTLS engine para obtener output
                        loop {
                            match dtls.poll_output(&mut out_buf) {
                                Output::Packet(bytes) => {
                                    // Enviar paquete DTLS por UDP
                                    if let Err(e) = dtls_socket.send_to(bytes, remote_addr) {
                                        logger_clone
                                            .error(format!("[DTLS] Error enviando: {:?}", e));
                                        return;
                                    }
                                }
                                Output::Timeout(instant) => {
                                    next_timeout = Some(instant);
                                    break; // Salir del poll loop, esperar por I/O
                                }
                                Output::Connected => {
                                    logger_clone.info(
                                        "[DTLS] Handshake completado - Conexión establecida"
                                            .to_string(),
                                    );
                                    // No retornamos aquí para permitir:
                                    // 1. Procesar Output::KeyingMaterial (que puede venir después)
                                    // 2. Mantener la conexión viva para retransmisiones del handshake final
                                }
                                Output::PeerCert(_der) => {
                                    // Certificado del peer recibido - podríamos validar aquí
                                    logger_clone
                                        .info("[DTLS] Certificado del peer recibido".to_string());
                                }
                                Output::KeyingMaterial(km, profile) => {
                                    logger_clone.info(format!(
                                        "[DTLS] SRTP keys extraídas (profile: {:?})",
                                        profile
                                    ));

                                    // Extraer claves según el profile negociado
                                    // Layout RFC 5764: [client_key][server_key][client_salt][server_salt]
                                    let (client_key, server_key, client_salt, server_salt) =
                                        match profile {
                                            SrtpProfile::Aes128CmSha1_80 => {
                                                // Key: 16 bytes, Salt: 14 bytes (total: 60 bytes)
                                                (&km[0..16], &km[16..32], &km[32..46], &km[46..60])
                                            }
                                            SrtpProfile::AeadAes128Gcm => {
                                                // Key: 16 bytes, Salt: 12 bytes (total: 56 bytes)
                                                (&km[0..16], &km[16..32], &km[32..44], &km[44..56])
                                            }
                                            SrtpProfile::AeadAes256Gcm => {
                                                // Key: 32 bytes, Salt: 12 bytes (total: 88 bytes)
                                                (&km[0..32], &km[32..64], &km[64..76], &km[76..88])
                                            }
                                        };

                                    // Extraer claves SRTP según rol
                                    let (local_key, local_salt, remote_key, remote_salt) =
                                        if is_client {
                                            (
                                                client_key.to_vec(),
                                                client_salt.to_vec(),
                                                server_key.to_vec(),
                                                server_salt.to_vec(),
                                            )
                                        } else {
                                            (
                                                server_key.to_vec(),
                                                server_salt.to_vec(),
                                                client_key.to_vec(),
                                                client_salt.to_vec(),
                                            )
                                        };

                                    logger_clone.info(format!(
                                        "[DTLS] Claves: local_key={} bytes, remote_key={} bytes",
                                        local_key.len(),
                                        remote_key.len()
                                    ));

                                    // Crear contexto SRTP
                                    let context = SrtpContext::new(
                                        local_key,
                                        local_salt,
                                        remote_key,
                                        remote_salt,
                                        logger_clone.clone(),
                                    );

                                    // Guardar en el peer
                                    let mut ctx_lock = srtp_context_clone.lock().unwrap();
                                    *ctx_lock = Some(context);
                                    logger_clone.info(
                                        "[DTLS] Contexto SRTP guardado en PeerInfo".to_string(),
                                    );
                                    // Continuar - el handshake aún no está completo hasta Output::Connected
                                }
                                Output::ApplicationData(_data) => {
                                    // WebRTC normalmente no usa DTLS application data
                                    logger_clone.info(
                                        "[DTLS] Application data recibido (inesperado)".to_string(),
                                    );
                                }
                            }
                        }

                        // 2. Recibir paquetes DTLS del canal (enviados por router)
                        // Calcular timeout para recv
                        let now = Instant::now();
                        let timeout_duration = if let Some(timeout_instant) = next_timeout {
                            if timeout_instant > now {
                                timeout_instant - now
                            } else {
                                Duration::from_millis(0) // Ya expiró, no esperar
                            }
                        } else {
                            Duration::from_millis(100) // Default poll
                        };

                        match dtls_rx.recv_timeout(timeout_duration) {
                            Ok(packet) => {
                                // Alimentar paquete DTLS al motor
                                if let Err(e) = dtls.handle_packet(&packet) {
                                    logger_clone
                                        .error(format!("[DTLS] Error procesando paquete: {:?}", e));
                                    // No retornar - continuar intentando handshake
                                }
                            }
                            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                                // Timeout en recv - verificar si necesitamos manejar timeout de DTLS
                                let now = Instant::now();
                                if let Some(timeout_instant) = next_timeout {
                                    if now >= timeout_instant {
                                        if let Err(e) = dtls.handle_timeout(now) {
                                            logger_clone
                                                .error(format!("[DTLS] Error en timeout: {:?}", e));
                                            return;
                                        }
                                        // next_timeout will be updated in next poll_output cycle
                                    }
                                }
                            }
                            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                                logger_clone
                                    .error("[DTLS] Canal desconectado, finalizando".to_string());
                                return;
                            }
                        }
                    }
                }

                Err(e) => {
                    logger_clone.error(format!(
                        "[ICE Background] Falló conexión con '{}': {}",
                        remote_ufrag, e
                    ));
                }
            }
        });

        Ok(peer_id)
    }

    pub fn mark_active(&mut self, peer_id: &PeerId) {
        if let Some(peer) = self.peers.get_mut(peer_id) {
            peer.is_active = true;
            peer.last_seen = Instant::now();
        }
    }

    pub fn update_last_seen(&mut self, peer_id: &PeerId) {
        if let Some(peer) = self.peers.get_mut(peer_id) {
            peer.last_seen = Instant::now();
        }
    }

    pub fn get_peer(&self, peer_id: &PeerId) -> Option<&PeerInfo> {
        self.peers.get(peer_id)
    }

    pub fn get_peer_by_addr(&self, addr: &SocketAddr) -> Option<&PeerInfo> {
        self.peers.values().find(|p| p.remote_addr == *addr)
    }

    pub fn get_peer_by_addr_mut(&mut self, addr: &SocketAddr) -> Option<&mut PeerInfo> {
        self.peers.values_mut().find(|p| p.remote_addr == *addr)
    }

    /// Busca un peer que tenga registrado el SSRC especificado.
    pub fn get_peer_by_ssrc(&self, ssrc: u32) -> Option<&PeerInfo> {
        self.peers.values().find(|p| p.ssrcs.contains(&ssrc))
    }

    /// Añade un SSRC al peer identificado por `peer_id`.
    /// Si el SSRC no existía, inicializa una entrada vacía de RemoteRtcpStats para ese SSRC.
    pub fn set_peer_ssrc(&mut self, peer_id: &PeerId, ssrc: u32) {
        if let Some(peer) = self.peers.get_mut(peer_id) {
            if peer.ssrcs.insert(ssrc) {
                // solo si fue insertado nuevo: inicializamos stats vacías para ese ssrc
                peer.remote_stats
                    .entry(ssrc)
                    .or_insert_with(|| RemoteRtcpStats {
                        base_seq: 0,
                        highest_seq: 0,
                        packets_received: 0,
                        cumulative_lost: 0,
                        jitter: 0,
                        transit: 0,
                        last_sr_ntp: 0,
                        last_sr_arrival: Instant::now(),
                        clock_rate: 90_000, // por defecto video (puedes ajustar luego si es audio)
                        first_arrival: Instant::now(),
                        first_rtp_timestamp: 0,
                    });
            }
        }
    }

    /// Obtiene mutable reference a las RemoteRtcpStats para un ssrc dado, si existe.
    pub fn get_remote_stats_mut(&mut self, ssrc: u32) -> Option<&mut RemoteRtcpStats> {
        // buscamos el peer que tenga ese ssrc
        if let Some(peer) = self.peers.values_mut().find(|p| p.ssrcs.contains(&ssrc)) {
            return peer.remote_stats.get_mut(&ssrc);
        }
        None
    }

    /// Obtiene referencia a RemoteRtcpStats para un ssrc dado, si existe.
    pub fn get_remote_stats(&self, ssrc: u32) -> Option<&RemoteRtcpStats> {
        if let Some(peer) = self.peers.values().find(|p| p.ssrcs.contains(&ssrc)) {
            return peer.remote_stats.get(&ssrc);
        }
        None
    }

    pub fn get_active_peers(&self) -> Vec<&PeerInfo> {
        self.peers.values().filter(|p| p.is_active).collect()
    }

    pub fn cleanup_inactive(&mut self, timeout: Duration) -> Vec<PeerId> {
        let now = Instant::now();
        let mut removed = Vec::new();

        self.peers.retain(|id, peer| {
            if peer.is_active && now.duration_since(peer.last_seen) > timeout {
                self.logger
                    .info(format!("[Peer] Timeout para peer '{}'", peer.ice_ufrag));
                removed.push(id.clone());
                false
            } else {
                true
            }
        });

        removed
    }

    pub fn remove_peer(&mut self, id: &PeerId) {
        if self.peers.remove(id).is_some() {
            self.logger.info(format!(
                "[PeerState] Peer '{}' eliminado correctamente",
                id.0
            ));
        } else {
            self.logger.info(format!(
                "[PeerState] Intento de eliminar peer inexistente: {}",
                id.0
            ));
        }
    }

    pub fn disconnect_from_all_peers(&mut self) {
        self.logger
            .info("[Peer] Desconectando todos los peers...".to_string());
        self.peers.clear();
    }
}

pub type SharedPeerState = Arc<Mutex<PeerState>>;

pub fn create_peer_state(
    local_sdp: Sdp,
    socket: Arc<UdpSocket>,
    dlts_cert: DtlsCertificateWrapper,
    logger: Logger,
) -> SharedPeerState {
    Arc::new(Mutex::new(PeerState::new(
        local_sdp, socket, dlts_cert, logger,
    )))
}

// #[cfg(test)]
// mod peer_tests {
//     use super::*;
//     use std::{
//         net::{SocketAddr, UdpSocket},
//         sync::Arc,
//         thread,
//         time::Duration,
//     };

//     fn create_test_socket() -> Arc<UdpSocket> {
//         Arc::new(UdpSocket::bind("127.0.0.1:0").expect("No se pudo crear socket de prueba"))
//     }

//     fn create_test_sdp(ufrag: &str, port: u16) -> Sdp {
//         let direcc_ip = "127.0.0.1".parse().unwrap();
//         Sdp::generate(direcc_ip, port, ufrag)
//     }

//     fn create_test_local_sdp() -> Sdp {
//         create_test_sdp("local_user", 5000)
//     }

//     #[test]
//     ///Verifica que un PeerId se crea correctamente y almacena su valor como String
//     fn test_peer_id_creation() {
//         let peer_id = PeerId("test_peer".to_string());
//         assert_eq!(peer_id.0, "test_peer");
//     }

//     #[test]
//     ///Verifica que la igualdad de PeerId funciona y que IDs distintos no son iguales
//     fn test_peer_id_equality() {
//         let peer1 = PeerId("peer1".to_string());
//         let peer2 = PeerId("peer1".to_string());
//         let peer3 = PeerId("peer3".to_string());

//         assert_eq!(peer1, peer2);
//         assert_ne!(peer1, peer3);
//     }

//     #[test]
//     ///Verifica que HashSet maneja correctamente PeerIds duplicados
//     fn test_peer_id_hash() {
//         use std::collections::HashSet;

//         let mut set = HashSet::new();
//         set.insert(PeerId("peer1".to_string()));
//         set.insert(PeerId("peer2".to_string()));
//         set.insert(PeerId("peer1".to_string()));

//         assert_eq!(set.len(), 2);
//     }

//     #[test]
//     ///Verifica que los campos de PeerInfo se inicializan correctamente
//     fn test_peer_info_creation() {
//         let addr: SocketAddr = "127.0.0.1:5000".parse().unwrap();
//         let peer_info = PeerInfo {
//             id: PeerId("test".to_string()),
//             remote_addr: addr,
//             ice_ufrag: "test_ufrag".to_string(),
//             last_seen: Instant::now(),
//             is_active: false,
//             ssrc: None,
//             ice_agent: None,
//         };

//         assert_eq!(peer_info.id.0, "test");
//         assert_eq!(peer_info.remote_addr, addr);
//         assert_eq!(peer_info.ice_ufrag, "test_ufrag");
//         assert!(!peer_info.is_active);
//     }

//     #[test]
//     ///Verifica que PeerState::new inicializa todos los mapas internos vacios y mantiene el SDP local
//     fn test_peer_state_new() {
//         let local_sdp = create_test_local_sdp();
//         let socket = create_test_socket();
//         let state = PeerState::new(local_sdp.clone(), socket);

//         assert_eq!(state.local_sdp.ice_ufrag, local_sdp.ice_ufrag);
//         assert!(state.peers.is_empty());
//         assert!(state.peers_frames.is_empty());
//         assert!(state.peers_decoder.is_empty());
//         assert!(state.peers_vp8_buffers.is_empty());
//     }

//     #[test]
//     ///Verifica que al agregar un peer se inserta correctamente y devuelve un PeerId valido
//     fn test_add_peer_success() {
//         let local_sdp = create_test_local_sdp();
//         let socket = create_test_socket();
//         let mut state = PeerState::new(local_sdp, socket);

//         let remote_sdp = create_test_sdp("remote_peer", 6000);
//         let result = state.add_peer(&remote_sdp);

//         assert!(result.is_ok());
//         let peer_id = result.unwrap();
//         assert_eq!(peer_id.0, remote_sdp.ice_ufrag);
//         assert_eq!(state.peers.len(), 1);
//         assert!(state.peers.contains_key(&peer_id));
//     }

//     #[test]
//     ///Verifica que al agregar un peer se crea un frame buffer (SharedFrame) para ese peer
//     fn test_add_peer_creates_frame_buffer() {
//         let local_sdp = create_test_local_sdp();
//         let socket = create_test_socket();
//         let mut state = PeerState::new(local_sdp, socket);

//         let remote_sdp = create_test_sdp("peer_with_frame", 7000);
//         let peer_id = state.add_peer(&remote_sdp).unwrap();

//         assert!(state.peers_frames.contains_key(&peer_id));
//     }

//     #[test]
//     ///Verifica que al agregar un peer se crea un decoder VP8 para ese peer
//     fn test_add_peer_creates_decoder() {
//         let local_sdp = create_test_local_sdp();
//         let socket = create_test_socket();
//         let mut state = PeerState::new(local_sdp, socket);

//         let remote_sdp = create_test_sdp("peer_with_decoder", 8000);
//         let peer_id = state.add_peer(&remote_sdp).unwrap();

//         assert!(state.peers_decoder.contains_key(&peer_id));
//     }

//     #[test]
//     ///Verifica que se pueden agregar multiples peers y se almacenan de forma independiente
//     fn test_add_multiple_peers() {
//         let local_sdp = create_test_local_sdp();
//         let socket = create_test_socket();
//         let mut state = PeerState::new(local_sdp, socket);

//         let peer1_sdp = create_test_sdp("peer1", 6000);
//         let peer2_sdp = create_test_sdp("peer2", 7000);
//         let peer3_sdp = create_test_sdp("peer3", 8000);

//         let peer1_id = state.add_peer(&peer1_sdp).unwrap();
//         let peer2_id = state.add_peer(&peer2_sdp).unwrap();
//         let peer3_id = state.add_peer(&peer3_sdp).unwrap();

//         assert_eq!(state.peers.len(), 3);
//         assert_ne!(peer1_id, peer2_id);
//         assert_ne!(peer2_id, peer3_id);
//     }

//     #[test]
//     ///Verifica que un peer puede marcarse como activo y su estado se actualiza correctamente
//     fn test_mark_active() {
//         let local_sdp = create_test_local_sdp();
//         let socket = create_test_socket();
//         let mut state = PeerState::new(local_sdp, socket);

//         let remote_sdp = create_test_sdp("inactive_peer", 9000);
//         let peer_id = state.add_peer(&remote_sdp).unwrap();

//         assert!(!state.peers.get(&peer_id).unwrap().is_active);

//         state.mark_active(&peer_id);
//         assert!(state.peers.get(&peer_id).unwrap().is_active);
//     }

//     #[test]
//     ///Verifica que marcar un peer como activo actualiza tambien su timestamp last_seen
//     fn test_mark_active_updates_last_seen() {
//         let local_sdp = create_test_local_sdp();
//         let socket = create_test_socket();
//         let mut state = PeerState::new(local_sdp, socket);

//         let remote_sdp = create_test_sdp("timing_peer", 10000);
//         let peer_id = state.add_peer(&remote_sdp).unwrap();

//         let initial_time = state.peers.get(&peer_id).unwrap().last_seen;

//         thread::sleep(Duration::from_millis(10));
//         state.mark_active(&peer_id);

//         let updated_time = state.peers.get(&peer_id).unwrap().last_seen;
//         assert!(updated_time > initial_time);
//     }

//     #[test]
//     ///Verifica que actualizar last_seen manualmente modifica el timestamp del peer
//     fn test_update_last_seen() {
//         let local_sdp = create_test_local_sdp();
//         let socket = create_test_socket();
//         let mut state = PeerState::new(local_sdp, socket);

//         let remote_sdp = create_test_sdp("seen_peer", 11000);
//         let peer_id = state.add_peer(&remote_sdp).unwrap();

//         let initial_time = state.peers.get(&peer_id).unwrap().last_seen;

//         thread::sleep(Duration::from_millis(10));
//         state.update_last_seen(&peer_id);

//         let updated_time = state.peers.get(&peer_id).unwrap().last_seen;
//         assert!(updated_time > initial_time);
//     }
// }
