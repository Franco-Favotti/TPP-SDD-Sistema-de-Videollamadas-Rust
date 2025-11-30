use vpx_rs::{
    DecodedImageData, Decoder, DecoderConfig, Encoder, EncoderConfig, EncoderFrameFlags,
    EncodingDeadline, ImageFormat, Packet, RateControl, Timebase, YUVImageData,
};

use crate::client::{
    call::{jitter_buffer::JitterBuffer, rtc_engine::EngineEvent},
    camera::{
        i420_to_rgb_vpx, rgb_to_i420, start_camera, CameraController, RgbFrame, VIDEO_CONFIG,
    },
    packets::{
        network::NetworkPacket,
        rtp::{RtpPacket, RtpSession},
    },
    peer::{PeerInfo, PeerState, SharedPeerState},
    rtcp::{
        rr::{RemoteRtcpStats, RrPacket},
        rtcp::{
            build_reception_reports, now_ntp, update_remote_rtcp_stats, RtcpHeader, RtcpPacket,
            RtcpPacketType,
        },
        sr::{LocalRtcpStats, RtcpSenderInfo, SrPacket},
    },
};
use std::{
    collections::HashMap,
    io::{self, Write},
    net::{SocketAddr, UdpSocket},
    num::NonZero,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender},
        Arc, Mutex,
    },
    thread,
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
    let cfg = VIDEO_CONFIG;
    let mut encoder = {
        let mut config = EncoderConfig::<u8>::new(
            vpx_rs::enc::CodecId::VP8,
            cfg.width,
            cfg.height,
            Timebase {
                num: NonZero::new(1).unwrap(),
                den: NonZero::new(cfg.fps).unwrap(),
            },
            RateControl::ConstantBitRate(cfg.bitrate),
        )
        .unwrap();

        config.lag_in_frames = 0;
        config.kf_mode = vpx_rs::enc::KeyFrameMode::Auto {
            min_dist: 0,
            max_dist: cfg.fps,
        };

        Encoder::<u8>::new(config).expect("encoder")
    };

    let mut frame_index: i64 = 0;

    for rgb_frame in rgb_rx {
        // Convert RGB → YUV(I420)
        let yuv = rgb_to_i420(&rgb_frame);

        let image = YUVImageData::<u8>::from_raw_data(
            ImageFormat::I420,
            cfg.width as usize,
            cfg.height as usize,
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
    let cfg = VIDEO_CONFIG;
    for encoded_frame in vp8_rx {
        // Fragmentar el VP8 en chunks RTP-friendly
        let chunks: Vec<&[u8]> = encoded_frame.chunks(cfg.payload_size).collect();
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
        rtp_session.advance_timestamp(cfg.rtp_timestamp_step());

        // Enviar batch al engine
        let _ = rtp_batch_tx.send(batch);
    }
    println!("[THREAD] Thread de empaquetar RTP finalizado correctamente");
}

pub fn rtp_sender_thread(
    receiver: Receiver<(SocketAddr, NetworkPacket)>,
    socket: Arc<UdpSocket>,
    local_stats: Arc<Mutex<LocalRtcpStats>>,
) {
    for (addr, packet) in receiver {
        // Actualizamos estadisticas locales cuando mandamos un paquete
        if let NetworkPacket::Rtp(ref rtp_pkt) = packet {
            if let Ok(mut stats) = local_stats.lock() {
                stats.packets_sent = stats.packets_sent.wrapping_add(1);
                stats.bytes_sent = stats.bytes_sent.wrapping_add(rtp_pkt.payload.len() as u32);
                stats.last_rtp_timestamp = rtp_pkt.header.timestamp;
            }
        }

        let bytes = packet.to_bytes();
        let _ = socket.send_to(&bytes, addr);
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
    println!("[THREAD] Thread de lectura del socket finalizado correctamente");
}

pub fn packet_router_thread(
    route_rx: Receiver<(SocketAddr, Vec<u8>)>,
    rtp_tx: Sender<(SocketAddr, Vec<u8>)>,
    rtcp_tx: Sender<(SocketAddr, Vec<u8>)>,
    stun_tx: Sender<(SocketAddr, Vec<u8>)>,
    peer_state: SharedPeerState,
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

        // --- 2) DTLS ---
        if data.len() > 0 && data[0] >= 20 && data[0] <= 63 {
            if let Ok(state) = peer_state.lock() {
                if let Some(peer) = state.get_peer_by_addr(&addr) {
                    if let Some(tx) = &peer.dtls_tx {
                        let _ = tx.blocking_send(data);
                    }
                }
            }
            continue;
        }

        // --- 3) RTCP ---
        if RtcpPacket::is_rtcp(&data) {
            // println!("[RTCP] Router: recibido desde {:?}", addr);
            let _ = rtcp_tx.send((addr, data));
            continue;
        }

        // --- 4) RTP ---
        if RtpPacket::is_rtp(&data) {
            // println!("[SEND_RTP] Enviando RTP a {}", addr);
            let _ = rtp_tx.send((addr, data));
            continue;
        }

        // --- 5) DESCONOCIDO ---
        println!(
            "[Router] Paquete desconocido ({} bytes) de {}",
            data.len(),
            addr
        );
    }
    println!("[THREAD] Thread del router finalizado correctamente");
}

pub fn rtcp_sender_thread(
    running: Arc<AtomicBool>,
    peer_state: SharedPeerState,
    local_stats: Arc<Mutex<LocalRtcpStats>>,
    sender_tx: Sender<(SocketAddr, NetworkPacket)>,
    rtp_session: Arc<RtpSession>,
) {
    while running.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(1000)); // cada 1 segundo
        let local_ssrc = rtp_session.ssrc();
        let peers: Vec<PeerInfo> = {
            let state = peer_state.lock().unwrap();
            state.get_active_peers().into_iter().cloned().collect()
        };

        if peers.is_empty() {
            continue;
        }

        let stats = local_stats.lock().unwrap();
        let send_sr = stats.packets_sent > 0;

        for peer in peers {
            let report_blocks = build_reception_reports(&peer);

            if send_sr {
                let sr = SrPacket {
                    header: RtcpHeader {
                        version: 2,
                        padding: false,
                        report_count: report_blocks.len() as u8,
                        packet_type: RtcpPacketType::Sr,
                        length: 0, // lo calcula to_bytes()
                    },
                    ssrc: local_ssrc,
                    sender_info: RtcpSenderInfo {
                        ntp_timestamp: now_ntp(),
                        rtp_timestamp: stats.last_rtp_timestamp,
                        packet_count: stats.packets_sent,
                        octet_count: stats.bytes_sent,
                    },
                    reports: report_blocks,
                };

                let _ = sender_tx.send((peer.remote_addr, NetworkPacket::Rtcp(RtcpPacket::Sr(sr))));
                println!("[RTCP] Enviado SR a {}", peer.remote_addr);
            } else {
                let rr = RrPacket {
                    header: RtcpHeader {
                        version: 2,
                        padding: false,
                        report_count: report_blocks.len() as u8,
                        packet_type: RtcpPacketType::Rr,
                        length: 0,
                    },
                    ssrc: local_ssrc,
                    reports: report_blocks,
                };

                let _ = sender_tx.send((peer.remote_addr, NetworkPacket::Rtcp(RtcpPacket::Rr(rr))));
                println!("[RTCP] Enviado RR a {}", peer.remote_addr);
            }
        }
    }
}

