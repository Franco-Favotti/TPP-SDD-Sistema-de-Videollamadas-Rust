use vpx_rs::{Encoder, EncoderConfig, RateControl, Timebase};

use crate::client::{
    camera::{self, encode_frame, CameraController, SharedFrame, HEIGHT, WIDTH},
    commands::broadcast_frame,
    peer::{PeerState, SharedPeerState},
    rtp::{RtpPacket, RtpSession},
    stun::create_binding_request,
};
use std::{
    io::{self, Write},
    net::UdpSocket,
    num::NonZero,
    sync::{
        atomic::{AtomicBool, Ordering}, mpsc::{Receiver, RecvTimeoutError, Sender}, Arc
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use image::{self};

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

                    // 🔹 Si el paquete es RTP
                    if RtpPacket::is_rtp(&buffer[..size]) {
                        if let Ok(rtp_packet) = RtpPacket::from_bytes(&buffer[..size]) {
                            if let Ok(mut state) = peer_state.lock() {
                                if let Some(peer) = state.get_peer_by_addr(&addr) {
                                    let peer_id = peer.id.clone();
                                    state.update_last_seen(&peer_id);

                                    // 🔸 Intentar decodificar la imagen desde el payload
                                    if let Ok(img) = image::load_from_memory(&rtp_packet.payload) {
                                        let rgb = img.to_rgb8();

                                        // Buscar el SharedFrame correspondiente al peer
                                        if let Some(shared_frame) = state.peers_frames.get(&peer_id)
                                        {
                                            let (lock, cvar) = &**shared_frame;
                                            if let Ok(mut frame_lock) = lock.lock() {
                                                *frame_lock = Some(rgb);
                                                cvar.notify_all();
                                            }
                                        } else {
                                            eprintln!(
                                                "[RTP] No se encontró frame para peer '{}'",
                                                peer_id.0
                                            );
                                        }
                                    } else {
                                        eprintln!(
                                            "[RTP] No se pudo decodificar imagen del peer '{}'",
                                            peer_id.0
                                        );
                                    }
                                }
                            }
                        }
                        continue;
                    }

                    // 🔸 Si no es RTP, mostrarlo como texto raw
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
pub fn start_sender_packets_thread(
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
}
