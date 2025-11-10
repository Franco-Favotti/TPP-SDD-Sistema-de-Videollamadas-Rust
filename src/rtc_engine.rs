use crate::client::{
    camera::{CameraController, RgbFrame},
    connection::Connection,
    network::NetworkPacket,
    peer::PeerState,
    rtcp::RtcpPacket,
    rtp::RtpPacket,
    threads::{
        camera_thread, packet_router_thread, rtcp_handler_thread, rtp_handler_thread,
        rtp_packetizer_thread, rtp_sender_thread, socket_reader_thread, stun_handler_thread,
        vp8_decoder_thread, vp8_thread,
    },
};
use std::{
    collections::HashMap,
    io,
    net::SocketAddr,
    sync::{
        Arc, Mutex,
        atomic::AtomicBool,
        mpsc::{self, Receiver, Sender, SyncSender},
    },
};

pub enum EngineEvent {
    Bye(u32),
}

pub struct Receivers {
    pub rgb_rx_vp8: Receiver<RgbFrame>,
    pub vp8_rx: Receiver<Vec<u8>>,
    pub rtp_batch_rx: Receiver<Vec<RtpPacket>>,
    pub sender_rx: Receiver<(SocketAddr, NetworkPacket)>,
}

pub struct RtcEngine {
    pub connection: Arc<Connection>,
    pub camera_control: Arc<CameraController>,
    pub running: Arc<AtomicBool>,
    pub peer_state: Arc<Mutex<PeerState>>,

    // --- Channels principales ---
    rgb_tx_to_vp8: SyncSender<RgbFrame>,
    vp8_tx: Sender<Vec<u8>>,
    rtp_batch_tx: Sender<Vec<RtpPacket>>,
    sender_tx: Sender<(SocketAddr, NetworkPacket)>,
    event_tx: Sender<EngineEvent>,

    // --- Media ---
    decoders: Arc<Mutex<HashMap<u32, vpx_rs::Decoder>>>,

    // --- Canales UI (local + remotos) ---
    rgb_senders: Arc<Mutex<HashMap<Option<u32>, SyncSender<RgbFrame>>>>,
    rgb_receivers: Arc<Mutex<HashMap<Option<u32>, Receiver<RgbFrame>>>>,
}

