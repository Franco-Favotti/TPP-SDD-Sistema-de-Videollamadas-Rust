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
    pub dtls_tx: Option<tokio::sync::mpsc::Sender<Vec<u8>>>,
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

        let (dtls_tx, dtls_rx) = tokio::sync::mpsc::channel(100);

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

                    let std_socket = socket.try_clone().expect("No se pudo clonar el socket");
                    std_socket
                        .set_nonblocking(true)
                        .expect("No se pudo poner no bloqueante");

                    let rt =
                        tokio::runtime::Runtime::new().expect("No se pudo crear runtime Tokio");

                    rt.block_on(async move {
                        use crate::client::crypto::srtp::SrtpContext;
                        use crate::client::network::packet_conn::PacketConn;
                        use std::sync::Arc;
                        use tokio::net::UdpSocket as TokioUdpSocket;
                        use webrtc_dtls::{
                            config::{Config as DtlsConfig, ExtendedMasterSecretType},
                            conn::DTLSConn,
                        };
                        use webrtc_util::KeyingMaterialExporter;

                        let tokio_socket =
                            TokioUdpSocket::from_std(std_socket).expect("Tokio socket");
                        let tokio_socket_arc = Arc::new(tokio_socket);

                        let packet_conn =
                            PacketConn::new(tokio_socket_arc.clone(), remote_addr, dtls_rx);

                        let conn = Arc::new(packet_conn);

                        let config = DtlsConfig {
                            certificates: vec![cert_wrapper.cert.clone()],
                            extended_master_secret: ExtendedMasterSecretType::Require,
                            flight_interval: Duration::from_millis(100),
                            insecure_skip_verify: true,
                            ..Default::default()
                        };

                        let is_client = ice_agent_clone.local_sdp.ice_ufrag > remote_ufrag;
                        logger_clone.info(format!(
                            "[DTLS] Role: {}",
                            if is_client { "Client" } else { "Server" }
                        ));

                        match DTLSConn::new(conn.clone(), config, is_client, None).await {
                            Ok(dtls_conn) => {
                                logger_clone.info("[DTLS] Handshake completado".to_string());

                                let state = dtls_conn.connection_state().await;
                                let keying_material = state
                                    .export_keying_material("EXTRACTOR-dtls_srtp", &[], 60)
                                    .await;

                                match keying_material {
                                    Ok(keys) => {
                                        logger_clone.info(format!(
                                            "[DTLS] SRTP keys extraídas correctamente ({} bytes)",
                                            keys.len()
                                        ));

                                        if keys.len() == 60 {
                                            let client_key = keys[0..16].to_vec();
                                            let server_key = keys[16..32].to_vec();
                                            let client_salt = keys[32..46].to_vec();
                                            let server_salt = keys[46..60].to_vec();

                                            let (local_key, local_salt, remote_key, remote_salt) =
                                                if is_client {
                                                    (
                                                        client_key,
                                                        client_salt,
                                                        server_key,
                                                        server_salt,
                                                    )
                                                } else {
                                                    (
                                                        server_key,
                                                        server_salt,
                                                        client_key,
                                                        client_salt,
                                                    )
                                                };

                                            let context = SrtpContext::new(
                                                local_key,
                                                local_salt,
                                                remote_key,
                                                remote_salt,
                                                logger_clone.clone(),
                                            );

                                            let mut ctx_lock = srtp_context_clone.lock().unwrap();
                                            *ctx_lock = Some(context);
                                            logger_clone.info(
                                                "[DTLS] Contexto SRTP guardado en PeerInfo"
                                                    .to_string(),
                                            );
                                        } else {
                                            logger_clone.error(format!(
                                                "[DTLS] Longitud de llaves inesperada: {}",
                                                keys.len()
                                            ));
                                        }
                                    }
                                    Err(e) => {
                                        logger_clone.error(format!(
                                            "[DTLS] Error extrayendo SRTP keys: {:?}",
                                            e
                                        ));
                                    }
                                }
                            }
                            Err(e) => {
                                logger_clone.error(format!("[DTLS] Falló el handshake: {:?}", e));
                            }
                        }
                    });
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
                peer.remote_stats.entry(ssrc).or_insert_with(|| RemoteRtcpStats {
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
