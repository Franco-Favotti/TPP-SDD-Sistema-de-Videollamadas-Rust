use vpx_rs::{
    DecodedImageData, Decoder, DecoderConfig, Encoder, EncoderConfig, EncoderFrameFlags,
    EncodingDeadline, ImageFormat, Packet, RateControl, Timebase, YUVImageData,
};

use crate::{
    client::{
        call::{
            jitter_buffer::JitterBuffer,
            rtc_engine::{EngineEvent, RtcpSource, RtcpStats},
        },
        camera::{
            i420_to_rgb_vpx, rgb_to_i420, start_camera, CameraController, RgbFrame, VideoConfig,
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
    },
    logger::Logger,
};
use std::{
    collections::HashMap,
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
            state.logger.info(format!(
                "[ICE] Conexión establecida con '{}' ({})",
                ice_ufrag, addr
            ));
        }
    }
}

pub fn camera_thread(
    call_running: Arc<AtomicBool>,
    camera_controller: Arc<CameraController>,
    rgb_tx_vp8: SyncSender<RgbFrame>,
    rgb_tx_ui: SyncSender<RgbFrame>,
    ssrc: u32,
    video_config: VideoConfig,
) {
    thread::spawn(move || {
        if let Err(e) = start_camera(
            call_running,
            camera_controller.clone(),
            rgb_tx_vp8,
            rgb_tx_ui,
            ssrc,
            video_config,
        ) {
            camera_controller
                .logger
                .error(format!("[Camera Error] {}", e));
        }
    });
}

pub fn vp8_thread(
    rgb_rx: Receiver<RgbFrame>,
    vp8_tx: Sender<Vec<u8>>,
    logger: Logger,
    video_config: VideoConfig,
) {
    let cfg = video_config;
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

    for (frame_index, rgb_frame) in (0_i64..).zip(rgb_rx.into_iter()) {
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
            if let Packet::CompressedFrame(f) = packet {
                // Enviar bytes VP8 al packetizer thread
                let _ = vp8_tx.send(f.data.to_vec());
            }
        }
    }
    logger.info("[THREAD] Thread de encoder vp8 finalizado correctamente".to_string());
}

pub fn rtp_packetizer_thread(
    vp8_rx: Receiver<Vec<u8>>,
    rtp_batch_tx: Sender<Vec<RtpPacket>>,
    rtp_session: Arc<RtpSession>,
    logger: Logger,
    video_config: VideoConfig,
) {
    let cfg = video_config;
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
    logger.info("[THREAD] Thread de empaquetar RTP finalizado correctamente".to_string());
}

pub fn rtp_sender_thread(
    receiver: Receiver<(SocketAddr, NetworkPacket)>,
    socket: Arc<UdpSocket>,
    local_stats: Arc<Mutex<LocalRtcpStats>>,
) {
    for (addr, packet) in receiver {
        // Actualizamos estadísticas locales cuando mandamos un paquete RTP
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
    logger: Logger,
) {
    let mut buf = [0u8; 2048];
    while running.load(Ordering::SeqCst) {
        if let Ok((n, addr)) = socket.recv_from(&mut buf) {
            let _ = route_tx.send((addr, buf[..n].to_vec()));
        }
    }
    logger.info("[THREAD] Thread de lectura del socket finalizado correctamente".to_string());
}

pub fn packet_router_thread(
    route_rx: Receiver<(SocketAddr, Vec<u8>)>,
    rtp_tx: Sender<(SocketAddr, Vec<u8>)>,
    rtcp_tx: Sender<(SocketAddr, Vec<u8>)>,
    stun_tx: Sender<(SocketAddr, Vec<u8>)>,
    peer_state: SharedPeerState,
    logger: Logger,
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
        if !data.is_empty() && data[0] >= 20 && data[0] <= 63 {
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
            let _ = rtcp_tx.send((addr, data));
            continue;
        }

        // --- 4) RTP ---
        if RtpPacket::is_rtp(&data) {
            let _ = rtp_tx.send((addr, data));
            continue;
        }

        // --- 5) DESCONOCIDO ---
        logger.info(format!(
            "[Router] Paquete desconocido ({} bytes) de {}",
            data.len(),
            addr
        ));
    }
    logger.info("[THREAD] Thread del router finalizado correctamente".to_string());
}

