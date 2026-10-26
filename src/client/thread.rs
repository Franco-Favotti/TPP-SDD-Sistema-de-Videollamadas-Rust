use crate::{
    client::{
        call::rtc_engine::EngineEvent,
        packets::{
            network::NetworkPacket,
            rtp::{RtpPacket, RtpSession},
        },
        peer::{PeerId, PeerInfo, PeerState, SharedPeerState},
        rtcp::{
            packet::{
                build_reception_reports, now_ntp, update_remote_rtcp_stats, ReceptionReportBlock,
                RtcpHeader, RtcpPacket, RtcpPacketType,
            },
            rr::{RemoteRtcpStats, RrPacket},
            sr::{LocalRtcpStats, RtcpSenderInfo, SrPacket},
        },
    },
    logger::Logger,
    sync_utils::secure_lock,
};
use std::{
    collections::HashMap,
    net::{SocketAddr, UdpSocket},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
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

pub fn rtp_sender_thread(
    receiver: Receiver<(SocketAddr, NetworkPacket)>,
    socket: Arc<UdpSocket>,
    local_stats: Arc<Mutex<LocalRtcpStats>>,
    logger: Logger,
) {
    use std::collections::VecDeque;
    use std::sync::mpsc;

    let (sctp_internal_tx, sctp_internal_rx) =
        mpsc::sync_channel::<(SocketAddr, NetworkPacket)>(2000);

    // Thread dedicado exclusivamente a SCTP

    {
        let socket_sctp = socket.clone();
        let logger_sctp = logger.clone();

        thread::spawn(move || {
            let mut sctp_sent = 0u64;
            let mut sctp_failed = 0u64;

            logger_sctp.info("[SCTP SENDER] Thread dedicado iniciado".to_string());

            for (addr, packet) in sctp_internal_rx {
                let bytes = packet.to_bytes();

                match socket_sctp.send_to(&bytes, addr) {
                    Ok(_) => {
                        sctp_sent += 1;
                        if sctp_sent.is_multiple_of(500) {
                            logger_sctp
                                .info(format!("[SCTP SENDER] {} chunks enviados", sctp_sent));
                        }
                    }
                    Err(e) => {
                        sctp_failed += 1;
                        if sctp_failed % 50 == 1 {
                            logger_sctp.error(format!(
                                "[SCTP SENDER] Error enviando chunk: {} \
                                 (fallos acumulados: {})",
                                e, sctp_failed
                            ));
                        }
                    }
                }
            }

            logger_sctp.info(format!(
                "[SCTP SENDER] Thread finalizado — \
                 enviados={}, fallos={}",
                sctp_sent, sctp_failed
            ));
        });
    }

    // Thread principal: solo maneja RTCP, Audio y Video

    let mut rtcp_queue: VecDeque<(SocketAddr, NetworkPacket)> = VecDeque::new();
    let mut audio_queue: VecDeque<(SocketAddr, NetworkPacket)> = VecDeque::new();
    let mut video_queue: VecDeque<(SocketAddr, NetworkPacket)> = VecDeque::new();

    const MAX_RTCP: usize = 50;
    const MAX_AUDIO: usize = 100;
    const MAX_VIDEO: usize = 300;

    const BUDGET_RTCP: usize = 5;
    const BUDGET_AUDIO: usize = 15;
    const BUDGET_VIDEO: usize = 15;

    let mut audio_dropped = 0u64;
    let mut video_dropped = 0u64;
    let mut sctp_blocked = 0u64;
    let mut stats_counter = 0u64;

    for (addr, packet) in &receiver {
        match &packet {
            NetworkPacket::Rtcp(_) => {
                if rtcp_queue.len() >= MAX_RTCP {
                    rtcp_queue.pop_front(); // descartar el más viejo
                }
                rtcp_queue.push_back((addr, packet));
            }

            NetworkPacket::Rtp(rtp) => {
                if rtp.header.payload_type == 111 {
                    // Audio: descartar frame viejo si cola llena
                    if audio_queue.len() >= MAX_AUDIO {
                        audio_queue.pop_front();
                        audio_dropped += 1;
                        if audio_dropped % 50 == 1 {
                            logger.error(format!(
                                "[SENDER] Audio: {} frames dropeados",
                                audio_dropped
                            ));
                        }
                    }
                    audio_queue.push_back((addr, packet));
                } else {
                    // Video: descartar si cola llena
                    if video_queue.len() >= MAX_VIDEO {
                        video_queue.pop_front();
                        video_dropped += 1;
                        if video_dropped % 100 == 1 {
                            logger.info(format!(
                                "[SENDER] Video: {} paquetes dropeados",
                                video_dropped
                            ));
                        }
                    }
                    video_queue.push_back((addr, packet));
                }
            }

            // consume continuamente.
            NetworkPacket::DataChannel(_) => match sctp_internal_tx.try_send((addr, packet)) {
                Ok(_) => {}

                Err(mpsc::TrySendError::Full((failed_addr, failed_packet))) => {
                    sctp_blocked += 1;

                    logger.info(format!(
                        "[SENDER] SCTP cola llena, esperando \
                            (bloqueados: {})",
                        sctp_blocked
                    ));

                    thread::sleep(Duration::from_millis(2));

                    if let Err(e) = sctp_internal_tx.send((failed_addr, failed_packet)) {
                        logger.error(format!(
                            "[SENDER] SCTP chunk perdido definitivamente \
                                (bloqueados: {}): {:?}",
                            sctp_blocked, e
                        ));
                    }
                }

                Err(mpsc::TrySendError::Disconnected(_)) => {
                    logger.error("[SENDER] SCTP thread desconectado".to_string());
                }
            },
        }

        let mut sent_rtcp = 0;
        while sent_rtcp < BUDGET_RTCP {
            match rtcp_queue.pop_front() {
                Some((a, p)) => {
                    let bytes = p.to_bytes();
                    let _ = socket.send_to(&bytes, a);
                    sent_rtcp += 1;
                }
                None => break,
            }
        }

        let mut sent_audio = 0;
        while sent_audio < BUDGET_AUDIO {
            match audio_queue.pop_front() {
                Some((a, p)) => {
                    if let NetworkPacket::Rtp(ref rtp) = p {
                        if let Ok(mut stats) = local_stats.lock() {
                            stats.packets_sent = stats.packets_sent.wrapping_add(1);
                            stats.bytes_sent =
                                stats.bytes_sent.wrapping_add(rtp.payload.len() as u32);
                        }
                    }
                    let bytes = p.to_bytes();
                    let _ = socket.send_to(&bytes, a);
                    sent_audio += 1;
                }
                None => break,
            }
        }

        let mut sent_video = 0;
        while sent_video < BUDGET_VIDEO {
            match video_queue.pop_front() {
                Some((a, p)) => {
                    if let NetworkPacket::Rtp(ref rtp) = p {
                        if let Ok(mut stats) = local_stats.lock() {
                            stats.packets_sent = stats.packets_sent.wrapping_add(1);
                            stats.bytes_sent =
                                stats.bytes_sent.wrapping_add(rtp.payload.len() as u32);
                            stats.last_rtp_timestamp = rtp.header.timestamp;
                        }
                    }
                    let bytes = p.to_bytes();
                    let _ = socket.send_to(&bytes, a);
                    sent_video += 1;
                }
                None => break,
            }
        }

        stats_counter += 1;
        if stats_counter.is_multiple_of(2000) {
            let total = rtcp_queue.len() + audio_queue.len() + video_queue.len();

            if total > 30 || sctp_blocked > 0 {
                logger.info(format!(
                    "[SENDER] Colas → RTCP:{} Audio:{} Video:{} \
                     | SCTP bloqueados={} \
                     | Drop: audio={} video={}",
                    rtcp_queue.len(),
                    audio_queue.len(),
                    video_queue.len(),
                    sctp_blocked,
                    audio_dropped,
                    video_dropped,
                ));
            }

            if audio_queue.len() > 50 {
                logger.error(format!(
                    "[SENDER] Audio crítico: {} frames (~{}ms retraso)",
                    audio_queue.len(),
                    audio_queue.len() * 20
                ));
            }
        }

        if audio_queue.len() > 30 {
            // Audio muy acumulado: procesar sin pausa
            continue;
        } else if video_queue.len() > 200 {
            // Video saturado: pequeña pausa para dejar que
            // el encoder reduzca su tasa
            thread::sleep(Duration::from_micros(200));
        }
    }

    logger.info(format!(
        "[SENDER] Thread finalizado — \
         Audio drop={}, Video drop={}",
        audio_dropped, video_dropped
    ));
}

pub fn socket_reader_thread(
    running: Arc<AtomicBool>,
    socket: Arc<UdpSocket>,
    route_tx: Sender<(SocketAddr, Vec<u8>)>,
    logger: Logger,
) {
    let mut buf = [0u8; 65536];
    while running.load(Ordering::SeqCst) {
        match socket.recv_from(&mut buf) {
            Ok((n, addr)) => {
                let _ = route_tx.send((addr, buf[..n].to_vec()));
            }
            Err(e) => {
                if e.kind() == std::io::ErrorKind::WouldBlock {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                } else {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            }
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
            let state = secure_lock(&peer_state);
            state.get_active_peers().into_iter().cloned().collect()
        };

        if peers.is_empty() {
            continue;
        }

        let stats = secure_lock(&local_stats);
        let _send_sr = stats.packets_sent > 0;

        for mut peer in peers {
            // El reloj y el armado sobre el estado real se conectan en la task 2.5.
            let report_blocks = build_reception_reports(&mut peer, Duration::ZERO);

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

/// SSRC locales, para saber a qué medio se refiere un bloque de reporte del par (R14).
#[derive(Debug, Clone, Copy)]
pub struct LocalSsrcs {
    pub video: u32,
    pub audio: u32,
}

/// Todo lo que `process_rtcp` necesita del exterior, inyectado.
#[derive(Debug, Clone, Copy)]
pub struct RtcpContext {
    pub local: LocalSsrcs,
    /// Tiempo desde el inicio de la llamada.
    pub now: Duration,
    /// Llegada del paquete en NTP compacto (1/65536 s), para el RTT.
    pub arrival_compact: u32,
}

/// Efectos de procesar un paquete RTCP, que aplica el hilo.
#[derive(Default)]
pub struct RtcpOutcome {
    pub events: Vec<EngineEvent>,
    pub force_keyframe: bool,
    /// Peer que mandó un BYE; el hilo actualiza su `last_seen`.
    pub bye_peer: Option<PeerId>,
}

/// Procesa un paquete RTCP sobre el mapa de peers y devuelve sus efectos, sin I/O.
pub fn process_rtcp(
    packet: &RtcpPacket,
    addr: SocketAddr,
    peers: &mut HashMap<PeerId, PeerInfo>,
    ctx: &RtcpContext,
) -> RtcpOutcome {
    let mut out = RtcpOutcome::default();
    match packet {
        RtcpPacket::Bye(bye) => {
            let ssrc = bye.ssrc;
            // 1) intentamos por SSRC primero
            if let Some(peer) = peers.values_mut().find(|p| p.ssrcs.contains(&ssrc)) {
                peer.is_active = false;
                out.bye_peer = Some(peer.id.clone());
                out.events.push(EngineEvent::Bye(ssrc));
                return out;
            }

            // 2) fallback por dirección
            if let Some(peer) = peer_by_addr_mut(peers, &addr) {
                peer.is_active = false;
                out.bye_peer = Some(peer.id.clone());
                // si tenía algún ssrc conocido, avisamos el primero (si existe)
                if let Some(&some_ssrc) = peer.ssrcs.iter().next() {
                    out.events.push(EngineEvent::Bye(some_ssrc));
                }
            }
        }

        RtcpPacket::Sr(sr) => {
            if let Some(peer) = peer_by_addr_mut(peers, &addr) {
                // Aseguramos que exista una entrada RemoteRtcpStats para este SSRC
                let stats = peer
                    .remote_stats
                    .entry(sr.ssrc)
                    .or_insert_with(|| RemoteRtcpStats::new(0, 0, 90_000));

                // Actualizamos información del SR
                stats.last_sr_ntp = (sr.sender_info.ntp_timestamp >> 16) as u32;
                stats.last_sr_arrival = Instant::now();
                stats.last_sr_at = ctx.now;

                let jitter_ms = (stats.jitter as f64 / stats.clock_rate as f64) * 1000.0;

                let media = if stats.clock_rate == 48_000 {
                    crate::client::call::rtc_engine::RtcpMediaKind::Audio
                } else {
                    crate::client::call::rtc_engine::RtcpMediaKind::Video
                };

                out.events.push(EngineEvent::RtcpStats(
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

        RtcpPacket::Rr(rr) => {
            if let Some(peer) = peer_by_addr_mut(peers, &addr) {
                for report in &rr.reports {
                    // Aseguramos que exista RemoteRtcpStats para el SSRC del reporte
                    let stats = peer
                        .remote_stats
                        .entry(report.ssrc)
                        .or_insert_with(|| RemoteRtcpStats::new(0, 0, 90_000));

                    // Actualizamos campos a partir del RR
                    stats.jitter = report.jitter;
                    stats.cumulative_lost = report.cumulative_lost;
                    stats.highest_seq = report.highest_seq;

                    // Calculamos jitter en ms usando el clock_rate guardado
                    let jitter_ms = (report.jitter as f64 / stats.clock_rate as f64) * 1000.0;

                    let media = if stats.clock_rate == 48_000 {
                        crate::client::call::rtc_engine::RtcpMediaKind::Audio
                    } else {
                        crate::client::call::rtc_engine::RtcpMediaKind::Video
                    };

                    out.events.push(EngineEvent::RtcpStats(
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

        RtcpPacket::Pli(_) => {
            // Avisamos al encoder que genere un Keyframe pronto
            out.force_keyframe = true;
        }
    }
    out
}

/// Peer con esa dirección RTP o SCTP, como `PeerState::get_peer_by_addr_mut`.
fn peer_by_addr_mut<'a>(
    peers: &'a mut HashMap<PeerId, PeerInfo>,
    addr: &SocketAddr,
) -> Option<&'a mut PeerInfo> {
    peers
        .values_mut()
        .find(|p| p.remote_addr == *addr || p.sctp_remote_addr == Some(*addr))
}

/// Bloques del reporte de recepción para un peer y sus eventos de calidad de sentido recepción.
pub fn reception_report(
    peer: &mut PeerInfo,
    now: Duration,
) -> (Vec<ReceptionReportBlock>, Vec<EngineEvent>) {
    (build_reception_reports(peer, now), Vec::new())
}

pub fn rtcp_handler_thread(
    rtcp_rx: Receiver<(SocketAddr, Vec<u8>)>,
    peer_state: SharedPeerState,
    event_tx: Sender<EngineEvent>,
    logger: Logger,
    force_keyframe: Arc<AtomicBool>,
) {
    // Los SSRC locales y el reloj de la llamada se conectan en la task 2.5.
    let ctx = RtcpContext {
        local: LocalSsrcs { video: 0, audio: 0 },
        now: Duration::ZERO,
        arrival_compact: 0,
    };
    for (addr, data) in rtcp_rx {
        let packet = RtcpPacket::from_bytes(&data, &logger);
        match &packet {
            RtcpPacket::Bye(bye) => logger.info(format!(
                "[RTCP] BYE recibido desde {:?} (ssrc {})",
                addr, bye.ssrc
            )),
            RtcpPacket::Pli(pli) => logger.info(format!(
                "[RTCP] PLI recibido de {:?} (Sender SSRC: {}, Media SSRC: {})",
                addr, pli.sender_ssrc, pli.media_ssrc
            )),
            _ => {}
        }

        let outcome = match peer_state.lock() {
            Ok(mut state) => {
                let outcome = process_rtcp(&packet, addr, &mut state.peers, &ctx);
                if let Some(id) = &outcome.bye_peer {
                    if let Some(peer) = state.peers.get_mut(id) {
                        peer.last_seen = Instant::now();
                    }
                }
                outcome
            }
            Err(_) => continue,
        };

        for event in outcome.events {
            if let EngineEvent::RtcpStats(stats) = &event {
                if stats.source == crate::client::call::rtc_engine::RtcpSource::Sr {
                    logger.info(format!(
                        "[RTCP] SR recibido de {}: jitter ~ {:.2} ms, lost={}, highest_seq={}",
                        addr, stats.jitter_ms, stats.cumulative_lost, stats.highest_seq,
                    ));
                }
            }
            let _ = event_tx.send(event);
        }
        if outcome.force_keyframe {
            force_keyframe.store(true, Ordering::Relaxed);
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
            let mut r = secure_lock(&remote_ssrc);
            if r.is_none() {
                *r = Some(ssrc);
                logger.info(format!("[RTP] SSRC remoto asignado: {}", ssrc));
            }
        }

        // --- Actualizar estado del peer ---
        {
            let mut state = secure_lock(&peer_state);

            if let Some(peer) = state.get_peer_by_addr_mut(&addr) {
                peer.ssrcs.insert(ssrc);

                // Asegurar entrada en remote_stats para este SSRC
                let stats = peer
                    .remote_stats
                    .entry(ssrc)
                    .or_insert_with(|| RemoteRtcpStats::new(seq as u32, timestamp, 90_000));

                // Actualizar estadísticas RTP → RTCP
                update_remote_rtcp_stats(stats, seq, timestamp, arrival);

                // --- SRTP ---
                if let Ok(mut ctx_opt) = peer.srtp_recv.lock() {
                    if let Some(ctx) = ctx_opt.as_mut() {
                        let header_bytes = pkt.header.to_bytes();
                        if ctx.unprotect_rtp(&mut pkt.payload, &header_bytes).is_err() {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::{
        call::rtc_engine::{CallQualityEvent, QualityDirection, RtcpMediaKind},
        rtcp::{bye::ByePacket, pli::PliPacket, sr::RtcpSenderInfo},
    };
    use std::net::{IpAddr, Ipv4Addr};

    const SSRC_VIDEO_LOCAL: u32 = 1111;
    const SSRC_AUDIO_LOCAL: u32 = 1112;
    const SSRC_BOB: u32 = 2222;
    const LSR_1S: u32 = 0x0001_0000;
    const DLSR_MEDIO_S: u32 = 0x0000_8000;
    const LLEGADA_1_75S: u32 = 0x0001_C000;

    fn bob_id() -> PeerId {
        PeerId("bob".to_string())
    }

    fn bob_addr() -> SocketAddr {
        SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 2)), 5000)
    }

    /// Mapa de peers con bob, armado a mano: sin `PeerState`, sockets ni reloj real.
    fn peers_con_bob() -> HashMap<PeerId, PeerInfo> {
        let mut bob = PeerInfo::new(bob_id(), bob_addr(), "bob".to_string());
        bob.is_active = true;
        bob.ssrcs.insert(SSRC_BOB);
        let mut peers = HashMap::new();
        peers.insert(bob_id(), bob);
        peers
    }

    fn bob(peers: &mut HashMap<PeerId, PeerInfo>) -> &mut PeerInfo {
        peers.get_mut(&bob_id()).expect("bob está en el mapa")
    }

    fn ctx() -> RtcpContext {
        RtcpContext {
            local: LocalSsrcs {
                video: SSRC_VIDEO_LOCAL,
                audio: SSRC_AUDIO_LOCAL,
            },
            now: Duration::from_secs(10),
            arrival_compact: LLEGADA_1_75S,
        }
    }

    fn bloque(
        ssrc: u32,
        fraction_lost: u8,
        jitter: u32,
        lsr: u32,
        dlsr: u32,
    ) -> ReceptionReportBlock {
        ReceptionReportBlock {
            ssrc,
            fraction_lost,
            cumulative_lost: 0,
            highest_seq: 0,
            jitter,
            lsr,
            dlsr,
        }
    }

    fn rr_de_bob_packet(reports: Vec<ReceptionReportBlock>) -> RrPacket {
        RrPacket {
            header: RtcpHeader {
                version: 2,
                padding: false,
                report_count: reports.len() as u8,
                packet_type: RtcpPacketType::Rr,
                length: 0,
            },
            ssrc: SSRC_BOB,
            reports,
        }
    }

    fn rr_de_bob(reports: Vec<ReceptionReportBlock>) -> RtcpPacket {
        RtcpPacket::Rr(rr_de_bob_packet(reports))
    }

    fn rr_bob_background() -> RtcpPacket {
        rr_de_bob(vec![bloque(
            SSRC_VIDEO_LOCAL,
            26,
            4050,
            LSR_1S,
            DLSR_MEDIO_S,
        )])
    }

    fn sr_de_bob(ntp_timestamp: u64) -> RtcpPacket {
        RtcpPacket::Sr(SrPacket {
            header: RtcpHeader {
                version: 2,
                padding: false,
                report_count: 0,
                packet_type: RtcpPacketType::Sr,
                length: 0,
            },
            ssrc: SSRC_BOB,
            sender_info: RtcpSenderInfo {
                ntp_timestamp,
                rtp_timestamp: 0,
                packet_count: 0,
                octet_count: 0,
            },
            reports: vec![],
        })
    }

    fn calidad(events: &[EngineEvent]) -> Vec<&CallQualityEvent> {
        events
            .iter()
            .filter_map(|e| match e {
                EngineEvent::CallQuality(q) => Some(q),
                _ => None,
            })
            .collect()
    }

    fn cuenta_rtcp_stats(events: &[EngineEvent]) -> usize {
        events
            .iter()
            .filter(|e| matches!(e, EngineEvent::RtcpStats(_)))
            .count()
    }

    fn cerca(valor: f64, esperado: f64, tolerancia: f64) -> bool {
        (valor - esperado).abs() < tolerancia
    }

    #[test]
    fn calidad_2_1_rr_del_par_emite_calidad_de_envio() {
        let mut peers = peers_con_bob();
        let out = process_rtcp(&rr_bob_background(), bob_addr(), &mut peers, &ctx());

        let q = calidad(&out.events);
        assert_eq!(q.len(), 1, "exactamente un evento de calidad");
        assert_eq!(q[0].direction, QualityDirection::Envio);
        assert_eq!(q[0].media, RtcpMediaKind::Video);
        assert!(cerca(q[0].sample.loss_pct(), 10.15625, 0.01));
        assert!(cerca(q[0].sample.jitter_ms(), 45.0, 1e-6));
        let rtt = q[0].sample.rtt_ms().expect("hay RTT");
        assert!(cerca(rtt, 250.0, 1e-6));

        // Un bloque sobre un SSRC que no es nuestro no suma eventos de calidad ni RtcpStats.
        let mut peers = peers_con_bob();
        let rr = rr_de_bob(vec![
            bloque(SSRC_VIDEO_LOCAL, 26, 4050, LSR_1S, DLSR_MEDIO_S),
            bloque(SSRC_BOB, 26, 4050, LSR_1S, DLSR_MEDIO_S),
        ]);
        let out = process_rtcp(&rr, bob_addr(), &mut peers, &ctx());
        assert_eq!(calidad(&out.events).len(), 1);
        assert_eq!(cuenta_rtcp_stats(&out.events), 1);
    }

    #[test]
    fn calidad_2_2_lsr_cero_rtt_sin_dato() {
        let mut peers = peers_con_bob();
        let rr = rr_de_bob(vec![bloque(SSRC_VIDEO_LOCAL, 26, 4050, 0, DLSR_MEDIO_S)]);
        let out = process_rtcp(&rr, bob_addr(), &mut peers, &ctx());

        let q = calidad(&out.events);
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].direction, QualityDirection::Envio);
        assert_eq!(q[0].sample.rtt_ms(), None);
    }

    #[test]
    fn calidad_2_3_rr_y_sr_no_crean_entradas_en_remote_stats() {
        let mut peers = peers_con_bob();

        process_rtcp(&rr_bob_background(), bob_addr(), &mut peers, &ctx());
        assert!(bob(&mut peers).remote_stats.is_empty());
        let blocks = build_reception_reports(bob(&mut peers), ctx().now);
        assert!(blocks.iter().all(|b| b.ssrc != SSRC_VIDEO_LOCAL));

        // Un SR sin entrada previa no la crea.
        process_rtcp(
            &sr_de_bob(0xAAAA_BBBB_CCCC_DDDD),
            bob_addr(),
            &mut peers,
            &ctx(),
        );
        assert!(bob(&mut peers).remote_stats.is_empty());

        // Con la entrada creada (por RTP), el SR actualiza su LSR.
        bob(&mut peers)
            .remote_stats
            .insert(SSRC_BOB, RemoteRtcpStats::new(1000, 0, 90_000));
        process_rtcp(
            &sr_de_bob(0xAAAA_BBBB_CCCC_DDDD),
            bob_addr(),
            &mut peers,
            &ctx(),
        );
        let lsr = bob(&mut peers).remote_stats[&SSRC_BOB].last_sr_ntp;
        assert_eq!(lsr, 0xBBBB_CCCC);
    }

    #[test]
    fn calidad_2_5_reporte_propio_emite_calidad_de_recepcion() {
        let mut peers = peers_con_bob();
        let mut stats = RemoteRtcpStats::new(1000, 0, 90_000);
        stats.highest_seq = 1099; // 100 esperados
        stats.packets_received = 90;
        stats.jitter = 4050;
        bob(&mut peers).remote_stats.insert(SSRC_BOB, stats);

        let (blocks, events) = reception_report(bob(&mut peers), ctx().now);

        assert_eq!(blocks.len(), 1);
        let q = calidad(&events);
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].direction, QualityDirection::Recepcion);
        assert_eq!(q[0].media, RtcpMediaKind::Video);
        let perdida = f64::from(blocks[0].fraction_lost) * 100.0 / 256.0;
        assert!(cerca(q[0].sample.loss_pct(), perdida, 1e-6));
        assert!(cerca(q[0].sample.jitter_ms(), 45.0, 1e-6));
        assert_eq!(q[0].sample.rtt_ms(), None);
    }

    #[test]
    fn calidad_2_6_bye_y_pli_sin_cambios() {
        let mut peers = peers_con_bob();
        let bye = RtcpPacket::Bye(ByePacket::new_bye(SSRC_BOB, None));
        let out = process_rtcp(&bye, bob_addr(), &mut peers, &ctx());

        assert_eq!(out.events.len(), 1);
        assert!(matches!(out.events[0], EngineEvent::Bye(SSRC_BOB)));
        assert!(calidad(&out.events).is_empty());
        assert!(!bob(&mut peers).is_active);
        assert_eq!(out.bye_peer, Some(bob_id()));

        let pli = RtcpPacket::Pli(PliPacket::new(SSRC_BOB, SSRC_VIDEO_LOCAL));
        let out = process_rtcp(&pli, bob_addr(), &mut peers, &ctx());
        assert!(out.force_keyframe);
        assert!(out.events.is_empty());
    }

    #[test]
    fn calidad_2_7_rr_truncado_o_fuera_de_rango_sin_eventos_de_calidad() {
        let completo = rr_de_bob_packet(vec![bloque(
            SSRC_VIDEO_LOCAL,
            26,
            4050,
            LSR_1S,
            DLSR_MEDIO_S,
        )])
        .to_bytes();

        // Bloque de menos de 24 bytes.
        let truncado = RtcpPacket::Rr(RrPacket::from_bytes(&completo[..completo.len() - 4]));
        // report_count 2 con un solo bloque presente.
        let mut de_mas = completo.clone();
        de_mas[0] = (de_mas[0] & 0xE0) | 2;
        let de_mas = RtcpPacket::Rr(RrPacket::from_bytes(&de_mas));

        for rr in [truncado, de_mas] {
            let mut peers = peers_con_bob();
            let out = process_rtcp(&rr, bob_addr(), &mut peers, &ctx());
            assert!(calidad(&out.events).is_empty());
            assert_eq!(cuenta_rtcp_stats(&out.events), 0);
        }

        // Completo, con jitter de 11 s (990 000 ticks a 90 kHz): su RtcpStats sí, calidad no.
        let mut peers = peers_con_bob();
        let rr = rr_de_bob(vec![bloque(
            SSRC_VIDEO_LOCAL,
            26,
            990_000,
            LSR_1S,
            DLSR_MEDIO_S,
        )]);
        let out = process_rtcp(&rr, bob_addr(), &mut peers, &ctx());
        assert_eq!(cuenta_rtcp_stats(&out.events), 1);
        assert!(calidad(&out.events).is_empty());
    }

    #[test]
    fn calidad_2_9_jitter_de_audio_con_reloj_de_48_khz() {
        let mut peers = peers_con_bob();
        let rr = rr_de_bob(vec![bloque(
            SSRC_AUDIO_LOCAL,
            0,
            2160,
            LSR_1S,
            DLSR_MEDIO_S,
        )]);
        let out = process_rtcp(&rr, bob_addr(), &mut peers, &ctx());

        let q = calidad(&out.events);
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].direction, QualityDirection::Envio);
        assert_eq!(q[0].media, RtcpMediaKind::Audio);
        assert!(cerca(q[0].sample.jitter_ms(), 45.0, 1e-6));
    }
}