impl RtcEngine {
    pub fn new(
        connection: Arc<Connection>,
        camera_control: Arc<CameraController>,
        running: Arc<AtomicBool>,
        peer_state: Arc<Mutex<PeerState>>,
    ) -> (
        Self,
        Receivers,
        Arc<Mutex<HashMap<Option<u32>, Receiver<RgbFrame>>>>,
        Receiver<EngineEvent>,
    ) {
        let (rgb_tx_to_vp8, rgb_rx_vp8) = mpsc::sync_channel(3);
        let (vp8_tx, vp8_rx) = mpsc::channel();
        let (rtp_batch_tx, rtp_batch_rx) = mpsc::channel();
        let (sender_tx, sender_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();

        // Mapa compartido de canales UI
        let rgb_senders: Arc<Mutex<HashMap<Option<u32>, SyncSender<RgbFrame>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let rgb_receivers: Arc<Mutex<HashMap<Option<u32>, Receiver<RgbFrame>>>> =
            Arc::new(Mutex::new(HashMap::new()));

        // Canal local (cámara)
        let (tx_local, rx_local) = mpsc::sync_channel(3);
        rgb_senders.lock().unwrap().insert(None, tx_local);
        rgb_receivers.lock().unwrap().insert(None, rx_local);

        let engine = Self {
            connection,
            camera_control,
            running,
            peer_state,
            rgb_tx_to_vp8,
            vp8_tx,
            rtp_batch_tx,
            sender_tx,
            event_tx,
            decoders: Arc::new(Mutex::new(HashMap::new())),
            rgb_senders: rgb_senders.clone(),
            rgb_receivers: rgb_receivers.clone(),
        };

        let receivers = Receivers {
            rgb_rx_vp8,
            vp8_rx,
            rtp_batch_rx,
            sender_rx,
        };

        (engine, receivers, rgb_receivers, event_rx)
    }

    pub fn start_camera(&self) {
        if let Some(tx_ui) = self.rgb_senders.lock().unwrap().get(&None).cloned() {
            let tx_to_vp8 = self.rgb_tx_to_vp8.clone();
            let camera = self.camera_control.clone();
            let ssrc = self.connection.rtp_session.ssrc();

            camera_thread(camera, tx_to_vp8, tx_ui, ssrc);
        }
    }

    pub fn send_bye(&self) {
        // Obtener todos los peers activos
        let peers = {
            let state = self.peer_state.lock().unwrap();
            state
                .get_active_peers()
                .into_iter()
                .cloned()
                .collect::<Vec<_>>()
        };

        // Crear el paquete RTCP BYE
        let bye_packet = RtcpPacket::new_bye(
            self.connection.rtp_session.ssrc(),
            Some("End call".to_string()),
        );

        // Enviar a todos los peers
        for peer in peers {
            let _ = self
                .sender_tx
                .send((peer.remote_addr, NetworkPacket::Rtcp(bye_packet.clone())));
            println!("[RTCP] Enviando Bye a: {:?}", peer.remote_addr);

            if let Some(ssrc) = peer.ssrc {
                println!("[EVENT] Enviando evento BYE para SSRC {}", ssrc);
                let _ = self.event_tx.send(EngineEvent::Bye(ssrc));
            }
        }

        self.peer_state.lock().unwrap().peers.clear();
    }

    pub fn spawn_threads(&self, receivers: Receivers) {
        let running = self.running.clone();
        let socket = self.connection.socket.clone();
        let peer_state = self.peer_state.clone();
        let decoders = self.decoders.clone();

        // --------- threads de envio ----------

        // Thread que se encarga de codificar a vp8
        {
            let tx = self.vp8_tx.clone();
            std::thread::spawn(move || vp8_thread(receivers.rgb_rx_vp8, tx));
        }

        // Thread que se encarga de crear los paquetes RTP
        {
            let tx = self.rtp_batch_tx.clone();
            let rtp_session_clone = self.connection.rtp_session.clone();
            std::thread::spawn(move || {
                rtp_packetizer_thread(receivers.vp8_rx, tx, rtp_session_clone)
            });
        }

        // Decide a quien enviar los paquetes RTP, y eso se pasa al thread Sender
        {
            let rtp_rx = receivers.rtp_batch_rx;
            let sender_tx = self.sender_tx.clone();
            let peer_state = peer_state.clone(); // usa el clon

            std::thread::spawn(move || {
                for batch in rtp_rx {
                    let peers: Vec<_> = {
                        let state = peer_state.lock().unwrap();
                        state.get_active_peers().into_iter().cloned().collect()
                    };

                    for peer in peers {
                        for pkt in &batch {
                            let _ =
                                sender_tx.send((peer.remote_addr, NetworkPacket::Rtp(pkt.clone())));
                        }
                    }
                }
            });
        }

        // Thread que se encarga de mandar paquetes RTP/RTCP por el socket
        {
            let socket = socket.clone();
            std::thread::spawn(move || rtp_sender_thread(receivers.sender_rx, socket));
        }

        // --------- threads de recepción ----------
        let (route_tx, route_rx) = mpsc::channel();
        let (rtp_tx, rtp_rx) = mpsc::channel();
        let (rtcp_tx, rtcp_rx) = mpsc::channel();
        let (stun_tx, stun_rx) = mpsc::channel();
        let (frame_tx, frame_rx) = mpsc::sync_channel(3);

        {
            let running = running.clone();
            let socket = socket.clone();
            std::thread::spawn(move || socket_reader_thread(running, socket, route_tx));
        }

        {
            std::thread::spawn(move || packet_router_thread(route_rx, rtp_tx, rtcp_tx, stun_tx));
        }

        {
            let socket = socket.clone();
            let peer_state = peer_state.clone();
            std::thread::spawn(move || stun_handler_thread(stun_rx, socket, peer_state));
        }

        {
            let peer_state = self.peer_state.clone();
            let rgb_senders = self.rgb_senders.clone();
            let rgb_receivers = self.rgb_receivers.clone();
            std::thread::spawn(move || rtp_handler_thread(rtp_rx, frame_tx, peer_state, rgb_senders, rgb_receivers));
        }

        {
            let peer_state = self.peer_state.clone();
            let decoders = self.decoders.clone();
            let event_tx = self.event_tx.clone();
            std::thread::spawn(move || {
                rtcp_handler_thread(rtcp_rx, peer_state, decoders, event_tx)
            });
        }

        {
            let decoders = decoders.clone();
            let rgb_senders = self.rgb_senders.clone();
            std::thread::spawn(move || vp8_decoder_thread(frame_rx, decoders, rgb_senders));
        }

        {
            let peer_state = self.peer_state.clone();
            std::thread::spawn(move || {
                loop {
                    let mut line = String::new();

                    if io::stdin().read_line(&mut line).unwrap() == 0 {
                        break;
                    }

                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }

                    if trimmed == "/list" {
                        let state = peer_state.lock().unwrap();
                        if state.peers.is_empty() {
                            println!("No hay peers activos");
                        } else {
                            for peer in state.peers.values() {
                                let status = if peer.is_active {
                                    "ACTIVO"
                                } else {
                                    "Inactivo (intentando reconectar...)"
                                };
                                println!(
                                    "  {} - {} ({})",
                                    status, peer.ice_ufrag, peer.remote_addr
                                );
                            }
                        }
                    }
                }
            });
        }
    }
}
