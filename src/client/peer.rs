use std::{
    collections::HashMap,
    net::{SocketAddr, UdpSocket},
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};

use crate::client::{camera::SharedFrame, sdp::Sdp};
use crate::errors::Error;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PeerId(pub String);

#[derive(Debug, Clone)]
pub struct PeerInfo {
    pub id: PeerId,
    pub remote_addr: SocketAddr,
    pub ice_ufrag: String,
    pub last_seen: Instant,
    pub is_active: bool,
}

#[derive(Debug)]
pub struct VP8FrameBuffer {
    pub data: Vec<u8>,
    pub timestamp: u32,
    pub started: bool,
    pub received_time: Instant,
}

#[derive(Debug)]
pub struct PeerState {
    pub local_sdp: Sdp,
    pub peers: HashMap<PeerId, PeerInfo>,
    pub peers_frames: HashMap<PeerId, SharedFrame>,
    pub peers_decoder: HashMap<PeerId, vpx_rs::Decoder>,
    pub peers_vp8_buffers: HashMap<PeerId, VP8FrameBuffer>,
    pub peers_rtp_frames: HashMap<PeerId, HashMap<u32, VP8FrameBuffer>>
}

impl PeerState {
    pub fn new(local_sdp: Sdp) -> Self {
        PeerState {
            local_sdp,
            peers: HashMap::new(),
            peers_frames: HashMap::new(),
            peers_decoder: HashMap::new(),
            peers_vp8_buffers: HashMap::new(),
            peers_rtp_frames: HashMap::new(),
        }
    }

    pub fn add_peer(&mut self, remote_sdp: &Sdp) -> Result<PeerId, Error> {
        let peer_id = PeerId(remote_sdp.ice_ufrag.clone());

        let remote_addr = remote_sdp
            .get_candidate_addr()
            .ok_or(Error::NoRemoteCandidate)?;

        let peer_info = PeerInfo {
            id: peer_id.clone(),
            remote_addr,
            ice_ufrag: remote_sdp.ice_ufrag.clone(),
            last_seen: Instant::now(),
            is_active: false,
        };

        self.peers.insert(peer_id.clone(), peer_info);
        println!(
            "[Peer] Agregado peer '{}' en {}",
            remote_sdp.ice_ufrag, remote_addr
        );

        self.peers_frames.insert(
            peer_id.clone(),
            Arc::new((Mutex::new(None), Condvar::new())),
        );

        match vpx_rs::Decoder::new(vpx_rs::DecoderConfig::new(
            vpx_rs::dec::CodecId::VP8,
            crate::client::camera::WIDTH,
            crate::client::camera::HEIGHT,
        )) {
            Ok(decoder) => {
                self.peers_decoder.insert(peer_id.clone(), decoder);
            }
            Err(e) => {
                return Err(Error::CodecError(format!(
                    "Error creando decoder VP8 para peer '{}': {}",
                    remote_sdp.ice_ufrag, e
                )));
            }
        }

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

    pub fn get_active_peers(&self) -> Vec<&PeerInfo> {
        self.peers.values().filter(|p| p.is_active).collect()
    }

    pub fn cleanup_inactive(&mut self, timeout: Duration) -> Vec<PeerId> {
        let now = Instant::now();
        let mut removed = Vec::new();

        self.peers.retain(|id, peer| {
            if peer.is_active && now.duration_since(peer.last_seen) > timeout {
                println!("[Peer] Timeout para peer '{}'", peer.ice_ufrag);
                removed.push(id.clone());
                false
            } else {
                true
            }
        });

        removed
    }

    pub fn cleanup_stale_frames(&mut self, timeout: Duration) {
        let now = Instant::now();

        for peer_id in self.peers.keys() {
            if let Some(peer_frames) = self.peers_rtp_frames.get_mut(peer_id) {
                peer_frames.retain(|&ts, buffer| {
                    if now.duration_since(buffer.received_time) > timeout {
                        eprintln!(
                            "[Jitter Buffer] Frame {} (Peer {}) descartado: Timeout ({}ms)",
                            ts,
                            peer_id.0,
                            timeout.as_millis()
                        );
                        false
                    } else {
                        true
                    }
                });
            }
        }
    }

    pub fn disconnect_all_peers_and_cleanup(&mut self, socket: &UdpSocket, ssrc: u32) {
        let active_peers: Vec<(PeerId, SocketAddr)> = self
            .peers
            .iter()
            .filter(|(_, info)| info.is_active)
            .map(|(id, info)| (id.clone(), info.remote_addr))
            .collect();

        for (peer_id, addr) in active_peers {

            // Limpieza local por peer
            self.peers.remove(&peer_id);
            self.peers_frames.remove(&peer_id);
            self.peers_decoder.remove(&peer_id);
            self.peers_vp8_buffers.remove(&peer_id);
            self.peers_rtp_frames.remove(&peer_id);
        }

        // Como medida de seguridad, también desactivar cualquier peer restante
        for (_id, p) in self.peers.iter_mut() {
            p.is_active = false;
        }
    }
}

pub type SharedPeerState = Arc<Mutex<PeerState>>;

pub fn create_peer_state(local_sdp: Sdp) -> SharedPeerState {
    Arc::new(Mutex::new(PeerState::new(local_sdp)))
}
