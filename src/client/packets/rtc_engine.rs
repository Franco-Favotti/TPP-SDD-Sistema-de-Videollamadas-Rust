use crate::client::{
    camera::{CameraController, RgbFrame}, connection::Connection, interfaz::UiEvent, packets::{network::NetworkPacket, rtcp::RtcpPacket, rtp::RtpPacket}, peer::PeerState, threads::{
        camera_thread, jitter_buffer_thread, packet_router_thread, rtcp_handler_thread, rtp_handler_thread, rtp_packetizer_thread, rtp_sender_thread, socket_reader_thread, stun_handler_thread, vp8_decoder_thread, vp8_thread
    }
};
use std::{
    collections::HashMap,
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

// Lo que expone el engine a la UI: dos receivers, local y remoto,
// envueltos en Arc<Mutex<Option<...>>> para soportar re-creación de pantallas.
pub struct UiReceivers {
    pub local_rx: Arc<Mutex<Option<Receiver<RgbFrame>>>>,
    pub remote_rx: Arc<Mutex<Option<Receiver<RgbFrame>>>>,
    pub ui_tx: Sender<UiEvent>,
}

pub struct RtcEngine {
    pub connection: Arc<Connection>,
    pub camera_control: Arc<CameraController>,
    pub running: Arc<AtomicBool>,
    pub peer_state: Arc<Mutex<PeerState>>,

    // --- Channels principales (media out) ---
    rgb_tx_to_vp8: SyncSender<RgbFrame>,
    vp8_tx: Sender<Vec<u8>>,
    rtp_batch_tx: Sender<Vec<RtpPacket>>,
    sender_tx: Sender<(SocketAddr, NetworkPacket)>,
    event_tx: Sender<EngineEvent>,

    // --- Media ---
    decoders: Arc<Mutex<HashMap<u32, vpx_rs::Decoder>>>,

    // --- UI: 1 canal local, 1 canal remoto ---
    ui_tx_local: SyncSender<RgbFrame>,
    ui_tx_remote: SyncSender<RgbFrame>,

    // --- Para saber cuál SSRC es el remoto principal ---
    remote_ssrc: Arc<Mutex<Option<u32>>>,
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
        UiReceivers,
        Receiver<EngineEvent>,
    ) {
        let (rgb_tx_to_vp8, rgb_rx_vp8) = mpsc::sync_channel(3);
        let (vp8_tx, vp8_rx) = mpsc::channel();
        let (rtp_batch_tx, rtp_batch_rx) = mpsc::channel();
        let (sender_tx, sender_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();

        // UI: local
        let (ui_tx_local, ui_rx_local_raw) = mpsc::sync_channel(3);
        // UI: remoto
        let (ui_tx_remote, ui_rx_remote_raw) = mpsc::sync_channel(3);
        let (ui_tx, ui_rx) = mpsc::channel::<UiEvent>();
        
        let ui_receivers = UiReceivers {
            local_rx: Arc::new(Mutex::new(Some(ui_rx_local_raw))),
            remote_rx: Arc::new(Mutex::new(Some(ui_rx_remote_raw))),
            ui_tx,
        };

        let running_clone = running.clone();
        let camera_controller_clone = camera_control.clone();
        let peer_state_clone = peer_state.clone();
        let socket_clone = connection.socket.clone();
        let rtp_session_clone = connection.rtp_session.clone();

        std::thread::spawn(move || {
            println!("[UI Event Thread] Iniciado");
            
            for event in ui_rx {
                match event {
                    UiEvent::StartCamera => {
                        println!("[UI Event] Encendiendo cámara");
                        camera_controller_clone.start_camera();
                    }
                    
                    UiEvent::StopCamera => {
                        println!("[UI Event] Apagando cámara");
                        camera_controller_clone.stop_camera();
                    }
                    
                    UiEvent::EndCall => {
                        println!("[UI Event] Finalizando llamada");
                        
                        // 1. Enviar paquete RTCP BYE a todos los peers activos
                        if let Ok(state) = peer_state_clone.lock() {
                            let active_peers = state.get_active_peers();
                            
                            for peer in active_peers {
                                let ssrc = rtp_session_clone.ssrc();
                                
                                // Crear paquete RTCP BYE
                                let rtcp_bye = RtcpPacket::new_bye(ssrc, Some("User ended call".to_string()));
                                let rtcp_bytes = rtcp_bye.to_bytes();
                                
                                // Enviar al peer
                                if let Err(e) = socket_clone.send_to(&rtcp_bytes, peer.remote_addr) {
                                    eprintln!("[UI Event] Error enviando BYE a {}: {}", peer.ice_ufrag, e);
                                } else {
                                    println!("[UI Event] RTCP BYE enviado a '{}'", peer.ice_ufrag);
                                }
                            }
                        }
                        
                        // 2. Apagar cámara
                        camera_controller_clone.stop_camera();
                        
                        // 3. Marcar todos los peers como inactivos
                        if let Ok(mut state) = peer_state_clone.lock() {
                            state.disconnect_from_all_peers();
                        }
                        
                        println!("[UI Event] Llamada finalizada correctamente");
                    }
                    
                    UiEvent::Addpeer => {
                        println!("[UI Event] Agregar peer (no implementado en modo GUI)");
                        // En modo GUI con servidor, esta funcionalidad la maneja
                        // la pantalla de lista de usuarios automáticamente
                        // Si necesitas agregar manualmente, implementar aquí
                    }
                }
            }
            
            println!("[UI Event Thread] Finalizado");
        });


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
            ui_tx_local,
            ui_tx_remote,
            remote_ssrc: Arc::new(Mutex::new(None)),
        };

        let receivers = Receivers {
            rgb_rx_vp8,
            vp8_rx,
            rtp_batch_rx,
            sender_rx,
        };

        (engine, receivers, ui_receivers, event_rx)
    }

    pub fn start_camera(&self) {
        let tx_ui = self.ui_tx_local.clone();
        let tx_to_vp8 = self.rgb_tx_to_vp8.clone();
        let camera = self.camera_control.clone();
        let ssrc = self.connection.rtp_session.ssrc();

        camera_thread(camera, tx_to_vp8, tx_ui, ssrc);
    }

    pub fn send_bye(&self) {
        let peers = {
            let state = self.peer_state.lock().unwrap();
            state
                .get_active_peers()
                .into_iter()
                .cloned()
                .collect::<Vec<_>>()
        };

        let bye_packet = RtcpPacket::new_bye(
            self.connection.rtp_session.ssrc(),
            Some("End call".to_string()),
        );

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
        *self.remote_ssrc.lock().unwrap() = None;
    }

    pub fn spawn_threads(&self, receivers: Receivers) {
        let running = self.running.clone();
        let socket = self.connection.socket.clone();
        let peer_state = self.peer_state.clone();
        let decoders = self.decoders.clone();
        let remote_ssrc = self.remote_ssrc.clone();
        let ui_tx_remote = self.ui_tx_remote.clone();
        let event_tx = self.event_tx.clone();

        // --------- envío ----------

        // Encode VP8
        {
            let tx = self.vp8_tx.clone();
            std::thread::spawn(move || vp8_thread(receivers.rgb_rx_vp8, tx));
        }

        // Packetizer RTP
        {
            let tx = self.rtp_batch_tx.clone();
            let rtp_session_clone = self.connection.rtp_session.clone();
            std::thread::spawn(move || {
                rtp_packetizer_thread(receivers.vp8_rx, tx, rtp_session_clone)
            });
        }

        // Routing RTP -> peers
        {
            let rtp_rx = receivers.rtp_batch_rx;
            let sender_tx = self.sender_tx.clone();
            let peer_state = peer_state.clone();

            std::thread::spawn(move || {
                for batch in rtp_rx {
                    let peers: Vec<_> = {
                        let state = peer_state.lock().unwrap();
                        state.get_active_peers().into_iter().cloned().collect()
                    };

                    for peer in peers {
                        for pkt in &batch {
                            let _ = sender_tx
                                .send((peer.remote_addr, NetworkPacket::Rtp(pkt.clone())));
                        }
                    }
                }
            });
        }

        // Sender (RTP/RTCP al socket)
        {
            let socket = socket.clone();
            std::thread::spawn(move || rtp_sender_thread(receivers.sender_rx, socket));
        }

        // --------- recepción ----------

        let (route_tx, route_rx) = mpsc::channel();
        let (rtp_tx, rtp_rx) = mpsc::channel();
        let (rtcp_tx, rtcp_rx) = mpsc::channel();
        let (stun_tx, stun_rx) = mpsc::channel();
        let (jitter_tx, jitter_rx) = mpsc::channel();
        let (frame_tx, frame_rx) = mpsc::sync_channel(3);

        // Socket -> router
        {
            let running = running.clone();
            let socket = socket.clone();
            std::thread::spawn(move || socket_reader_thread(running, socket, route_tx));
        }

        // Router -> RTP / RTCP / STUN
        {
            std::thread::spawn(move || packet_router_thread(route_rx, rtp_tx, rtcp_tx, stun_tx));
        }

        // STUN handler
        {
            let socket = socket.clone();
            let peer_state = peer_state.clone();
            std::thread::spawn(move || stun_handler_thread(stun_rx, socket, peer_state));
        }

        // RTP handler -> arma frames VP8 por SSRC
        {
            let peer_state = self.peer_state.clone();
            let remote_ssrc = remote_ssrc.clone();
            std::thread::spawn(move || {
                rtp_handler_thread(rtp_rx, jitter_tx, peer_state, remote_ssrc)
            });
        }

        // RTCP handler (Bye + eventos)
        {
            let peer_state = self.peer_state.clone();
            let decoders = decoders.clone();
            let event_tx = event_tx.clone();
            std::thread::spawn(move || {
                rtcp_handler_thread(rtcp_rx, peer_state, decoders, event_tx)
            });
        }

        // Thread del jitter buffer
        {
            let running = running.clone();
            std::thread::spawn(move || {
                jitter_buffer_thread(jitter_rx, frame_tx, running);
            });
        }

        // VP8 decoder -> solo manda al canal remoto fijo
        {
            let decoders = decoders.clone();
            let ui_tx_remote = ui_tx_remote.clone();
            let remote_ssrc = remote_ssrc.clone();
            std::thread::spawn(move || {
                vp8_decoder_thread(frame_rx, decoders, ui_tx_remote, remote_ssrc)
            });
        }

        // CLI /list
        // {
        //     let peer_state = self.peer_state.clone();
        //     std::thread::spawn(move || loop {
        //         let mut line = String::new();
        //         if io::stdin().read_line(&mut line).unwrap() == 0 {
        //             break;
        //         }
        //         let trimmed = line.trim();
        //         if trimmed.is_empty() {
        //             continue;
        //         }
        //         if trimmed == "/list" {
        //             let state = peer_state.lock().unwrap();
        //             if state.peers.is_empty() {
        //                 println!("No hay peers activos");
        //             } else {
        //                 for peer in state.peers.values() {
        //                     let status = if peer.is_active {
        //                         "ACTIVO"
        //                     } else {
        //                         "Inactivo (intentando reconectar...)"
        //                     };
        //                     println!(
        //                         "  {} - {} ({})",
        //                         status, peer.ice_ufrag, peer.remote_addr
        //                     );
        //                 }
        //             }
        //         }
        //     });
        // }
    }
}