pub fn rtcp_handler_thread(
    rtcp_rx: Receiver<(SocketAddr, Vec<u8>)>,
    peer_state: SharedPeerState,
    event_tx: Sender<EngineEvent>,
) {
    for (addr, data) in rtcp_rx {
        let packet = RtcpPacket::from_bytes(&data);

        match packet {
            RtcpPacket::Bye(bye) => {
                let ssrc = bye.ssrc;
                println!("[RTCP] BYE recibido desde {:?} (ssrc {})", addr, ssrc);

                if let Ok(mut state) = peer_state.lock() {
                    let mut found = false;

                    // (1) Buscar por SSRC
                    if let Some(peer) = state.peers.values_mut().find(|p| p.ssrc == Some(ssrc)) {
                        peer.is_active = false;
                        peer.last_seen = Instant::now();
                        let _ = event_tx.send(EngineEvent::Bye(ssrc));
                        found = true;
                    }

                    // (2) Buscar por addr si no lo encontraste
                    if !found {
                        if let Some(peer) = state.get_peer_by_addr_mut(&addr) {
                            peer.is_active = false;
                            peer.last_seen = Instant::now();
                            if let Some(ss) = peer.ssrc {
                                let _ = event_tx.send(EngineEvent::Bye(ss));
                            }
                        }
                    }
                }
            }
            RtcpPacket::Sr(sr) => {
                println!("[RTCP] SR recibido desde {:?} (ssrc {})", addr, sr.ssrc);

                if let Ok(mut state) = peer_state.lock() {
                    if let Some(peer) = state.get_peer_by_addr_mut(&addr) {
                        if let Some(stats) = &mut peer.remote_stats {
                            // Actualizar los datos de tiempo (CRÍTICO para RTT)
                            stats.last_sr_ntp = (sr.sender_info.ntp_timestamp >> 16) as u32;
                            stats.last_sr_arrival = Instant::now();

                            // Mostrar stats
                            println!(
                                "[RTCP] Stats: jitter ~ {:.2} ms, lost={}, highest_seq={}",
                                (stats.jitter as f64 / stats.clock_rate as f64) * 1000.0,
                                stats.cumulative_lost,
                                stats.highest_seq,
                            );
                        } else {
                            println!("[INFO] SR recibido pero aún no hay stats de RTP (video no iniciado o esperando datos).");
                        }
                    }
                }
            }

            RtcpPacket::Rr(rr) => {
                println!("[RTCP] RR recibido desde {:?} (ssrc {})", addr, rr.ssrc);

                if let Ok(mut state) = peer_state.lock() {
                    if let Some(_peer) = state.get_peer_by_addr_mut(&addr) {
                        for report in &rr.reports {
                            let jitter_ms = (report.jitter as f64 / 90000.0) * 1000.0;
                            println!("[RTCP] RR ReportBlock:");
                            println!("   fraction_lost = {}", report.fraction_lost);
                            println!("   cumulative_lost = {}", report.cumulative_lost);
                            println!("   highest_seq = {}", report.highest_seq);
                            println!("   jitter = {:.2} ms", jitter_ms);
                            println!("   lsr = {}", report.lsr);
                            println!("   dlsr = {}", report.dlsr);
                        }
                    }
                }
            }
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
    jitter_tx: Sender<(u32, RtpPacket)>,
    peer_state: SharedPeerState,
    remote_ssrc: Arc<Mutex<Option<u32>>>,
) {
    for (addr, data) in rtp_rx {
        let mut pkt = match RtpPacket::from_bytes(&data) {
            Ok(p) => p,
            Err(_) => continue,
        };

        let ssrc = pkt.header.ssrc;

        {
            let mut r = remote_ssrc.lock().unwrap();
            if r.is_none() {
                *r = Some(ssrc);
                println!("[RTP] SSRC remoto asignado: {}", ssrc);
            }
        }
        let seq = pkt.header.sequence_number;
        let timestamp = pkt.header.timestamp;
        let arrival = Instant::now();

        {
            // Un único lock, en un bloque para que se suelte antes del send al jitter
            let mut state = peer_state.lock().unwrap();
            if let Some(peer) = state.get_peer_by_addr_mut(&addr) {
                // Asignar SSRC
                if peer.ssrc != Some(ssrc) {
                    println!(
                        "[RTP] Actualizando SSRC para peer '{}': {:?} -> {}",
                        peer.ice_ufrag, peer.ssrc, ssrc
                    );
                    peer.ssrc = Some(ssrc);
                }

                // Crear stats si no están
                if peer.remote_stats.is_none() {
                    peer.remote_stats = Some(RemoteRtcpStats {
                        base_seq: seq as u32,
                        highest_seq: seq as u32,
                        packets_received: 0,
                        cumulative_lost: 0,
                        jitter: 0,
                        transit: 0,
                        last_sr_ntp: 0,
                        last_sr_arrival: arrival,

                        clock_rate: 90_000, // Clock_rate para 30 fps
                        first_arrival: arrival,
                        first_rtp_timestamp: timestamp,
                    });
                }

                // Actualizar stats
                if let Some(stats) = peer.remote_stats.as_mut() {
                    update_remote_rtcp_stats(stats, seq, timestamp, arrival);
                }

                // SRTP Unprotection
                // println!("[RTP_THREAD] Checking SRTP context for {}", addr);
                if let Ok(mut ctx_opt) = peer.srtp_context.lock() {
                    if let Some(ctx) = ctx_opt.as_mut() {
                        // println!("[RTP_THREAD] Context found. Unprotecting...");
                        // Serialize header for authentication (needed for verification)
                        let header_bytes = pkt.header.to_bytes();

                        match ctx.unprotect(&mut pkt.payload, &header_bytes) {
                            Ok(_) => {
                                // Successfully decrypted - continue processing
                            }
                            Err(e) => {
                                eprintln!("[SRTP] ERROR: {}", e);
                                continue;
                            }
                        }
                    } else {
                        // println!("[SRTP] Warning: No SRTP context for peer {}", addr);
                    }
                } else {
                    eprintln!("[SRTP] Failed to lock SRTP context for {}", addr);
                }
            }
        } // acá se libera el lock

        let _ = jitter_tx.send((ssrc, pkt));
    }

    println!("[THREAD] El thread rtp_handler termino correctamente")
}

pub fn jitter_buffer_thread(
    rtp_in: Receiver<(u32, RtpPacket)>,
    frame_tx: SyncSender<(u32, Vec<u8>)>,
    running: Arc<AtomicBool>,
) {
    let mut buffer = JitterBuffer::new(50);

    while running.load(Ordering::SeqCst) {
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
        if let Some((ssrc, frame)) = buffer.get_frame_ready() {
            let _ = frame_tx.send((ssrc, frame));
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
    let cfg = VIDEO_CONFIG;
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
            Decoder::new(DecoderConfig::new(
                vpx_rs::dec::CodecId::VP8,
                cfg.width,
                cfg.height,
            ))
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
                eprintln!("[DECODE] VP8 ERROR for SSRC {}", ssrc);
                eprintln!("[DECODE]   Error: {:?}", e);
            }
        }
    }
    println!("[THREAD] El thread decoder vp8 ha finalizado correctamente");
}