pub fn rtcp_sender_thread(
    running: Arc<AtomicBool>,
    peer_state: SharedPeerState,
    local_stats: Arc<Mutex<LocalRtcpStats>>,
    sender_tx: Sender<(SocketAddr, NetworkPacket)>,
    rtp_session: Arc<RtpSession>,
    logger: Logger,
) {
    while running.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(1000));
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
                        length: 0,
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
                logger.info(format!("[RTCP] Enviado SR a {}", peer.remote_addr));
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
                logger.info(format!("[RTCP] Enviado RR a {}", peer.remote_addr));
            }
        }
    }
}

pub fn rtcp_handler_thread(
    rtcp_rx: Receiver<(SocketAddr, Vec<u8>)>,
    peer_state: SharedPeerState,
    event_tx: Sender<EngineEvent>,
    logger: Logger,
) {
    for (addr, data) in rtcp_rx {
        let packet = RtcpPacket::from_bytes(&data, &logger);

        match packet {
            RtcpPacket::Bye(bye) => {
                let ssrc = bye.ssrc;
                logger.info(format!(
                    "[RTCP] BYE recibido desde {:?} (ssrc {})",
                    addr, ssrc
                ));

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
                logger.info(format!(
                    "[RTCP] SR recibido desde {:?} (ssrc {})",
                    addr, sr.ssrc
                ));

                if let Ok(mut state) = peer_state.lock() {
                    if let Some(peer) = state.get_peer_by_addr_mut(&addr) {
                        if let Some(stats) = &mut peer.remote_stats {
                            // Actualizar los datos de tiempo (CRÍTICO para RTT)
                            stats.last_sr_ntp = (sr.sender_info.ntp_timestamp >> 16) as u32;
                            stats.last_sr_arrival = Instant::now();

                            // Mostrar stats via logger
                            logger.info(format!(
                                "[RTCP] Stats: jitter ~ {:.2} ms, lost={}, highest_seq={}",
                                (stats.jitter as f64 / stats.clock_rate as f64) * 1000.0,
                                stats.cumulative_lost,
                                stats.highest_seq,
                            ));

                            let jitter_ms =
                                (stats.jitter as f64 / stats.clock_rate as f64) * 1000.0;
                            let _ = event_tx.send(EngineEvent::RtcpStats(RtcpStats {
                                fraction_lost: 0, // SR no tiene fraction lost directo de recepción, pero podríamos usar el del último RR si quisiéramos. Por ahora 0 o lo que corresponda.
                                // Espera, el SR es del sender. El receiver report block dentro del SR (si lo hay) tendría info.
                                // Pero aquí estamos viendo `peer.remote_stats` que se actualiza con los paquetes RTP recibidos y calculamos jitter localmente.
                                // `stats` es `RemoteRtcpStats` que trackea lo que recibimos de ese peer.
                                cumulative_lost: stats.cumulative_lost,
                                highest_seq: stats.highest_seq,
                                jitter_ms,
                                source: RtcpSource::Sr,
                            }));

                            // [NUEVO] Procesar también los reportes de recepción que vienen dentro del SR
                            for report in &sr.reports {
                                let jitter_ms = (report.jitter as f64 / 90000.0) * 1000.0;
                                logger.info(format!("[RTCP] SR ReportBlock: fraction_lost={}, cumulative_lost={}, jitter={:.2}ms", 
                                    report.fraction_lost, report.cumulative_lost, jitter_ms));

                                let _ = event_tx.send(EngineEvent::RtcpStats(RtcpStats {
                                    fraction_lost: report.fraction_lost,
                                    cumulative_lost: report.cumulative_lost,
                                    highest_seq: report.highest_seq,
                                    jitter_ms,
                                    source: RtcpSource::Rr,
                                }));
                            }
                        } else {
                            logger.info("[INFO] SR recibido pero aún no hay stats de RTP (video no iniciado o esperando datos).".to_string());
                        }
                    }
                }
            }

            RtcpPacket::Rr(rr) => {
                logger.info(format!(
                    "[RTCP] RR recibido desde {:?} (ssrc {})",
                    addr, rr.ssrc
                ));

                if let Ok(mut state) = peer_state.lock() {
                    if let Some(_peer) = state.get_peer_by_addr_mut(&addr) {
                        for report in &rr.reports {
                            let jitter_ms = (report.jitter as f64 / 90000.0) * 1000.0;
                            logger.info(format!("[RTCP] RR ReportBlock: fraction_lost={}, cumulative_lost={}, jitter={:.2}ms", 
                                report.fraction_lost, report.cumulative_lost, jitter_ms));

                            let _ = event_tx.send(EngineEvent::RtcpStats(RtcpStats {
                                fraction_lost: report.fraction_lost,
                                cumulative_lost: report.cumulative_lost,
                                highest_seq: report.highest_seq,
                                jitter_ms,
                                source: RtcpSource::Rr,
                            }));
                        }
                    }
                }
            }
        }
    }

    logger.info("[THREAD] Thread de rtcp_handler finalizado correctamente".to_string());
}

