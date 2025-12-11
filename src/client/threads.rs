use crate::{
    client::{
        call::{jitter_buffer::JitterBuffer, rtc_engine::EngineEvent},
        camera::{
            i420_to_rgb_vpx, rgb_to_i420, start_camera, CameraController, RgbFrame, VideoConfig,
        },
        packets::{
            network::NetworkPacket,
            rtp::{RtpPacket, RtpSession},
        },
        peer::{PeerInfo, PeerState, SharedPeerState},
        rtcp::{
            pli::PliPacket,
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
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use opus::{Application, Channels, Decoder as OpusDecoder, Encoder as OpusEncoder};
use std::{
    collections::HashMap,
    net::{SocketAddr, UdpSocket},
    num::NonZero,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, TrySendError}, // Importante: TrySendError
        Arc,
        Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use vpx_rs::{
    DecodedImageData, Decoder, DecoderConfig, Encoder, EncoderConfig, EncoderFrameFlags,
    EncodingDeadline, ImageFormat, Packet, RateControl, Timebase, YUVImageData,
};

pub struct JitterBufferConfig {
    pub jitter_delay_ms: u64,
    pub local_ssrc: u32,
    pub peer_state: SharedPeerState,
    pub sender_tx: Sender<(SocketAddr, NetworkPacket)>,
}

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
    force_keyframe: Arc<AtomicBool>,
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
            max_dist: 5,
        };

        Encoder::<u8>::new(config).expect("encoder")
    };

    for (frame_index, rgb_frame) in (0_i64..).zip(rgb_rx.into_iter()) {
        let yuv = rgb_to_i420(&rgb_frame);

        let image = YUVImageData::<u8>::from_raw_data(
            ImageFormat::I420,
            cfg.width as usize,
            cfg.height as usize,
            &yuv,
        )
        .unwrap();

        let packets = encoder
            .encode(
                frame_index,
                1,
                image,
                EncodingDeadline::Realtime,
                if frame_index == 0 || force_keyframe.swap(false, Ordering::Relaxed) {
                    logger.info("[VP8] Forzando Keyframe (PLI recibido)".to_string());
                    EncoderFrameFlags::FORCE_KF
                } else {
                    EncoderFrameFlags::empty()
                },
            )
            .unwrap();

        for packet in packets {
            if let Packet::CompressedFrame(f) = packet {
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
        let chunks: Vec<&[u8]> = encoded_frame.chunks(cfg.payload_size).collect();
        let total = chunks.len();
        let timestamp = rtp_session.current_timestamp();
        let mut batch = Vec::with_capacity(total);

        for (i, chunk) in chunks.into_iter().enumerate() {
            let mut pkt = rtp_session.create_packet(chunk.to_vec());
            pkt.header.timestamp = timestamp;
            pkt.header.marker = i == total - 1;
            batch.push(pkt);
        }

        rtp_session.advance_timestamp(cfg.rtp_timestamp_step());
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
    rtp_video_tx: Sender<(SocketAddr, Vec<u8>)>,
    rtp_audio_tx: Sender<(SocketAddr, Vec<u8>)>,
    rtcp_tx: Sender<(SocketAddr, Vec<u8>)>,
    stun_tx: Sender<(SocketAddr, Vec<u8>)>,
    peer_state: SharedPeerState,
    logger: Logger,
) {
    for (addr, data) in route_rx {
        // ---------------- STUN ----------------
        if data.len() >= 20 {
            let c0 = data[0];
            let c1 = data[1];
            if (c0 == 0x01 || c0 == 0x00) && c1 == 0x01 {
                let _ = stun_tx.send((addr, data));
                continue;
            }
        }
        // ---------------- DTLS ----------------
        if !data.is_empty() && data[0] >= 20 && data[0] <= 63 {
            if let Ok(state) = peer_state.lock() {
                if let Some(peer) = state.get_peer_by_addr(&addr) {
                    if let Some(tx) = &peer.dtls_tx {
                        let _ = tx.send(data);
                    }
                }
            }
            continue;
        }
        // ---------------- RTCP ----------------
        if RtcpPacket::is_rtcp(&data) {
            let _ = rtcp_tx.send((addr, data));
            continue;
        }
        // ---------------- RTP (DEMUX AUDIO / VIDEO) ----------------
        if RtpPacket::is_rtp(&data) {
            if let Ok(rtp) = RtpPacket::from_bytes(&data) {
                match rtp.header.payload_type {
                    111 => {
                        // Opus → AUDIO
                        let _ = rtp_audio_tx.send((addr, data));
                    }
                    _ => {
                        // Todo lo demás → VIDEO
                        let _ = rtp_video_tx.send((addr, data));
                    }
                }
            } else {
                // Si no se puede parsear, lo mandamos a video para no romper compatibilidad
                let _ = rtp_video_tx.send((addr, data));
            }
            continue;
        }
        logger.info(format!("[Router] Paquete desconocido de {}", addr));
    }
    logger.info("[THREAD] Thread del router finalizado correctamente".to_string());
}

pub fn rtcp_sender_thread(
    running: Arc<AtomicBool>,
    peer_state: SharedPeerState,
    local_stats: Arc<Mutex<LocalRtcpStats>>,
    sender_tx: Sender<(SocketAddr, NetworkPacket)>,
    rtp_session: Arc<RtpSession>,
    _logger: Logger,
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
        let _send_sr = stats.packets_sent > 0;

        for peer in peers {
            let report_blocks = build_reception_reports(&peer);

            // 1. SIEMPRE enviamos RR
            if !report_blocks.is_empty() {
                let rr = RrPacket {
                    header: RtcpHeader {
                        version: 2,
                        padding: false,
                        report_count: report_blocks.len() as u8,
                        packet_type: RtcpPacketType::Rr,
                        length: 0,
                    },
                    ssrc: local_ssrc,
                    reports: report_blocks.clone(),
                };

                let _ = sender_tx.send((peer.remote_addr, NetworkPacket::Rtcp(RtcpPacket::Rr(rr))));
            }

            // 2. SOLO enviamos SR si efectivamente somos sender
            if stats.packets_sent > 0 {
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
            }
        }
    }
}

pub fn rtcp_handler_thread(
    rtcp_rx: Receiver<(SocketAddr, Vec<u8>)>,
    peer_state: SharedPeerState,
    event_tx: Sender<EngineEvent>,
    logger: Logger,
    force_keyframe: Arc<AtomicBool>,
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
                    // 1) intentamos por SSRC primero
                    if let Some(peer) = state.peers.values_mut().find(|p| p.ssrcs.contains(&ssrc)) {
                        peer.is_active = false;
                        peer.last_seen = Instant::now();
                        let _ = event_tx.send(EngineEvent::Bye(ssrc));
                        continue;
                    }

                    // 2) fallback por dirección
                    if let Some(peer) = state.get_peer_by_addr_mut(&addr) {
                        peer.is_active = false;
                        peer.last_seen = Instant::now();
                        // si tenía algún ssrc conocido, avisamos el primero (si existe)
                        if let Some(&some_ssrc) = peer.ssrcs.iter().next() {
                            let _ = event_tx.send(EngineEvent::Bye(some_ssrc));
                        }
                    }
                }
            }

            RtcpPacket::Sr(sr) => {
                if let Ok(mut state) = peer_state.lock() {
                    if let Some(peer) = state.get_peer_by_addr_mut(&addr) {
                        let sender_ssrc = sr.ssrc;

                        // Aseguramos que exista una entrada RemoteRtcpStats para este SSRC
                        let stats = peer.remote_stats.entry(sender_ssrc).or_insert_with(|| {
                            RemoteRtcpStats {
                                base_seq: 0,
                                highest_seq: 0,
                                packets_received: 0,
                                cumulative_lost: 0,
                                jitter: 0,
                                transit: 0,
                                last_sr_ntp: 0,
                                last_sr_arrival: Instant::now(),
                                clock_rate: 90_000, // por defecto video, si detecta audio ajustar a 48_000
                                first_arrival: Instant::now(),
                                first_rtp_timestamp: 0,
                            }
                        });

                        // Actualizamos información del SR
                        stats.last_sr_ntp = (sr.sender_info.ntp_timestamp >> 16) as u32;
                        stats.last_sr_arrival = Instant::now();

                        logger.info(format!(
                            "[RTCP] SR recibido de {}: jitter ~ {:.2} ms, lost={}, highest_seq={}",
                            addr,
                            (stats.jitter as f64 / stats.clock_rate as f64) * 1000.0,
                            stats.cumulative_lost,
                            stats.highest_seq,
                        ));

                        let jitter_ms = (stats.jitter as f64 / stats.clock_rate as f64) * 1000.0;

                        let media = if stats.clock_rate == 48_000 {
                            crate::client::call::rtc_engine::RtcpMediaKind::Audio
                        } else {
                            crate::client::call::rtc_engine::RtcpMediaKind::Video
                        };

                        let _ = event_tx.send(EngineEvent::RtcpStats(
                            crate::client::call::rtc_engine::RtcpStats {
                                fraction_lost: 0,
                                cumulative_lost: stats.cumulative_lost,
                                highest_seq: stats.highest_seq,
                                jitter_ms,
                                source: crate::client::call::rtc_engine::RtcpSource::Sr,
                                media,
                            },
                        ));
                    }
                }
            }

            RtcpPacket::Rr(rr) => {
                if let Ok(mut state) = peer_state.lock() {
                    if let Some(peer) = state.get_peer_by_addr_mut(&addr) {
                        for report in &rr.reports {
                            let report_ssrc = report.ssrc;

                            // Aseguramos que exista RemoteRtcpStats para el SSRC del reporte
                            let stats = peer.remote_stats.entry(report_ssrc).or_insert_with(|| {
                                RemoteRtcpStats {
                                    base_seq: 0,
                                    highest_seq: report.highest_seq,
                                    packets_received: 0,
                                    cumulative_lost: report.cumulative_lost,
                                    jitter: report.jitter,
                                    transit: 0,
                                    last_sr_ntp: 0,
                                    last_sr_arrival: Instant::now(),
                                    clock_rate: 90_000, // fallback: video 90k, si detects audio ajustar a 48_000
                                    first_arrival: Instant::now(),
                                    first_rtp_timestamp: 0,
                                }
                            });

                            // Actualizamos campos a partir del RR
                            stats.jitter = report.jitter;
                            stats.cumulative_lost = report.cumulative_lost;
                            stats.highest_seq = report.highest_seq;

                            // Calculamos jitter en ms usando el clock_rate guardado
                            let jitter_ms =
                                (report.jitter as f64 / stats.clock_rate as f64) * 1000.0;

                            let media = if stats.clock_rate == 48_000 {
                                crate::client::call::rtc_engine::RtcpMediaKind::Audio
                            } else {
                                crate::client::call::rtc_engine::RtcpMediaKind::Video
                            };

                            let _ = event_tx.send(EngineEvent::RtcpStats(
                                crate::client::call::rtc_engine::RtcpStats {
                                    fraction_lost: report.fraction_lost,
                                    cumulative_lost: report.cumulative_lost,
                                    highest_seq: report.highest_seq,
                                    jitter_ms,
                                    source: crate::client::call::rtc_engine::RtcpSource::Rr,
                                    media,
                                },
                            ));
                        }
                    }
                }
            }

            RtcpPacket::Pli(pli) => {
                logger.info(format!(
                    "[RTCP] PLI recibido de {:?} (Sender SSRC: {}, Media SSRC: {})",
                    addr, pli.sender_ssrc, pli.media_ssrc
                ));
                // Avisamos al encoder que genere un Keyframe pronto
                force_keyframe.store(true, Ordering::Relaxed);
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
        if data.len() >= 20 && data[0] == 0x00 && data[1] == 0x01 {
            let mut response = Vec::new();
            response.extend_from_slice(&[0x01, 0x01, 0x00, 0x00]);
            response.extend_from_slice(&data[4..20]);
            if socket.send_to(&response, addr).is_ok() {
                if let Ok(mut state) = peer_state.lock() {
                    activate_peer(&mut state, &addr);
                }
            }
            continue;
        } else if data.len() >= 20 && data[0] == 0x01 && data[1] == 0x01 {
            let state_result = peer_state.lock();
            if let Ok(state) = state_result {
                if let Some(ref stun_tx) = state.stun_tx {
                    let _ = stun_tx.send(data.clone());
                }
            }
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
        // --- Parse RTP ---
        let mut pkt = match RtpPacket::from_bytes(&data) {
            Ok(p) => p,
            Err(_) => continue,
        };

        let ssrc = pkt.header.ssrc;
        let seq = pkt.header.sequence_number;
        let timestamp = pkt.header.timestamp;
        let arrival = Instant::now();

        {
            let mut r = remote_ssrc.lock().unwrap();
            if r.is_none() {
                *r = Some(ssrc);
                logger.info(format!("[RTP] SSRC remoto asignado: {}", ssrc));
            }
        }

        // --- Actualizar estado del peer ---
        {
            let mut state = peer_state.lock().unwrap();

            if let Some(peer) = state.get_peer_by_addr_mut(&addr) {
                peer.ssrcs.insert(ssrc);

                // Asegurar entrada en remote_stats para este SSRC
                let stats = peer
                    .remote_stats
                    .entry(ssrc)
                    .or_insert_with(|| RemoteRtcpStats {
                        base_seq: seq as u32,
                        highest_seq: seq as u32,
                        packets_received: 0,
                        cumulative_lost: 0,
                        jitter: 0,
                        transit: 0,
                        last_sr_ntp: 0,
                        last_sr_arrival: arrival,
                        clock_rate: 90_000, // VIDEO
                        first_arrival: arrival,
                        first_rtp_timestamp: timestamp,
                    });

                // Actualizar estadísticas RTP → RTCP
                update_remote_rtcp_stats(stats, seq, timestamp, arrival);

                // --- SRTP ---
                if let Ok(mut ctx_opt) = peer.srtp_context.lock() {
                    if let Some(ctx) = ctx_opt.as_mut() {
                        let header_bytes = pkt.header.to_bytes();
                        if ctx.unprotect(&mut pkt.payload, &header_bytes).is_err() {
                            logger.error("[SRTP] ERROR al desencriptar paquete RTP".to_string());
                            continue;
                        }
                    }
                }
            }
        }

        let _ = jitter_tx.send((ssrc, pkt));
    }

    logger.info("[THREAD] Thread rtp_handler finalizado".to_string());
}

pub fn jitter_buffer_thread(
    rtp_in: Receiver<(u32, RtpPacket)>,
    frame_tx: SyncSender<(u32, Vec<u8>, bool)>,
    running: Arc<AtomicBool>,
    logger: Logger,
    config: JitterBufferConfig,
) {
    let mut buffer = JitterBuffer::new(config.jitter_delay_ms);
    let mut cleanup_counter = 0;
    const CLEANUP_INTERVAL: u32 = 200;

    logger.info(format!(
        "[THREAD] Jitter Buffer iniciado (Buffer: {}ms)",
        config.jitter_delay_ms
    ));

    while running.load(Ordering::SeqCst) {
        match rtp_in.recv_timeout(Duration::from_millis(5)) {
            Ok((ssrc, pkt)) => {
                buffer.insert(ssrc, pkt);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                logger.info(
                    "[JITTER] Canal RTP desconectado (Router murió), finalizando".to_string(),
                );
                break;
            }
        }

        while let Some((ssrc, frame, is_discontinuous)) = buffer.get_frame_ready() {
            // Si hubo discontinuidad, enviamos PLI
            if is_discontinuous {
                logger.info(format!(
                    "[JITTER] Discontinuidad detectada SSRC {}, enviando PLI",
                    ssrc
                ));

                // Buscar el peer dueño de este SSRC
                let mut addr_to_send = None;

                if let Ok(state) = config.peer_state.lock() {
                    for peer in state.peers.values() {
                        if peer.ssrcs.contains(&ssrc) {
                            addr_to_send = Some(peer.remote_addr);
                            break;
                        }
                    }
                }

                // Enviar PLI si encontramos peer
                if let Some(addr) = addr_to_send {
                    let pli = PliPacket::new(config.local_ssrc, ssrc);
                    let _ = config
                        .sender_tx
                        .send((addr, NetworkPacket::Rtcp(RtcpPacket::Pli(pli))));
                }
            }

            // Mandar frame al decoder
            match frame_tx.try_send((ssrc, frame, is_discontinuous)) {
                Ok(_) => {}

                Err(TrySendError::Full(_)) => {
                    logger.info("[JITTER WARN] Decoder lento/lleno, droppeando frame".to_string());
                }

                Err(TrySendError::Disconnected(_)) => {
                    logger.error(
                        "[JITTER CRITICAL] Decoder desconectado, finalizando hilo".to_string(),
                    );
                    return;
                }
            }
        }

        // Limpieza periódica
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

    logger.info("[THREAD] El thread jitter buffer terminó correctamente".to_string());
}

pub fn vp8_decoder_thread(
    frame_rx: Receiver<(u32, Vec<u8>, bool)>,
    decoders: Arc<Mutex<HashMap<u32, Decoder>>>,
    ui_tx_remote: SyncSender<RgbFrame>,
    remote_ssrc: Arc<Mutex<Option<u32>>>,
    logger: Logger,
    video_config: VideoConfig,
) {
    let cfg = video_config;
    let mut consecutive_errors: HashMap<u32, u32> = HashMap::new();
    let mut waiting_for_keyframe: HashMap<u32, bool> = HashMap::new();

    let mut dropped_deltas_count: HashMap<u32, u32> = HashMap::new();
    const MAX_CONSECUTIVE_ERRORS: u32 = 10;

    for (ssrc, frame_data, is_discontinuity) in frame_rx {
        {
            let r = remote_ssrc.lock().unwrap();
            if Some(ssrc) != *r {
                continue;
            }
        }

        let is_keyframe = !frame_data.is_empty() && (frame_data[0] & 1) == 0;

        if is_discontinuity {
            if is_keyframe {
                logger.info(format!(
                    "[DECODE] Discontinuidad superada con Keyframe (SSRC {})",
                    ssrc
                ));
                waiting_for_keyframe.insert(ssrc, false);
                dropped_deltas_count.insert(ssrc, 0);
            } else {
                if !*waiting_for_keyframe.get(&ssrc).unwrap_or(&false) {
                    logger.info(format!(
                        "[DECODE] HUECO DETECTADO. Entrando en MODO PÁNICO (Congelando UI) SSRC {}",
                        ssrc
                    ));
                }
                waiting_for_keyframe.insert(ssrc, true);
                continue;
            }
        }

        let should_wait = *waiting_for_keyframe.get(&ssrc).unwrap_or(&false);

        if should_wait {
            if is_keyframe {
                logger.info(format!(
                    "[DECODE] Keyframe recibido. Video restaurado SSRC {}",
                    ssrc
                ));
                waiting_for_keyframe.insert(ssrc, false);
                dropped_deltas_count.insert(ssrc, 0);
            } else {
                let count = dropped_deltas_count.entry(ssrc).or_insert(0);
                *count += 1;
                if (*count).is_multiple_of(60) {
                    logger.info(format!(
                        "[DECODE STATUS] Esperando Keyframe... {} Deltas ignorados (SSRC {})",
                        count, ssrc
                    ));
                }
                continue;
            }
        }

        let mut map = decoders.lock().unwrap();

        if let Some(&error_count) = consecutive_errors.get(&ssrc) {
            if error_count >= MAX_CONSECUTIVE_ERRORS {
                logger.info(format!("[DECODE] Reiniciando decoder SSRC {}", ssrc));
                map.remove(&ssrc);
                consecutive_errors.remove(&ssrc);
                waiting_for_keyframe.insert(ssrc, true);
                continue;
            }
        }

        let decoder = map.entry(ssrc).or_insert_with(|| {
            logger.info(format!("[DECODE] Decoder VP8 iniciado SSRC {}", ssrc));
            Decoder::new(DecoderConfig::new(
                vpx_rs::dec::CodecId::VP8,
                cfg.width,
                cfg.height,
            ))
            .expect("Fallo crítico creando decoder")
        });

        match decoder.decode(&frame_data) {
            Ok(mut frames) => {
                consecutive_errors.insert(ssrc, 0);
                if let Some(decoded) = frames.next() {
                    if decoded.width() != cfg.width || decoded.height() != cfg.height {
                        logger.error("[DECODE WARN] Dimensiones inválidas.".to_string());
                        waiting_for_keyframe.insert(ssrc, true);
                        continue;
                    }

                    if let DecodedImageData::Data8b(data) = decoded.data() {
                        let rgb = i420_to_rgb_vpx(&data, ssrc);
                        match ui_tx_remote.try_send(rgb) {
                            Ok(_) => {}
                            Err(e) => {
                                if !matches!(e, TrySendError::Full(_)) {
                                    logger.error(format!("[UI] Canal cerrado: {:?}", e));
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
                    "[DECODE ERROR] Frame corrupto ({:?}). Congelando.",
                    e
                ));
                waiting_for_keyframe.insert(ssrc, true);
            }
        }
    }
    logger.info("[THREAD] Decoder thread finalizado".to_string());
}

//* Audio */
// Captura de micrófono → PCM i16
pub fn audio_capture_thread(
    running: Arc<AtomicBool>,
    audio_muted: Arc<AtomicBool>,
    pcm_tx: Sender<Vec<i16>>,
    logger: Logger,
) {
    std::thread::spawn(move || {
        let host = cpal::default_host();
        let device = match host.default_input_device() {
            Some(d) => d,
            None => {
                logger.error("[AUDIO] No input device".to_string());
                return;
            }
        };

        let config = device
            .default_input_config()
            .expect("No se pudo obtener config de audio");

        let running_cl = running.clone();

        let stream = device
            .build_input_stream(
                &config.into(),
                move |data: &[i16], _| {
                    if running.load(Ordering::SeqCst) && !audio_muted.load(Ordering::SeqCst) {
                        let _ = pcm_tx.send(data.to_vec());
                    }
                },
                move |err| {
                    eprintln!("[AUDIO] input error: {:?}", err);
                },
                None,
            )
            .expect("No se pudo crear stream de audio");

        stream.play().unwrap();

        while running_cl.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(50));
        }
    });
}

// Opus encoder thread
pub fn opus_encoder_thread(pcm_rx: Receiver<Vec<i16>>, opus_tx: Sender<Vec<u8>>, logger: Logger) {
    std::thread::spawn(move || {
        let mut encoder = OpusEncoder::new(48_000, Channels::Mono, Application::Voip)
            .expect("No se pudo crear encoder Opus");

        const FRAME_SIZE: usize = 960;

        let mut pcm_buffer: Vec<i16> = Vec::new();

        for pcm in pcm_rx {
            pcm_buffer.extend_from_slice(&pcm);

            while pcm_buffer.len() >= FRAME_SIZE {
                let frame: Vec<i16> = pcm_buffer.drain(..FRAME_SIZE).collect();

                let mut output = vec![0u8; 4000];
                match encoder.encode(&frame, &mut output) {
                    Ok(len) => {
                        output.truncate(len);
                        let _ = opus_tx.send(output);
                    }
                    Err(e) => {
                        logger.error(format!("[OPUS] Error: {:?}", e));
                    }
                }
            }
        }
    });
}

//  Packetizer RTP para AUDIO
pub fn rtp_audio_packetizer_thread(
    opus_rx: Receiver<Vec<u8>>,
    rtp_tx: Sender<Vec<RtpPacket>>,
    rtp_session: Arc<RtpSession>,
    audio_muted: Arc<AtomicBool>,
    logger: Logger,
) {
    std::thread::spawn(move || {
        const FRAME_SAMPLES: u32 = 960; // 20ms @ 48kHz

        for opus in opus_rx {
            if audio_muted.load(Ordering::SeqCst) {
                continue;
            }

            let mut pkt = rtp_session.create_packet(opus);

            pkt.header.payload_type = 111; // Opus
            pkt.header.marker = true;
            pkt.header.timestamp = rtp_session.current_timestamp();

            rtp_session.advance_timestamp(FRAME_SAMPLES);

            let _ = rtp_tx.send(vec![pkt]);
        }

        logger.info("[AUDIO] RTP Audio packetizer detenido".to_string());
    });
}

// RTP -> Opus
pub fn rtp_handler_thread_audio(
    rtp_rx: Receiver<(SocketAddr, Vec<u8>)>,
    opus_tx: Sender<Vec<u8>>,
    peer_state: SharedPeerState,
    logger: Logger,
) {
    std::thread::spawn(move || {
        for (addr, data) in rtp_rx {
            let mut pkt = match RtpPacket::from_bytes(&data) {
                Ok(p) => p,
                Err(_) => continue,
            };

            let ssrc = pkt.header.ssrc;
            let seq = pkt.header.sequence_number;
            let timestamp = pkt.header.timestamp;
            let arrival = Instant::now();

            // Registro de RTCP stats (AUDIO clock=48k) y asociación SSRC -> peer
            if let Ok(mut state) = peer_state.lock() {
                if let Some(peer) = state.get_peer_by_addr_mut(&addr) {
                    // registrar SSRC en el peer
                    peer.ssrcs.insert(ssrc);

                    // Inicializar/obtener stats para este SSRC (audio => 48k)
                    let stats = peer
                        .remote_stats
                        .entry(ssrc)
                        .or_insert_with(|| RemoteRtcpStats {
                            base_seq: seq as u32,
                            highest_seq: seq as u32,
                            packets_received: 0,
                            cumulative_lost: 0,
                            jitter: 0,
                            transit: 0,
                            last_sr_ntp: 0,
                            last_sr_arrival: arrival,
                            clock_rate: 48_000,
                            first_arrival: arrival,
                            first_rtp_timestamp: timestamp,
                        });

                    // Actualizar stats
                    update_remote_rtcp_stats(stats, seq, timestamp, arrival);

                    // SRTP unprotect
                    if let Ok(mut ctx_opt) = peer.srtp_context.lock() {
                        if let Some(ctx) = ctx_opt.as_mut() {
                            let header_bytes = pkt.header.to_bytes();
                            if ctx.unprotect(&mut pkt.payload, &header_bytes).is_err() {
                                logger.error("[AUDIO] Error SRTP unprotect".to_string());
                                continue;
                            }
                        }
                    }
                }
            }

            // Entregar payload al decoder de Opus
            if opus_tx.send(pkt.payload).is_err() {
                logger.error("[AUDIO] Decoder desconectado, saliendo del thread".to_string());
                break;
            }
        }

        logger.info("[AUDIO] RTP audio handler detenido".to_string());
    });
}

// Opus -> PCM
pub fn opus_decoder_thread(opus_rx: Receiver<Vec<u8>>, pcm_tx: Sender<Vec<i16>>, logger: Logger) {
    std::thread::spawn(move || {
        let mut decoder = OpusDecoder::new(48_000, Channels::Mono) // 44_100 hz para probar
            .expect("No se pudo crear decoder Opus");

        let mut output = vec![0i16; 1920];

        for opus in opus_rx {
            match decoder.decode(&opus, &mut output, false) {
                Ok(len) => {
                    let pcm = output[..len].to_vec();
                    let _ = pcm_tx.send(pcm);
                }
                Err(e) => {
                    logger.error(format!("[OPUS] Decode error: {:?}", e));
                }
            }
        }

        logger.info("[AUDIO] Opus decoder detenido".to_string());
    });
}

// PCM -> Parlantes
pub fn audio_playback_thread(pcm_rx: Receiver<Vec<i16>>, running: Arc<AtomicBool>, logger: Logger) {
    std::thread::spawn(move || {
        let host = cpal::default_host();
        let device = match host.default_output_device() {
            Some(d) => d,
            None => {
                logger.error("[AUDIO] No output device".to_string());
                return;
            }
        };

        let config = device
            .default_output_config()
            .expect("No se pudo obtener config salida");

        let running_cl = running.clone();
        let mut playback_buffer: Vec<i16> = Vec::new();

        let stream = device
            .build_output_stream(
                &config.into(),
                move |data: &mut [i16], _| {
                    if !running_cl.load(Ordering::SeqCst) {
                        for s in data.iter_mut() {
                            *s = 0;
                        }
                        return;
                    }

                    while let Ok(pcm) = pcm_rx.try_recv() {
                        playback_buffer.extend_from_slice(&pcm);
                    }

                    let n = data.len().min(playback_buffer.len());

                    data[..n].copy_from_slice(&playback_buffer[..n]);

                    for s in data[n..].iter_mut() {
                        *s = 0;
                    }

                    playback_buffer.drain(..n);
                },
                move |err| {
                    eprintln!("[AUDIO] output error: {:?}", err);
                },
                None,
            )
            .unwrap();

        stream.play().unwrap();

        while running.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(50));
        }
    });
}
