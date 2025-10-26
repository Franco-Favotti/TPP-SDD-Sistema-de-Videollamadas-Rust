use vpx_rs::{Encoder, EncoderConfig, RateControl, Timebase};

use crate::client::{
    camera::{self, CameraController, HEIGHT, SharedFrame, WIDTH, decode_vp8, encode_frame},
    commands::broadcast_frame,
    peer::{PeerState, SharedPeerState, VP8FrameBuffer},
    rtp::{RtpPacket, RtpSession},
    stun::create_binding_request,
};
use std::{
    io::{self, Write},
    net::UdpSocket,
    num::NonZero,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, RecvTimeoutError, Sender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

//use image::{self};

fn activate_peer(state: &mut PeerState, addr: &std::net::SocketAddr) {
    if let Some(peer) = state.get_peer_by_addr(addr) {
        let peer_id = peer.id.clone();
        let was_active = peer.is_active;
        let ice_ufrag = peer.ice_ufrag.clone();

        state.mark_active(&peer_id);

        if !was_active {
            println!(
                "\n[ICE] Conexión establecida con '{}' ({})",
                ice_ufrag, addr
            );
            print!("> ");
            let _ = io::stdout().flush();
        }
    }
}

pub fn start_receiver_thread(
    socket: Arc<UdpSocket>,
    peer_state: SharedPeerState,
    running: Arc<AtomicBool>,
    msg_tx: Sender<(std::net::SocketAddr, String)>,
) -> JoinHandle<()> {
    thread::spawn(move || {
        let mut buffer = [0u8; 2048];

        while running.load(Ordering::SeqCst) {
            match socket.recv_from(&mut buffer) {
                Ok((size, addr)) => {
                    // STUN Binding Request - responder automáticamente
                    if size >= 20 && buffer[0] == 0x00 && buffer[1] == 0x01 {
                        let mut response = Vec::new();
                        response.extend_from_slice(&[0x01, 0x01]);
                        response.extend_from_slice(&[0x00, 0x00]);
                        response.extend_from_slice(&buffer[4..20]);

                        if socket.send_to(&response, addr).is_ok()
                            && let Ok(mut state) = peer_state.lock()
                        {
                            activate_peer(&mut state, &addr)
                        }
                        continue;
                    }

                    // STUN Response
                    if size >= 20
                        && buffer[0] == 0x01
                        && buffer[1] == 0x01
                        && let Ok(mut state) = peer_state.lock()
                    {
                        activate_peer(&mut state, &addr);
                        continue;
                    }

                    // Keepalive
                    if size == 9
                        && &buffer[..9] == b"KEEPALIVE"
                        && let Ok(mut state) = peer_state.lock()
                        && let Some(peer) = state.get_peer_by_addr(&addr)
                    {
                        let peer_id = peer.id.clone();
                        state.update_last_seen(&peer_id);
                        continue;
                    }

                    // Si el paquete es RTP
                    if RtpPacket::is_rtp(&buffer[..size]) {
                        println!("[DEBUG] Paquete RTP detectado, tamaño: {}", size);

                        if let Ok(rtp_packet) = RtpPacket::from_bytes(&buffer[..size]) {
                            println!(
                                "[DEBUG] RTP parseado - timestamp: {}, marker: {}, payload size: {}",
                                rtp_packet.header.timestamp,
                                rtp_packet.header.marker,
                                rtp_packet.payload.len()
                            );

                            if let Ok(mut state) = peer_state.lock() {
                                if let Some(peer) = state.get_peer_by_addr(&addr) {
                                    let peer_id = peer.id.clone();
                                    println!("[DEBUG] Peer encontrado: {}", peer_id.0);
                                    state.update_last_seen(&peer_id);

                                    let should_decode = {
                                        let vp8_buffer = state
                                            .peers_vp8_buffers
                                            .entry(peer_id.clone())
                                            .or_insert(VP8FrameBuffer {
                                                data: Vec::new(),
                                                timestamp: 0,
                                                started: false,
                                            });

                                        if rtp_packet.header.timestamp != vp8_buffer.timestamp {
                                            println!(
                                                "[DEBUG] Nuevo frame detectado - timestamp: {} -> {}",
                                                vp8_buffer.timestamp, rtp_packet.header.timestamp
                                            );
                                            vp8_buffer.data.clear();
                                            vp8_buffer.timestamp = rtp_packet.header.timestamp;
                                            vp8_buffer.started = true;
                                        }

                                        if vp8_buffer.started {
                                            vp8_buffer.data.extend_from_slice(&rtp_packet.payload);
                                            println!(
                                                "[DEBUG] Buffer acumulado: {} bytes",
                                                vp8_buffer.data.len()
                                            );
                                        }

                                        rtp_packet.header.marker
                                    };

                                    if should_decode {
                                        println!(
                                            "[DEBUG] Marker bit TRUE - intentando decodificar"
                                        );

                                        let vp8_data = state
                                            .peers_vp8_buffers
                                            .get(&peer_id)
                                            .map(|buf| buf.data.clone())
                                            .unwrap_or_default();

                                        println!(
                                            "[DEBUG] Datos VP8 a decodificar: {} bytes",
                                            vp8_data.len()
                                        );

                                        if let Some(decoder) = state.peers_decoder.get_mut(&peer_id)
                                        {
                                            println!(
                                                "[DEBUG] Decoder encontrado, decodificando..."
                                            );
                                            match decode_vp8(decoder, &vp8_data) {
                                                Ok(rgb) => {
                                                    println!(
                                                        "[DEBUG] Frame decodificado exitosamente: {}x{}",
                                                        rgb.width(),
                                                        rgb.height()
                                                    );
                                                    if let Some(shared_frame) =
                                                        state.peers_frames.get(&peer_id)
                                                    {
                                                        let (lock, cvar) = &**shared_frame;
                                                        if let Ok(mut frame_lock) = lock.lock() {
                                                            *frame_lock = Some(rgb);
                                                            cvar.notify_all();
                                                            println!(
                                                                "[DEBUG] Frame actualizado y notificado"
                                                            );
                                                        }
                                                    }
                                                }
                                                Err(e) => {
                                                    eprintln!(
                                                        "[RTP] Error decodificando VP8 del peer '{}': {:?}",
                                                        peer_id.0, e
                                                    );
                                                }
                                            }
                                        } else {
                                            println!(
                                                "[DEBUG] ERROR: No se encontró decoder para peer"
                                            );
                                        }

                                        if let Some(vp8_buffer) =
                                            state.peers_vp8_buffers.get_mut(&peer_id)
                                        {
                                            vp8_buffer.data.clear();
                                            vp8_buffer.started = false;
                                            println!("[DEBUG] Buffer limpiado");
                                        }
                                    }
                                } else {
                                    println!("[DEBUG] No se encontró peer para addr: {}", addr);
                                }
                            } else {
                                println!("[DEBUG] No se pudo obtener lock de peer_state");
                            }
                        } else {
                            println!("[DEBUG] Error parseando RTP packet");
                        }
                        continue;
                    }

                    // Si no es RTP, mostrarlo como texto raw
                    if let Ok(msg) = String::from_utf8(buffer[..size].to_vec()) {
                        let _ = msg_tx.send((addr, format!("[RAW] {}", msg)));
                    }
                }

                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    continue;
                }

                Err(_) => break,
            }
        }
    })
}