pub fn stun_handler_thread(
    stun_rx: Receiver<(SocketAddr, Vec<u8>)>,
    socket: Arc<UdpSocket>,
    peer_state: SharedPeerState,
    logger: Logger,
) {
    for (addr, data) in stun_rx {
        // Diferenciar request / response
        if data.len() >= 20 && data[0] == 0x00 && data[1] == 0x01 {
            // Binding request -> responder
            logger.info(format!("[STUN] Binding request recibido desde {}", addr));

            let mut response = Vec::new();
            response.extend_from_slice(&[0x01, 0x01]);
            response.extend_from_slice(&[0x00, 0x00]);
            response.extend_from_slice(&data[4..20]);

            match socket.send_to(&response, addr) {
                Ok(bytes) => {
                    logger.info(format!(
                        "[STUN] Enviada respuesta ({} bytes) a {}",
                        bytes, addr
                    ));

                    if let Ok(mut state) = peer_state.lock() {
                        activate_peer(&mut state, &addr);
                    }
                }
                Err(e) => {
                    logger.error(format!(
                        "[STUN] Error enviando respuesta a {}: {:?}",
                        addr, e
                    ));
                }
            }

            continue;
        } else if data.len() >= 20 && data[0] == 0x01 && data[1] == 0x01 {
            // Binding response -> entregarlo al ICE agent (si existe)
            logger.info(format!("[STUN] Binding response recibido desde {}", addr));

            let state_result = peer_state.lock();
            if let Ok(state) = state_result {
                if let Some(ref stun_tx) = state.stun_tx {
                    let response_data = data.clone();
                    match stun_tx.send(response_data) {
                        Ok(_) => logger.info("[STUN] Respuesta enviada al ICE agent".to_string()),
                        Err(_) => {
                            logger.info("[STUN] ICE ya terminó, ignorando respuesta".to_string());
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
    logger.info("[THREAD] thread del stun finalizado correctamente".to_string());
}

pub fn rtp_handler_thread(
    rtp_rx: Receiver<(SocketAddr, Vec<u8>)>,
    jitter_tx: Sender<(u32, RtpPacket)>,
    peer_state: SharedPeerState,
    remote_ssrc: Arc<Mutex<Option<u32>>>,
    logger: Logger,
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
                logger.info(format!("[RTP] SSRC remoto asignado: {}", ssrc));
            }
        }
        let seq = pkt.header.sequence_number;
        let timestamp = pkt.header.timestamp;
        let arrival = Instant::now();

        {
            let mut state = peer_state.lock().unwrap();
            if let Some(peer) = state.get_peer_by_addr_mut(&addr) {
                // Asignar SSRC
                if peer.ssrc != Some(ssrc) {
                    logger.info(format!(
                        "[RTP] Actualizando SSRC para peer '{}': {:?} -> {}",
                        peer.ice_ufrag, peer.ssrc, ssrc
                    ));
                    peer.ssrc = Some(ssrc);
                }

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

                        clock_rate: 90_000,
                        first_arrival: arrival,
                        first_rtp_timestamp: timestamp,
                    });
                }

                // Actualizar stats
                if let Some(stats) = peer.remote_stats.as_mut() {
                    update_remote_rtcp_stats(stats, seq, timestamp, arrival);
                }

                // SRTP Unprotection
                if let Ok(mut ctx_opt) = peer.srtp_context.lock() {
                    if let Some(ctx) = ctx_opt.as_mut() {
                        let header_bytes = pkt.header.to_bytes();
                        if let Err(e) = ctx.unprotect(&mut pkt.payload, &header_bytes) {
                            logger.error(format!("[SRTP] ERROR: {}", e));
                            continue;
                        }
                    }
                } else {
                    logger.error(format!("[SRTP] Failed to lock SRTP context for {}", addr));
                }
            }
        }

        let _ = jitter_tx.send((ssrc, pkt));
    }

    logger.info("[THREAD] El thread rtp_handler termino correctamente".to_string());
}

