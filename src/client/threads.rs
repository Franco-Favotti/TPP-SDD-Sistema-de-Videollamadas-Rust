use vpx_rs::{
    DecodedImageData, Decoder, DecoderConfig, Encoder, EncoderConfig, EncoderFrameFlags,
    EncodingDeadline, ImageFormat, Packet, RateControl, Timebase, YUVImageData,
};

use crate::client::{
        call::{jitter_buffer::JitterBuffer, rtc_engine::EngineEvent}, camera::{
            CameraController, HEIGHT, RgbFrame, WIDTH, i420_to_rgb_vpx, rgb_to_i420, start_camera,
        }, packets::{network::NetworkPacket, rtcp::{RtcpPacket, RtcpPacketType}, rtp::{RtpPacket, RtpSession}}, peer::{PeerState, SharedPeerState}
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
    thread, time::Duration,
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

pub fn camera_thread(
    call_running: Arc<AtomicBool>,
    camera_controller: Arc<CameraController>,
    rgb_tx_vp8: SyncSender<RgbFrame>,
    rgb_tx_ui: SyncSender<RgbFrame>,
    ssrc: u32,
) {
    thread::spawn(move || {
        if let Err(e) = start_camera(call_running, camera_controller, rgb_tx_vp8, rgb_tx_ui, ssrc) {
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
    println!("[THREAD] Thread de encoder vp8 finalizado correctamente");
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
    println!("[THREAD] Thread de empaquetar RTP finalizado correctamente");
}

pub fn rtp_sender_thread(receiver: Receiver<(SocketAddr, NetworkPacket)>, socket: Arc<UdpSocket>) {
    for (addr, packet) in receiver {
        let bytes = packet.to_bytes();
        let _ = socket.send_to(&bytes, addr);
    }
    println!("[THREAD] Thread de envio a socket finalizado correctamente");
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
    println!("[THREAD] Thread de lectura del socket finalizado correctamente");
}

pub fn packet_router_thread(
    route_rx: Receiver<(SocketAddr, Vec<u8>)>,
    rtp_tx: Sender<(SocketAddr, Vec<u8>)>,
    rtcp_tx: Sender<(SocketAddr, Vec<u8>)>,
    stun_tx: Sender<(SocketAddr, Vec<u8>)>,
) {
    for (addr, data) in route_rx {
        
        // --- 1) STUN SIEMPRE PRIMERO ---
        if data.len() >= 20 {
            let c0 = data[0];
            let c1 = data[1];

            // STUN Binding Request
            if c0 == 0x00 && c1 == 0x01 {
                let _ = stun_tx.send((addr, data));
                continue;
            }

            // STUN Binding Response
            if c0 == 0x01 && c1 == 0x01 {
                let _ = stun_tx.send((addr, data));
                continue;
            }
        }

        // --- 2) RTCP ---
        if RtcpPacket::is_rtcp(&data) {
            println!("[RTCP] Router: recibido desde {:?}", addr);
            let _ = rtcp_tx.send((addr, data));
            continue;
        }

        // --- 3) RTP ---
        if RtpPacket::is_rtp(&data) {
            let _ = rtp_tx.send((addr, data));
            continue;
        }

        // --- 4) DESCONOCIDO ---
        println!("[Router] Paquete desconocido ({} bytes) de {}", data.len(), addr);
    }
    println!("[THREAD] Thread del router finalizado correctamente");
}


pub fn rtcp_handler_thread(
    rtcp_rx: Receiver<(SocketAddr, Vec<u8>)>,
    peer_state: SharedPeerState,
    decoders: Arc<Mutex<HashMap<u32, Decoder>>>,
    event_tx: Sender<EngineEvent>,
) {
    for (addr, data) in rtcp_rx {
        let rtcp_packet = RtcpPacket::from_bytes(&data[..data.len()]);
        let rtcp_type = rtcp_packet.header.packet_type;
        let ssrc = rtcp_packet.ssrc;

        if rtcp_type == RtcpPacketType::Bye {
            println!(
                "[RTCP] Paquete RTCP BYE recibido desde: {:?} (SSRC {})",
                addr, ssrc
            );

            if let Ok(mut state) = peer_state.lock() {
                let mut found = false;

                // 1) Buscar peer por SSRC
                if let Some(peer) = state.peers.values_mut().find(|p| p.ssrc == Some(ssrc)) {
                    peer.is_active = false;
                    peer.last_seen = std::time::Instant::now();
                    println!("[RTCP] Peer '{}' marcado como inactivo (por SSRC)", peer.id.0);

                    let _ = event_tx.send(EngineEvent::Bye(ssrc));
                    found = true;
                }

                // 2) Si no está por SSRC, buscar por dirección
                if !found {
                    if let Some(peer) = state.get_peer_by_addr_mut(&addr) {
                        peer.is_active = false;
                        peer.last_seen = std::time::Instant::now();
                        println!("[RTCP] Peer '{}' marcado como inactivo (por addr)", peer.id.0);

                        if let Some(ss) = peer.ssrc {
                            let _ = event_tx.send(EngineEvent::Bye(ss));
                        }
                        found = true;
                    }
                }

                if !found {
                    println!("[RTCP] BYE recibido pero no se encontró peer por SSRC ni addr");
                }
            }

            continue; // este paquete ya se procesó
        }
    }
    println!("[THREAD] Thread de rtcp_handler finalizado correctamente");
}

pub fn stun_handler_thread(
    stun_rx: Receiver<(SocketAddr, Vec<u8>)>,
    socket: Arc<UdpSocket>,
    peer_state: SharedPeerState,
) {
    for (addr, data) in stun_rx {
        // Diferenciar request / response
        if data.len() >= 20 && data[0] == 0x00 && data[1] == 0x01 {
            // Binding request -> responder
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
        } else if data.len() >= 20 && data[0] == 0x01 && data[1] == 0x01 {
            // Binding response -> entregarlo al ICE agent (si existe)
            println!("[STUN] Binding response recibido desde {}", addr);

          
            let state_result = peer_state.lock();
            if let Ok(state) = state_result {
                if let Some(ref stun_tx) = state.stun_tx {
                    let response_data = data.clone();
                    match stun_tx.send(response_data) {
                        Ok(_) => println!("[STUN] Respuesta enviada al ICE agent"),
                        Err(_) => {
                            // Es normal que el canal esté cerrado si ICE ya terminó
                            println!("[STUN] ICE ya terminó, ignorando respuesta");
                        }
                    }
                }
            }

            // ACTIVAR PEER cuando recibe STUN response
            if let Ok(mut state) = peer_state.lock() {
                activate_peer(&mut state, &addr);
            }

            continue;
        }
    }
    println!("[THREAD] thread del stun finalizado correctamente");
}


pub fn rtp_handler_thread(
    rtp_rx: Receiver<(SocketAddr, Vec<u8>)>,
    jitter_tx: Sender<(u32, RtpPacket)>, // (ssrc, vp8_frame)
    peer_state: SharedPeerState,
    remote_ssrc: Arc<Mutex<Option<u32>>>,
) {
    for (addr, data) in rtp_rx {
        let pkt = match RtpPacket::from_bytes(&data) {
            Ok(p) => p,
            Err(_) => continue,
        };

        let ssrc = pkt.header.ssrc;

        // Primer SSRC que vemos lo tomamos como remoto principal (solo 1 peer)
        {
            let mut r = remote_ssrc.lock().unwrap();
            if r.is_none() {
                *r = Some(ssrc);
                println!("[RTP] SSRC remoto asignado: {}", ssrc);
            }
        }

        // (Opcional) actualizar peer_state / asociar ssrc a peer
        if let Ok(mut state) = peer_state.lock() {
            if let Some(peer) = state.get_peer_by_addr_mut(&addr) {
                if peer.ssrc != Some(ssrc) {
                    println!(
                        "[RTP] Actualizando SSRC para peer '{}': {:?} -> {}",
                        peer.ice_ufrag, peer.ssrc, ssrc
                    );
                    peer.ssrc = Some(ssrc);
                }
            }
        }

        let _ = jitter_tx.send((ssrc, pkt));
    }
    println!("[THREAD] El thread rtp_handler termino correctamente")
}


pub fn jitter_buffer_thread(rtp_in: Receiver<(u32, RtpPacket)>, frame_tx: SyncSender<(u32, Vec<u8>)>, running: Arc<AtomicBool>){

    let mut buffer = JitterBuffer::new(25);

    while running.load(Ordering::SeqCst){
        match rtp_in.recv_timeout(Duration::from_millis(5)) {
            Ok((ssrc, pkt)) => {
                buffer.insert(ssrc, pkt);
            }
            Err(RecvTimeoutError::Timeout) => {
                // no llegó paquete → seguimos sin gastar CPU
            }
            Err(RecvTimeoutError::Disconnected) => {
                break;
            }
        }
        if let Some((ssrc, frame)) = buffer.get_frame_ready(){
            let _ = frame_tx.send((ssrc,frame));
        }
    }
    println!("[THREAD] El thread jitter buffer termino correctamente")
}

pub fn vp8_decoder_thread(
    frame_rx: Receiver<(u32, Vec<u8>)>,
    decoders: Arc<Mutex<HashMap<u32, Decoder>>>,
    ui_tx_remote: SyncSender<RgbFrame>,
    remote_ssrc: Arc<Mutex<Option<u32>>>,
) {
    const WIDTH: u32 = crate::client::camera::WIDTH;
    const HEIGHT: u32 = crate::client::camera::HEIGHT;

    for (ssrc, frame_data) in frame_rx {
        // Solo nos importa el SSRC remoto seleccionado
        {
            let r = remote_ssrc.lock().unwrap();
            if Some(ssrc) != *r {
                continue;
            }
        }

        let mut map = decoders.lock().unwrap();
        let decoder = map.entry(ssrc).or_insert_with(|| {
            Decoder::new(DecoderConfig::new(vpx_rs::dec::CodecId::VP8, WIDTH, HEIGHT))
                .expect("No se pudo crear decoder VP8")
        });

        match decoder.decode(&frame_data) {
            Ok(mut frames) => {
                if let Some(decoded) = frames.next() {
                    if let DecodedImageData::Data8b(data) = decoded.data() {
                        let rgb = i420_to_rgb_vpx(&data, ssrc);
                        let _ = ui_tx_remote.try_send(rgb);
                    }
                }
            }
            Err(e) => {
                eprintln!("[DECODE] Error SSRC {}: {:?}", ssrc, e);
            }
        }
    }
    println!("[THREAD] El thread decoder vp8 ha finalizado correctamente");
}