pub fn start_keepalive_thread(
    socket: Arc<UdpSocket>,
    peer_state: SharedPeerState,
    running: Arc<AtomicBool>,
) -> JoinHandle<()> {
    thread::spawn(move || {
        let keepalive = b"KEEPALIVE";

        while running.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_secs(5));

            if !running.load(Ordering::SeqCst) {
                break;
            }

            if let Ok(state) = peer_state.lock() {
                for peer in state.get_active_peers() {
                    let _ = socket.send_to(keepalive, peer.remote_addr);
                }
            }
        }
    })
}

pub fn start_reconnect_thread(
    socket: Arc<UdpSocket>,
    peer_state: SharedPeerState,
    running: Arc<AtomicBool>,
) -> JoinHandle<()> {
    thread::spawn(move || {
        while running.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_secs(10));

            if !running.load(Ordering::SeqCst) {
                break;
            }

            let inactive_peers = {
                if let Ok(state) = peer_state.lock() {
                    state
                        .peers
                        .values()
                        .filter(|p| !p.is_active)
                        .map(|p| (p.id.clone(), p.remote_addr))
                        .collect::<Vec<_>>()
                } else {
                    continue;
                }
            };

            for (_peer_id, addr) in inactive_peers {
                if let Ok(binding_request) = create_binding_request() {
                    let _ = socket.send_to(&binding_request, addr);
                }
            }
        }
    })
}