// [MODIFICADO] Recibe jitter_delay_ms
pub fn jitter_buffer_thread(
    rtp_in: Receiver<(u32, RtpPacket)>,
    frame_tx: SyncSender<(u32, Vec<u8>)>,
    running: Arc<AtomicBool>,
    logger: Logger,
    jitter_delay_ms: u64, // <--- Configuración inyectada
) {
    let mut buffer = JitterBuffer::new(jitter_delay_ms); // <--- Usamos el valor parametrizado

    let mut cleanup_counter = 0;
    const CLEANUP_INTERVAL: u32 = 200;

    while running.load(Ordering::SeqCst) {
        match rtp_in.recv_timeout(Duration::from_millis(5)) {
            Ok((ssrc, pkt)) => {
                buffer.insert(ssrc, pkt);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                logger.info("[JITTER] Canal RTP desconectado, finalizando".to_string());
                break;
            }
        }

        while let Some((ssrc, frame)) = buffer.get_frame_ready() {
            match frame_tx.try_send((ssrc, frame)) {
                Ok(_) => {}
                Err(e) => {
                    logger.error(format!("[JITTER] Error enviando frame al decoder: {:?}", e));
                    break;
                }
            }
        }

        cleanup_counter += 1;
        if cleanup_counter >= CLEANUP_INTERVAL {
            cleanup_counter = 0;
            buffer.cleanup_old_frames();

            let stats = buffer.stats();
            if stats.total_frames > 0 {
                logger.info(format!(
                    "[JITTER] Stats: {} frames en buffer ({} completos), {} paquetes totales",
                    stats.total_frames, stats.complete_frames, stats.total_packets
                ));
            }
        }
    }

    logger.info("[THREAD] El thread jitter buffer termino correctamente".to_string());
}

pub fn vp8_decoder_thread(
    frame_rx: Receiver<(u32, Vec<u8>)>,
    decoders: Arc<Mutex<HashMap<u32, Decoder>>>,
    ui_tx_remote: SyncSender<RgbFrame>,
    remote_ssrc: Arc<Mutex<Option<u32>>>,
    logger: Logger,
    video_config: VideoConfig,
) {
    let cfg = video_config;
    let mut consecutive_errors: HashMap<u32, u32> = HashMap::new();
    const MAX_CONSECUTIVE_ERRORS: u32 = 10;

    for (ssrc, frame_data) in frame_rx {
        {
            let r = remote_ssrc.lock().unwrap();
            if Some(ssrc) != *r {
                continue;
            }
        }

        let mut map = decoders.lock().unwrap();

        if let Some(&error_count) = consecutive_errors.get(&ssrc) {
            if error_count >= MAX_CONSECUTIVE_ERRORS {
                logger.info(format!(
                    "[DECODE] Reseteando decoder para SSRC {} después de {} errores consecutivos",
                    ssrc, error_count
                ));
                map.remove(&ssrc);
                consecutive_errors.remove(&ssrc);
            }
        }

        let decoder = map.entry(ssrc).or_insert_with(|| {
            logger.info(format!(
                "[DECODE] Creando nuevo decoder VP8 para SSRC {}",
                ssrc
            ));
            Decoder::new(DecoderConfig::new(
                vpx_rs::dec::CodecId::VP8,
                cfg.width,
                cfg.height,
            ))
            .expect("No se pudo crear decoder VP8")
        });

        match decoder.decode(&frame_data) {
            Ok(mut frames) => {
                consecutive_errors.insert(ssrc, 0);

                if let Some(decoded) = frames.next() {
                    if let DecodedImageData::Data8b(data) = decoded.data() {
                        let rgb = i420_to_rgb_vpx(&data, ssrc);

                        match ui_tx_remote.try_send(rgb) {
                            Ok(_) => {}
                            Err(e) => {
                                if matches!(e, std::sync::mpsc::TrySendError::Full(_)) {
                                } else {
                                    logger.error(format!(
                                        "[DECODE] Error enviando frame al UI: {:?}",
                                        e
                                    ));
                                }
                            }
                        }
                    }
                }
            }
            Err(e) => {
                let count = consecutive_errors.entry(ssrc).or_insert(0);
                *count += 1;

                logger.error(format!(
                    "[DECODE] VP8 ERROR for SSRC {} ({}/{}): {:?}",
                    ssrc, count, MAX_CONSECUTIVE_ERRORS, e
                ));
            }
        }
    }

    logger.info("[THREAD] El thread decoder vp8 ha finalizado correctamente".to_string());
}
