use vpx_rs::{
    DecodedImageData, Decoder, DecoderConfig, Encoder, EncoderConfig, EncoderFrameFlags,
    EncodingDeadline, ImageFormat, Packet, RateControl, Timebase, YUVImageData,
};

use crate::client::{
    camera::{
        self, CameraController, HEIGHT, RgbFrame, WIDTH, decode_vp8, i420_to_rgb_vpx, rgb_to_i420,
        start_camera,
    },
    peer::{PeerState, SharedPeerState, VP8FrameBuffer},
    rtcp::{RtcpPacket, RtcpPacketType},
    rtp::{RtpPacket, RtpSession},
    stun::create_binding_request,
};
use std::{
    collections::HashMap,
    io::{self, Write},
    net::{SocketAddr, UdpSocket},
    num::NonZero,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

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

        let cleanup_handle = {
            let peer_state = peer_state.clone();
            let running = running.clone();
            thread::spawn(move || {
                while running.load(Ordering::SeqCst) {
                    thread::sleep(Duration::from_millis(100));
                    if let Ok(mut state) = peer_state.lock() {
                        state.cleanup_stale_frames(Duration::from_millis(500));
                    }
                }
            })
        };

        while running.load(Ordering::SeqCst) {
            match socket.recv_from(&mut buffer) {
                Ok((size, addr)) => {
                    // --- 1. Manejo de STUN Binding Request ---
                    if size >= 20 && buffer[0] == 0x00 && buffer[1] == 0x01 {
                        println!("[STUN] Binding request recibido desde {}", addr);

                        let mut response = Vec::new();
                        response.extend_from_slice(&[0x01, 0x01]);
                        response.extend_from_slice(&[0x00, 0x00]);
                        response.extend_from_slice(&buffer[4..20]);

                        match socket.send_to(&response, addr) {
                            Ok(bytes) => {
                                println!("[STUN] Enviada respuesta ({} bytes) a {}", bytes, addr);

                                if let Ok(mut state) = peer_state.lock() {
                                    activate_peer(&mut state, &addr);
                                }
                            }
                            Err(e) => {
                                eprintln!("[STUN] Error enviando respuesta a {}: {:?}", addr, e);
                            }
                        }

                        continue;
                    }

                    // --- 2. Manejo de STUN Binding Response ---
                    if size >= 20 && buffer[0] == 0x01 && buffer[1] == 0x01 {
                        println!("[STUN] Binding response recibido desde {}", addr);

                        // Enviar al canal del ICE agent (si existe)
                        if let Ok(state) = peer_state.lock()
                            && let Some(ref stun_tx) = state.stun_tx
                        {
                            let response_data = buffer[..size].to_vec();
                            match stun_tx.send(response_data) {
                                Ok(_) => println!("[STUN] Respuesta enviada al ICE agent"),
                                Err(_) => {
                                    // Es normal que el canal esté cerrado si ICE ya terminó
                                    println!("[STUN] ICE ya terminó, ignorando respuesta");
                                }
                            }
                        }

                        // ACTIVAR PEER cuando recibe STUN response
                        if let Ok(mut state) = peer_state.lock() {
                            activate_peer(&mut state, &addr);
                        }

                        continue;
                    }

                    // --- 3. Keepalive ---
                    if size == 9 && &buffer[..9] == b"KEEPALIVE" {
                        if let Ok(mut state) = peer_state.lock() {
                            activate_peer(&mut state, &addr);
                        }
                        continue;
                    }

                    // --- 4. RTCP ---
                    if RtcpPacket::is_rtcp(&buffer[..size]) {
                        let rtcp_packet = RtcpPacket::from_bytes(&buffer[..size]);
                        let rtcp_type = rtcp_packet.header.packet_type;
                        let ssrc = rtcp_packet.ssrc;
                        if rtcp_type == RtcpPacketType::Bye
                            && let Ok(mut state) = peer_state.lock()
                            && let Some(peer) = state.get_peer_by_ssrc(ssrc)
                        {
                            let peer_id = peer.id.clone();
                            state.remove_peer(&peer_id);
                        }
                        continue;
                    }

                    // --- 5. RTP ---
                    if RtpPacket::is_rtp(&buffer[..size]) {
                        let rtp_packet = match RtpPacket::from_bytes(&buffer[..size]) {
                            Ok(p) => p,
                            Err(_) => continue,
                        };

                        if let Ok(mut state) = peer_state.lock()
                            && let Some(peer) = state.get_peer_by_addr_mut(&addr)
                        {
                            if !peer.is_active {
                                peer.is_active = true;
                                println!("\n[RTP] Peer '{}' activado por RTP", peer.ice_ufrag);
                            }
                            peer.last_seen = Instant::now();
                        }

                        let peer_id_clone;
                        // let peer_frame_clone;
                        let mut decoder_to_use;
                        let frame_to_decode_data;
                        let should_decode;

                        {
                            let mut state = match peer_state.lock() {
                                Ok(s) => s,
                                Err(_) => continue,
                            };

                            if let Some(peer) = state.get_peer_by_addr_mut(&addr) {
                                peer.ssrc = Some(rtp_packet.header.ssrc);
                                peer_id_clone = peer.id.clone();
                                state.update_last_seen(&peer_id_clone);
                            } else {
                                continue;
                            }

                            let peer_frames = state
                                .peers_rtp_frames
                                .entry(peer_id_clone.clone())
                                .or_insert_with(HashMap::new);

                            let vp8_buffer = peer_frames
                                .entry(rtp_packet.header.timestamp)
                                .or_insert(VP8FrameBuffer {
                                    data: Vec::new(),
                                    timestamp: rtp_packet.header.timestamp,
                                    started: true,
                                    received_time: Instant::now(),
                                });

                            vp8_buffer.data.extend_from_slice(&rtp_packet.payload);

                            should_decode = rtp_packet.header.marker;

                            if should_decode {
                                frame_to_decode_data = peer_frames
                                    .remove(&rtp_packet.header.timestamp)
                                    .unwrap_or_else(|| VP8FrameBuffer {
                                        data: Vec::new(),
                                        timestamp: 0,
                                        started: false,
                                        received_time: Instant::now(),
                                    });

                                decoder_to_use = state
                                    .peers_decoder
                                    .remove(&peer_id_clone)
                                    .unwrap_or_else(|| {
                                        vpx_rs::Decoder::new(vpx_rs::DecoderConfig::new(
                                            vpx_rs::dec::CodecId::VP8,
                                            camera::WIDTH,
                                            camera::HEIGHT,
                                        ))
                                        .unwrap()
                                    });

                                // peer_frame_clone = state.peers_frames.get(&peer_id_clone).cloned();
                            } else {
                                continue;
                            }
                        }

                        if should_decode {
                            let mut rgb_frame = None;

                            match decode_vp8(&mut decoder_to_use, &frame_to_decode_data.data) {
                                Ok(rgb) => {
                                    rgb_frame = Some(rgb);
                                }
                                Err(e) => {
                                    eprintln!(
                                        "[RTP] Error decodificando VP8 del peer '{}' (TS {}): {:?}",
                                        peer_id_clone.0, frame_to_decode_data.timestamp, e
                                    );
                                }
                            }

                            // if let (Some(rgb), Some(shared_frame)) = (rgb_frame, peer_frame_clone) {
                            //     let (lock, cvar) = &*shared_frame;
                            //     if let Ok(mut frame_lock) = lock.lock() {
                            //         *frame_lock = Some(rgb);
                            //         cvar.notify_all();
                            //     }
                            // }
                        }

                        {
                            let mut state = match peer_state.lock() {
                                Ok(s) => s,
                                Err(_) => continue,
                            };

                            state.peers_decoder.insert(peer_id_clone, decoder_to_use);
                        }

                        continue;
                    }

                    // --- 6. Manejo de Mensajes Raw/Texto ---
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

        let _ = cleanup_handle.join();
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

pub fn camera_thread(
    camera_controller: Arc<CameraController>,
    rgb_tx_vp8: SyncSender<RgbFrame>,
    rgb_tx_ui: SyncSender<RgbFrame>,
    ssrc: u32,
) {
    thread::spawn(move || {
        if let Err(e) = start_camera(camera_controller, rgb_tx_vp8, rgb_tx_ui, ssrc) {
            eprintln!("[Camera Error] {}", e);
        }
    });
}

pub fn vp8_thread(rgb_rx: Receiver<RgbFrame>, vp8_tx: Sender<Vec<u8>>) {
    let fps = 30;
    let mut encoder = {
        let mut config = EncoderConfig::<u8>::new(
            vpx_rs::enc::CodecId::VP8,
            WIDTH,
            HEIGHT,
            Timebase {
                num: NonZero::new(1).unwrap(),
                den: NonZero::new(fps).unwrap(),
            },
            RateControl::ConstantBitRate(300_000),
        )
        .unwrap();

        config.lag_in_frames = 0;
        config.kf_mode = vpx_rs::enc::KeyFrameMode::Auto {
            min_dist: 0,
            max_dist: fps,
        };

        Encoder::<u8>::new(config).expect("encoder")
    };

    let mut frame_index: i64 = 0;

    for rgb_frame in rgb_rx {
        // Convert RGB → YUV(I420)
        let yuv = rgb_to_i420(&rgb_frame);

        let image = YUVImageData::<u8>::from_raw_data(
            ImageFormat::I420,
            WIDTH as usize,
            HEIGHT as usize,
            &yuv,
        )
        .unwrap();

        // Encode VP8
        let packets = encoder
            .encode(
                frame_index,
                1,
                image,
                EncodingDeadline::Realtime,
                if frame_index == 0 {
                    EncoderFrameFlags::FORCE_KF
                } else {
                    EncoderFrameFlags::empty()
                },
            )
            .unwrap();

        for packet in packets {
            match packet {
                Packet::CompressedFrame(f) => {
                    // Enviar bytes VP8 al packetizer thread
                    let _ = vp8_tx.send(f.data.to_vec());
                }
                _ => {} // ignoramos metadata packets
            }
        }

        frame_index += 1;
    }
}

pub fn rtp_packetizer_thread(
    vp8_rx: Receiver<Vec<u8>>,
    rtp_batch_tx: Sender<Vec<RtpPacket>>,
    rtp_session: Arc<RtpSession>,
) {
    const MAX_PAYLOAD: usize = 1400;

    for encoded_frame in vp8_rx {
        // Fragmentar el VP8 en chunks RTP-friendly
        let chunks: Vec<&[u8]> = encoded_frame.chunks(MAX_PAYLOAD).collect();
        let total = chunks.len();

        let timestamp = rtp_session.current_timestamp();

        let mut batch = Vec::with_capacity(total);

        for (i, chunk) in chunks.into_iter().enumerate() {
            let mut pkt = rtp_session.create_packet(chunk.to_vec());

            // Configurar timestamp y marker
            pkt.header.timestamp = timestamp;
            pkt.header.marker = i == total - 1;

            batch.push(pkt);
        }

        // Avanzar el timestamp para el próximo frame
        rtp_session.advance_timestamp(3000);

        // Enviar batch al engine
        let _ = rtp_batch_tx.send(batch);
    }
}

pub fn rtp_sender_thread(sender_rx: Receiver<(SocketAddr, RtpPacket)>, socket: Arc<UdpSocket>) {
    for (addr, pkt) in sender_rx {
        println!("[RTP] Enviando paquete RTP a {}", addr);
        let _ = socket.send_to(&pkt.to_bytes(), addr);
    }
}

pub fn socket_reader_thread(
    running: Arc<AtomicBool>,
    socket: Arc<UdpSocket>,
    route_tx: Sender<(SocketAddr, Vec<u8>)>,
) {
    let mut buf = [0u8; 2048];
    while running.load(Ordering::SeqCst) {
        if let Ok((n, addr)) = socket.recv_from(&mut buf) {
            let _ = route_tx.send((addr, buf[..n].to_vec()));
        }
    }
}

pub fn packet_router_thread(
    route_rx: Receiver<(SocketAddr, Vec<u8>)>,
    rtp_tx: Sender<(SocketAddr, Vec<u8>)>,
    // rtcp_tx: Sender<(SocketAddr, Vec<u8>)>,
    stun_tx: Sender<(SocketAddr, Vec<u8>)>,
) {
    for (addr, data) in route_rx {
        if data.len() >= 20 && data[0] == 0x00 && data[1] == 0x01 {
            // STUN Binding Request
            let _ = stun_tx.send((addr, data));
        // } else if RtcpPacket::is_rtcp(&data) {
        //     let _ = rtcp_tx.send((addr, data));
        } else if RtpPacket::is_rtp(&data) {
            let _ = rtp_tx.send((addr, data));
        } else {
            println!("[Router] Paquete desconocido de {}", addr);
        }
    }
}

pub fn stun_handler_thread(
    stun_rx: Receiver<(SocketAddr, Vec<u8>)>,
    socket: Arc<UdpSocket>,
    peer_state: SharedPeerState,
) {
    for (addr, data) in stun_rx {
        println!("[STUN] Binding request recibido desde {}", addr);

        let mut response = Vec::new();
        response.extend_from_slice(&[0x01, 0x01]);
        response.extend_from_slice(&[0x00, 0x00]);
        response.extend_from_slice(&data[4..20]);

        match socket.send_to(&response, addr) {
            Ok(bytes) => {
                println!("[STUN] Enviada respuesta ({} bytes) a {}", bytes, addr);

                if let Ok(mut state) = peer_state.lock() {
                    activate_peer(&mut state, &addr);
                }
            }
            Err(e) => {
                eprintln!("[STUN] Error enviando respuesta a {}: {:?}", addr, e);
            }
        }

        continue;
    }
}

pub fn rtp_handler_thread(
    rtp_rx: Receiver<(SocketAddr, Vec<u8>)>,
    frame_tx: SyncSender<(u32, Vec<u8>)>, // (ssrc, datos VP8)
) {
    let mut buffers: HashMap<(u32, u32), Vec<u8>> = HashMap::new();

    for (addr, data) in rtp_rx {
        println!("[RTP] Recibiendo paquetes RTP desde: {:?}", addr);
        let pkt = match RtpPacket::from_bytes(&data) {
            Ok(p) => p,
            Err(_) => continue,
        };

        let ssrc = pkt.header.ssrc;
        let timestamp = pkt.header.timestamp;

        // Guardar payload parcial
        buffers
            .entry((ssrc, timestamp))
            .or_default()
            .extend_from_slice(&pkt.payload);

        // Si marker=1 → fin de frame
        if pkt.header.marker {
            if let Some(frame_data) = buffers.remove(&(ssrc, timestamp)) {
                // Enviar el frame completo al decoder
                let _ = frame_tx.try_send((ssrc, frame_data));
            }
        }
    }
    println!("[RTP Handler] Thread finalizado");
}

pub fn vp8_decoder_thread(
    frame_rx: Receiver<(u32, Vec<u8>)>,
    decoders: Arc<Mutex<HashMap<u32, Decoder>>>,
    ui_tx: SyncSender<RgbFrame>, // 👈 ya no HashMap, un solo canal global
) {
    for (ssrc, frame_data) in frame_rx {
        let mut decoders_map = decoders.lock().unwrap();
        let decoder = decoders_map.entry(ssrc).or_insert_with(|| {
            Decoder::new(DecoderConfig::new(vpx_rs::dec::CodecId::VP8, WIDTH, HEIGHT))
                .expect("No se pudo crear decoder VP8")
        });

        match decoder.decode(&frame_data) {
            Ok(mut decoded_frames) => {
                if let Some(decoded) = decoded_frames.next() {
                    if let DecodedImageData::Data8b(data) = decoded.data() {
                        let rgb = i420_to_rgb_vpx(&data, ssrc);
                        let _ = ui_tx.try_send(RgbFrame {
                            buffer: rgb.buffer,
                            width: rgb.width,
                            height: rgb.height,
                            ssrc: Some(ssrc),
                        });
                    }
                }
            }
            Err(e) => {
                eprintln!("[DECODE] Error decodificando SSRC {}: {:?}", ssrc, e);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::mpsc::{RecvTimeoutError, channel};
    use std::thread;
    use std::time::{Duration, Instant};

    ///Verifica que un paquete RTP válido sea reconocido como RTP
    #[test]
    fn test_rtp_packet_validation() {
        let valid_rtp = vec![
            0x80, 0x60, 0x00, 0x01, // Version, PT, Seq
            0x00, 0x00, 0x00, 0x00, // Timestamp
            0x12, 0x34, 0x56, 0x78, // SSRC
        ];

        assert!(RtpPacket::is_rtp(&valid_rtp));

        // Paquete inválido (muy corto)
        let invalid_rtp = vec![0x80, 0x60];
        assert!(!RtpPacket::is_rtp(&invalid_rtp));
    }

    ///Verifica el formato mínimo de un STUN Binding Request
    #[test]
    fn test_stun_binding_request_format() {
        let stun_request = create_binding_request().unwrap();

        // Verificar header STUN (primeros 2 bytes)
        assert_eq!(stun_request[0], 0x00);
        assert_eq!(stun_request[1], 0x01);

        // Verificar longitud mínima
        assert_eq!(stun_request.len(), 20);
    }

    ///Verifica que una respuesta STUN de éxito tenga formato correcto
    #[test]
    fn test_stun_response_validation() {
        let stun_response = [
            0x01, 0x01, 0x00, 0x00, 0x21, 0x12, 0xA4, 0x42, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        ];

        //Verificar que es una respuesta STUN válida
        assert_eq!(stun_response[0], 0x01);
        assert_eq!(stun_response[1], 0x01);
        assert!(stun_response.len() >= 20);
    }

    ///Verifica que el mensaje KEEPALIVE tenga el formato correcto
    #[test]
    fn test_keepalive_message_format() {
        let keepalive = b"KEEPALIVE";
        assert_eq!(keepalive.len(), 9);
        assert_eq!(keepalive, b"KEEPALIVE");
    }

    ///Verifica la creación de un VP8FrameBuffer
    #[test]
    fn test_vp8_frame_buffer_creation() {
        let buffer = VP8FrameBuffer {
            data: Vec::new(),
            timestamp: 12345,
            started: true,
            received_time: Instant::now(),
        };

        assert_eq!(buffer.timestamp, 12345);
        assert!(buffer.started);
        assert_eq!(buffer.data.len(), 0);
    }

    ///Verifica que el VP8FrameBuffer acumula correctamente datos de múltiples payloads
    #[test]
    fn test_vp8_frame_buffer_data_accumulation() {
        let mut buffer = VP8FrameBuffer {
            data: Vec::new(),
            timestamp: 12345,
            started: true,
            received_time: Instant::now(),
        };

        let payload1 = vec![1, 2, 3, 4, 5];
        let payload2 = vec![6, 7, 8, 9, 10];

        buffer.data.extend_from_slice(&payload1);
        buffer.data.extend_from_slice(&payload2);

        assert_eq!(buffer.data.len(), 10);
        assert_eq!(buffer.data, vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    }

    ///Verifica que AtomicBool es seguro para hilos y puede ser modificado desde otro hilo
    #[test]
    fn test_atomic_bool_thread_safety() {
        let running = Arc::new(AtomicBool::new(true));
        let running_clone = running.clone();

        let handle = thread::spawn(move || {
            thread::sleep(Duration::from_millis(10));
            running_clone.store(false, Ordering::SeqCst);
        });

        thread::sleep(Duration::from_millis(50));
        assert!(!running.load(Ordering::SeqCst));
        handle.join().unwrap();
    }

    ///Verifica que un canal MPSC con timeout devuelve Timeout si no hay mensaje
    #[test]
    fn test_mpsc_channel_with_timeout() {
        let (_tx, rx) = channel::<String>();

        let result = rx.recv_timeout(Duration::from_millis(10));
        assert!(matches!(result, Err(RecvTimeoutError::Timeout)));
    }

    ///Verifica que la duración de frame para un FPS dado sea correcta
    #[test]
    fn test_encoder_config_fps_settings() {
        const FPS: u32 = 30;
        let frame_duration = Duration::from_millis(1000 / FPS as u64);

        assert_eq!(frame_duration.as_millis(), 33);
    }

    ///Verifica que el tamaño del buffer sea el esperado
    #[test]
    fn test_buffer_size_constants() {
        let buffer = [0u8; 2048];
        assert_eq!(buffer.len(), 2048);
    }
}