pub fn start_cleanup_thread(
    peer_state: SharedPeerState,
    running: Arc<AtomicBool>,
) -> JoinHandle<()> {
    thread::spawn(move || {
        while running.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_secs(30));

            if !running.load(Ordering::SeqCst) {
                break;
            }

            if let Ok(mut state) = peer_state.lock() {
                let now = Instant::now();
                for peer in state.peers.values_mut() {
                    if peer.is_active
                        && now.duration_since(peer.last_seen) > Duration::from_secs(60)
                    {
                        peer.is_active = false;
                        println!(
                            "\n[Sistema] Peer '{}' marcado como inactivo (sin respuesta)",
                            peer.ice_ufrag
                        );
                        print!("> ");
                        let _ = io::stdout().flush();
                    }
                }
            }
        }
    })
}

pub fn start_display_thread(
    peer_state: SharedPeerState,
    running: Arc<AtomicBool>,
    msg_rx: Receiver<(std::net::SocketAddr, String)>,
) -> JoinHandle<()> {
    thread::spawn(move || {
        while running.load(Ordering::SeqCst) {
            match msg_rx.recv_timeout(Duration::from_millis(100)) {
                Ok((addr, msg)) => {
                    let peer_name = {
                        if let Ok(state) = peer_state.lock() {
                            state
                                .get_peer_by_addr(&addr)
                                .map(|p| p.ice_ufrag.clone())
                                .unwrap_or_else(|| addr.to_string())
                        } else {
                            addr.to_string()
                        }
                    };

                    print!("\r\x1B[K[{}] {}\n> ", peer_name, msg.trim_end());
                    let _ = io::stdout().flush();
                }
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    })
}

pub fn start_camera_thread(shared_frame: SharedFrame, camera_controller: Arc<CameraController>) {
    thread::spawn(move || {
        if let Err(e) = camera::start_camera(camera_controller, shared_frame) {
            eprintln!("[Camera Error] {}", e);
        }
    });
}
/*pub fn start_sender_packets_thread(
    frame: SharedFrame,
    socket: Arc<UdpSocket>,
    rtp_session: Arc<RtpSession>,
    peer_state: SharedPeerState,
    running: Arc<AtomicBool>,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let config = EncoderConfig::<u8>::new(
            vpx_rs::enc::CodecId::VP8,
            WIDTH,
            HEIGHT,
            Timebase {
                num: NonZero::new(1).unwrap(),
                den: NonZero::new(30).unwrap(),
            },
            RateControl::ConstantBitRate(8000),
        )
        .unwrap();

        let mut encoder = Encoder::new(config).unwrap();

        let (lock, condvar) = &*frame;

        while running.load(Ordering::SeqCst) {
            let mut frame_lock = lock.lock().unwrap();
            frame_lock = condvar.wait(frame_lock).unwrap();
            if let Some(frame) = frame_lock.as_ref()
                && let Ok(encoded) = encode_frame(&mut encoder, frame)
            {
                let _ = broadcast_frame(encoded, &rtp_session, &socket, &peer_state);
            }

            std::thread::sleep(Duration::from_millis(33));
        }
    })
}*/

pub fn start_sender_packets_thread(
    frame: SharedFrame,
    socket: Arc<UdpSocket>,
    rtp_session: Arc<RtpSession>,
    peer_state: SharedPeerState,
    running: Arc<AtomicBool>,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let mut config = EncoderConfig::<u8>::new(
            vpx_rs::enc::CodecId::VP8,
            WIDTH,
            HEIGHT,
            Timebase {
                num: NonZero::new(1).unwrap(),
                den: NonZero::new(30).unwrap(),
            },
            RateControl::ConstantBitRate(8000),
        )
        .unwrap();

        config.lag_in_frames = 0;
        config.kf_mode = vpx_rs::enc::KeyFrameMode::Auto {
            min_dist: 0,
            max_dist: 30,
        };

        let mut encoder = Encoder::new(config).unwrap();
        let (lock, condvar) = &*frame;

        while running.load(Ordering::SeqCst) {
            let mut frame_lock = lock.lock().unwrap();
            frame_lock = condvar.wait(frame_lock).unwrap();

            if let Some(frame) = frame_lock.as_ref()
                && let Ok(encoded) = encode_frame(&mut encoder, frame)
            {
                let _ = broadcast_frame(encoded, &rtp_session, &socket, &peer_state);
            }

            std::thread::sleep(Duration::from_millis(33));
        }
    })
}
