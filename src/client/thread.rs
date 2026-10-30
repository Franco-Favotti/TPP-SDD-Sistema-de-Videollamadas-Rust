use crate::{
    client::{
        call::{
            quality::{compact_rtt_ms, jitter_ms, loss_percent, QualitySample},
            rtc_engine::{
                CallQualityEvent, EngineEvent, QualityDirection, RtcpMediaKind, RtcpSource,
                RtcpStats,
            },
        },
        packets::{
            network::NetworkPacket,
            rtp::{RtpPacket, RtpSession},
        },
        peer::{find_peer_by_addr_mut, PeerId, PeerInfo, PeerState, SharedPeerState},
        rtcp::{
            packet::{
                build_reception_reports, now_ntp, ReceptionReportBlock, RtcpHeader, RtcpPacket,
                RtcpPacketType,
            },
            rr::RrPacket,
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
    event_tx: Sender<EngineEvent>,
    call_start: Instant,
) {
    while running.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(1000));
        let local_ssrc = rtp_session.ssrc();
        let now = call_start.elapsed();
        // Los bloques se arman sobre el estado real, para guardar la base del intervalo (R8).
        // El RR no depende de las estadísticas locales: se arma con el lock de `peer_state`.
        let reports: Vec<_> = {
            let mut state = secure_lock(&peer_state);
            state
                .peers
                .values_mut()
                .filter(|p| p.is_active)
                .map(|peer| {
                    let (blocks, rr, events) = rtcp_rr(peer, local_ssrc, now);
                    (peer.remote_addr, blocks, rr, events)
                })
                .collect()
        };

        if reports.is_empty() {
            continue;
        }

        // El SR toma los contadores y el NTP con el mismo lock, en el mismo instante (RFC 3550).
        // El DLSR no: sale de `now`, leído antes de los dos locks, así que no cuenta su espera.
        let stats = secure_lock(&local_stats);

        for (remote_addr, blocks, rr, events) in reports {
            let sr = rtcp_sr(local_ssrc, blocks, &stats, now_ntp());
            // Los eventos, después el RR y después el SR.
            for output in rtcp_outputs(events, rr, sr) {
                match output {
                    RtcpOutput::Event(event) => {
                        let _ = event_tx.send(event);
                    }
                    RtcpOutput::Packet(packet) => {
                        let _ = sender_tx.send((remote_addr, NetworkPacket::Rtcp(packet)));
                    }
                }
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
            if let Some(peer) = find_peer_by_addr_mut(peers, &addr) {
                peer.is_active = false;
                out.bye_peer = Some(peer.id.clone());
                // si tenía algún ssrc conocido, avisamos el primero (si existe)
                if let Some(&some_ssrc) = peer.ssrcs.iter().next() {
                    out.events.push(EngineEvent::Bye(some_ssrc));
                }
            }
        }

        RtcpPacket::Sr(sr) => {
            // Solo el RTP crea entradas: el SR actualiza el LSR de una que ya existe (R9).
            let Some(stats) =
                find_peer_by_addr_mut(peers, &addr).and_then(|p| p.remote_stats.get_mut(&sr.ssrc))
            else {
                return out;
            };
            stats.last_sr_ntp = (sr.sender_info.ntp_timestamp >> 16) as u32;
            stats.last_sr_at = ctx.now;

            if let Ok(jitter_ms) = jitter_ms(stats.jitter, stats.clock_rate) {
                out.events.push(EngineEvent::RtcpStats(RtcpStats {
                    fraction_lost: 0,
                    cumulative_lost: stats.cumulative_lost,
                    highest_seq: stats.highest_seq,
                    jitter_ms,
                    source: RtcpSource::Sr,
                    media: media_of_clock_rate(stats.clock_rate),
                }));
            }
        }

        RtcpPacket::Rr(rr) => {
            // RR truncado o con report_count mayor a los bloques presentes: se descarta (R5).
            if usize::from(rr.header.report_count) != rr.reports.len()
                || find_peer_by_addr_mut(peers, &addr).is_none()
            {
                return out;
            }
            // El RR describe cómo nos recibe el par: no toca remote_stats (R9).
            for report in &rr.reports {
                let Some((media, clock_rate)) = local_media(report.ssrc, &ctx.local) else {
                    continue;
                };
                let Ok(jitter) = jitter_ms(report.jitter, clock_rate) else {
                    continue;
                };
                out.events.push(EngineEvent::RtcpStats(RtcpStats {
                    fraction_lost: report.fraction_lost,
                    cumulative_lost: report.cumulative_lost,
                    highest_seq: report.highest_seq,
                    jitter_ms: jitter,
                    source: RtcpSource::Rr,
                    media: media.clone(),
                }));

                let rtt = compact_rtt_ms(ctx.arrival_compact, report.lsr, report.dlsr);
                if let Ok(sample) =
                    QualitySample::new(loss_percent(report.fraction_lost), jitter, rtt)
                {
                    out.events.push(EngineEvent::CallQuality(CallQualityEvent {
                        direction: QualityDirection::Envio,
                        media,
                        sample,
                    }));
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

/// Medio y reloj RTP de uno de nuestros SSRC, o `None` si el bloque se refiere a otro (R14).
fn local_media(ssrc: u32, local: &LocalSsrcs) -> Option<(RtcpMediaKind, u32)> {
    if ssrc == local.video {
        Some((RtcpMediaKind::Video, 90_000))
    } else if ssrc == local.audio {
        Some((RtcpMediaKind::Audio, 48_000))
    } else {
        None
    }
}

/// Medio de una entrada de `remote_stats` según su reloj RTP.
fn media_of_clock_rate(clock_rate: u32) -> RtcpMediaKind {
    if clock_rate == 48_000 {
        RtcpMediaKind::Audio
    } else {
        RtcpMediaKind::Video
    }
}

/// Bloques del reporte de recepción para un peer y sus eventos de calidad de sentido recepción.
///
/// Solo emite eventos para los SSRC que recibieron RTP desde el reporte anterior: si el par se
/// cae sin BYE, las muestras dejan de llegar y el indicador pasa a "Sin datos" (R7).
pub fn reception_report(
    peer: &mut PeerInfo,
    now: Duration,
) -> (Vec<ReceptionReportBlock>, Vec<EngineEvent>) {
    // Antes de armar los bloques, que actualizan `received_prior`.
    let with_new_rtp: Vec<u32> = peer
        .remote_stats
        .iter()
        .filter(|(_, stats)| stats.packets_received != stats.received_prior)
        .map(|(ssrc, _)| *ssrc)
        .collect();
    let blocks = build_reception_reports(peer, now);
    let events = blocks
        .iter()
        .filter(|block| with_new_rtp.contains(&block.ssrc))
        .filter_map(|block| {
            let clock_rate = peer.remote_stats.get(&block.ssrc)?.clock_rate;
            let jitter = jitter_ms(block.jitter, clock_rate).ok()?;
            // Nuestro reporte no permite medir el RTT.
            let sample =
                QualitySample::new(loss_percent(block.fraction_lost), jitter, None).ok()?;
            Some(EngineEvent::CallQuality(CallQualityEvent {
                direction: QualityDirection::Recepcion,
                media: media_of_clock_rate(clock_rate),
                sample,
            }))
        })
        .collect();
    (blocks, events)
}

/// Máximo de bloques de un RR o un SR: `report_count` ocupa 5 bits (RFC 3550, 6.4).
pub const MAX_REPORT_BLOCKS: usize = 31;

/// Cabecera de un RR o un SR con `blocks` (a lo sumo `MAX_REPORT_BLOCKS`). `to_bytes` vuelve a
/// calcular `report_count` y `length`.
fn report_header(packet_type: RtcpPacketType, blocks: &[ReceptionReportBlock]) -> RtcpHeader {
    RtcpHeader {
        version: 2,
        padding: false,
        report_count: blocks.len() as u8,
        packet_type,
        length: 0,
    }
}

/// Bloques de reporte, RR (si hay bloques) y eventos de calidad de sentido recepción de un peer.
///
/// Con más de `MAX_REPORT_BLOCKS` SSRC remotos, los bloques que sobran no se envían.
pub fn rtcp_rr(
    peer: &mut PeerInfo,
    local_ssrc: u32,
    now: Duration,
) -> (
    Vec<ReceptionReportBlock>,
    Option<RtcpPacket>,
    Vec<EngineEvent>,
) {
    let (mut blocks, events) = reception_report(peer, now);
    blocks.truncate(MAX_REPORT_BLOCKS);
    let rr = (!blocks.is_empty()).then(|| {
        RtcpPacket::Rr(RrPacket {
            header: report_header(RtcpPacketType::Rr, &blocks),
            ssrc: local_ssrc,
            reports: blocks.clone(),
        })
    });
    (blocks, rr, events)
}

/// SR con los bloques del RR (a lo sumo `MAX_REPORT_BLOCKS`), si somos emisores
/// (`packets_sent > 0`).
pub fn rtcp_sr(
    local_ssrc: u32,
    mut blocks: Vec<ReceptionReportBlock>,
    local: &LocalRtcpStats,
    ntp: u64,
) -> Option<RtcpPacket> {
    if local.packets_sent == 0 {
        return None;
    }
    blocks.truncate(MAX_REPORT_BLOCKS);
    Some(RtcpPacket::Sr(SrPacket {
        header: report_header(RtcpPacketType::Sr, &blocks),
        ssrc: local_ssrc,
        sender_info: RtcpSenderInfo {
            ntp_timestamp: ntp,
            rtp_timestamp: local.last_rtp_timestamp,
            packet_count: local.packets_sent,
            octet_count: local.bytes_sent,
        },
        reports: blocks,
    }))
}

/// Lo que `rtcp_sender_thread` envía por un peer: un evento a la UI o un paquete al par.
pub enum RtcpOutput {
    Event(EngineEvent),
    Packet(RtcpPacket),
}

/// Lo que se envía por un peer, en orden: los eventos, después el RR y después el SR.
pub fn rtcp_outputs(
    events: Vec<EngineEvent>,
    rr: Option<RtcpPacket>,
    sr: Option<RtcpPacket>,
) -> Vec<RtcpOutput> {
    events
        .into_iter()
        .map(RtcpOutput::Event)
        .chain(rr.into_iter().chain(sr).map(RtcpOutput::Packet))
        .collect()
}

pub fn rtcp_handler_thread(
    rtcp_rx: Receiver<(SocketAddr, Vec<u8>)>,
    peer_state: SharedPeerState,
    event_tx: Sender<EngineEvent>,
    logger: Logger,
    force_keyframe: Arc<AtomicBool>,
    local: LocalSsrcs,
    call_start: Instant,
) {
    for (addr, data) in rtcp_rx {
        let ctx = RtcpContext {
            local,
            now: call_start.elapsed(),
            arrival_compact: (now_ntp() >> 16) as u32,
        };
        let packet = RtcpPacket::from_bytes(&data, &logger);
        match &packet {
            RtcpPacket::Sr(sr) => logger.info(format!(
                "[RTCP] SR recibido de {} (ssrc {}, NTP compacto {:#010x})",
                addr,
                sr.ssrc,
                (sr.sender_info.ntp_timestamp >> 16) as u32
            )),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::{
        call::rtc_engine::{CallQualityEvent, QualityDirection, RtcpMediaKind},
        rtcp::{bye::ByePacket, pli::PliPacket, rr::RemoteRtcpStats, sr::RtcpSenderInfo},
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

        // Bob se cae sin BYE: sin RTP nuevo, el bloque sigue pero no hay muestra (R7).
        let (blocks, events) =
            reception_report(bob(&mut peers), ctx().now + Duration::from_secs(1));
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].ssrc, SSRC_BOB);
        assert!(calidad(&events).is_empty());
    }

    #[test]
    fn sdes_tipico_no_emite_calidad() {
        // SDES (202) de un chunk con CNAME "bob@192.168.1.2"; `RtcpPacket::from_bytes` parsea los
        // tipos desconocidos con `RrPacket::from_bytes`.
        let mut bytes = vec![0x81, 202, 0x00, 0x06];
        bytes.extend_from_slice(&SSRC_BOB.to_be_bytes());
        bytes.extend_from_slice(&[1, 15]);
        bytes.extend_from_slice(b"bob@192.168.1.2");
        bytes.extend_from_slice(&[0, 0, 0]); // fin de items y relleno a 32 bits
        assert_eq!(bytes.len(), 28);

        let mut peers = peers_con_bob();
        let sdes = RtcpPacket::Rr(RrPacket::from_bytes(&bytes));
        let out = process_rtcp(&sdes, bob_addr(), &mut peers, &ctx());

        assert!(out.events.is_empty());
        assert!(bob(&mut peers).remote_stats.is_empty());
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

    #[test]
    fn bye_con_ssrc_desconocido_desde_la_direccion_del_peer() {
        let mut peers = peers_con_bob();
        let bye = RtcpPacket::Bye(ByePacket::new_bye(9999, None));
        let out = process_rtcp(&bye, bob_addr(), &mut peers, &ctx());

        assert_eq!(out.events.len(), 1);
        assert!(matches!(out.events[0], EngineEvent::Bye(SSRC_BOB)));
        assert!(!bob(&mut peers).is_active);
        assert_eq!(out.bye_peer, Some(bob_id()));
    }

    #[test]
    fn sr_de_una_direccion_desconocida_no_emite_eventos() {
        let mut peers = peers_con_bob();
        bob(&mut peers)
            .remote_stats
            .insert(SSRC_BOB, RemoteRtcpStats::new(1000, 0, 90_000));
        let desconocida = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 9)), 6000);
        let out = process_rtcp(
            &sr_de_bob(0xAAAA_BBBB_CCCC_DDDD),
            desconocida,
            &mut peers,
            &ctx(),
        );

        assert!(out.events.is_empty());
        assert_eq!(bob(&mut peers).remote_stats[&SSRC_BOB].last_sr_ntp, 0);
    }

    fn rtcp_stats(events: &[EngineEvent]) -> Vec<&RtcpStats> {
        events
            .iter()
            .filter_map(|e| match e {
                EngineEvent::RtcpStats(st) => Some(st),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn rr_con_un_bloque_emite_rtcp_stats_con_los_valores_del_bloque() {
        let mut peers = peers_con_bob();
        let rr = rr_de_bob(vec![ReceptionReportBlock {
            ssrc: SSRC_VIDEO_LOCAL,
            fraction_lost: 26,
            cumulative_lost: 5,
            highest_seq: 900,
            jitter: 4050,
            lsr: 0,
            dlsr: 0,
        }]);
        let out = process_rtcp(&rr, bob_addr(), &mut peers, &ctx());

        let st = rtcp_stats(&out.events);
        assert_eq!(st.len(), 1);
        assert_eq!(st[0].source, RtcpSource::Rr);
        assert_eq!(st[0].fraction_lost, 26);
        assert_eq!(st[0].cumulative_lost, 5);
        assert_eq!(st[0].highest_seq, 900);
        assert!(cerca(st[0].jitter_ms, 45.0, 1e-6));
    }

    #[test]
    fn rr_con_dos_bloques_emite_dos_rtcp_stats_en_orden() {
        let mut peers = peers_con_bob();
        let rr = rr_de_bob(vec![
            bloque(SSRC_VIDEO_LOCAL, 0, 4050, 0, 0),
            bloque(SSRC_AUDIO_LOCAL, 0, 2160, 0, 0),
        ]);
        let out = process_rtcp(&rr, bob_addr(), &mut peers, &ctx());

        let st = rtcp_stats(&out.events);
        assert_eq!(st.len(), 2);
        assert!(st.iter().all(|s| s.source == RtcpSource::Rr));
        assert_eq!(st[0].media, RtcpMediaKind::Video);
        assert_eq!(st[1].media, RtcpMediaKind::Audio);
    }

    #[test]
    fn sr_de_un_peer_con_estadisticas_de_video_emite_rtcp_stats() {
        let mut peers = peers_con_bob();
        let mut stats = RemoteRtcpStats::new(1000, 0, 90_000);
        stats.cumulative_lost = 3;
        stats.highest_seq = 500;
        stats.jitter = 4050;
        bob(&mut peers).remote_stats.insert(SSRC_BOB, stats);
        let out = process_rtcp(
            &sr_de_bob(0xAAAA_BBBB_CCCC_DDDD),
            bob_addr(),
            &mut peers,
            &ctx(),
        );

        let st = rtcp_stats(&out.events);
        assert_eq!(st.len(), 1);
        assert_eq!(st[0].source, RtcpSource::Sr);
        assert_eq!(st[0].media, RtcpMediaKind::Video);
        assert_eq!(st[0].cumulative_lost, 3);
        assert_eq!(st[0].highest_seq, 500);
        assert!(cerca(st[0].jitter_ms, 45.0, 1e-6));
    }

    const NTP_FIJO: u64 = 0xAAAA_BBBB_CCCC_DDDD;

    /// Estadísticas locales de un emisor, con valores fijos.
    fn emisor() -> LocalRtcpStats {
        LocalRtcpStats {
            packets_sent: 500,
            bytes_sent: 64_000,
            last_rtp_timestamp: 123_456,
        }
    }

    /// Bob con una entrada de video: 100 esperados, 90 recibidos y un SR recibido a los 10 s.
    fn peers_con_estadisticas_de_bob() -> HashMap<PeerId, PeerInfo> {
        let mut peers = peers_con_bob();
        let mut stats = RemoteRtcpStats::new(100, 0, 90_000);
        stats.highest_seq = 199;
        stats.packets_received = 90;
        stats.cumulative_lost = 10;
        stats.jitter = 4050;
        stats.last_sr_ntp = LSR_1S;
        stats.last_sr_at = Duration::from_secs(10);
        bob(&mut peers).remote_stats.insert(SSRC_BOB, stats);
        peers
    }

    fn assert_bloques_iguales(real: &[ReceptionReportBlock], esperado: &[ReceptionReportBlock]) {
        assert_eq!(real.len(), esperado.len());
        for (r, e) in real.iter().zip(esperado) {
            assert_eq!(r.ssrc, e.ssrc);
            assert_eq!(r.fraction_lost, e.fraction_lost);
            assert_eq!(r.cumulative_lost, e.cumulative_lost);
            assert_eq!(r.highest_seq, e.highest_seq);
            assert_eq!(r.jitter, e.jitter);
            assert_eq!(r.lsr, e.lsr);
            assert_eq!(r.dlsr, e.dlsr);
        }
    }

    fn assert_cabeceras_iguales(real: &RtcpHeader, esperada: &RtcpHeader) {
        assert_eq!(real.version, esperada.version);
        assert_eq!(real.padding, esperada.padding);
        assert_eq!(real.report_count, esperada.report_count);
        assert_eq!(real.packet_type, esperada.packet_type);
        assert_eq!(real.length, esperada.length);
    }

    #[test]
    fn rtcp_rr_y_rtcp_sr_arman_los_paquetes_del_hilo() {
        let mut peers = peers_con_estadisticas_de_bob();
        let ahora = Duration::from_millis(11_500);

        let (bloques, rr, _) = rtcp_rr(bob(&mut peers), SSRC_VIDEO_LOCAL, ahora);
        let sr = rtcp_sr(SSRC_VIDEO_LOCAL, bloques, &emisor(), NTP_FIJO);

        // Los paquetes como los armaba `rtcp_sender_thread` antes del refactor.
        let bloque = ReceptionReportBlock {
            ssrc: SSRC_BOB,
            fraction_lost: 25, // 10 perdidos de 100 esperados en el intervalo
            cumulative_lost: 10,
            highest_seq: 199,
            jitter: 4050,
            lsr: LSR_1S,
            dlsr: 98_304, // 1,5 s desde el SR, en 1/65536 s
        };
        let rr_esperado = RrPacket {
            header: RtcpHeader {
                version: 2,
                padding: false,
                report_count: 1,
                packet_type: RtcpPacketType::Rr,
                length: 0,
            },
            ssrc: SSRC_VIDEO_LOCAL,
            reports: vec![bloque.clone()],
        };
        let sr_esperado = SrPacket {
            header: RtcpHeader {
                version: 2,
                padding: false,
                report_count: 1,
                packet_type: RtcpPacketType::Sr,
                length: 0,
            },
            ssrc: SSRC_VIDEO_LOCAL,
            sender_info: RtcpSenderInfo {
                ntp_timestamp: NTP_FIJO,
                rtp_timestamp: 123_456,
                packet_count: 500,
                octet_count: 64_000,
            },
            reports: vec![bloque],
        };

        let Some(RtcpPacket::Rr(rr)) = rr else {
            panic!("rtcp_rr tiene que armar un RR");
        };
        assert_cabeceras_iguales(&rr.header, &rr_esperado.header);
        assert_eq!(rr.ssrc, rr_esperado.ssrc);
        assert_bloques_iguales(&rr.reports, &rr_esperado.reports);
        assert_eq!(rr.to_bytes(), rr_esperado.to_bytes());

        let Some(RtcpPacket::Sr(sr)) = sr else {
            panic!("rtcp_sr tiene que armar un SR");
        };
        assert_cabeceras_iguales(&sr.header, &sr_esperado.header);
        assert_eq!(sr.ssrc, sr_esperado.ssrc);
        assert_eq!(
            sr.sender_info.ntp_timestamp,
            sr_esperado.sender_info.ntp_timestamp
        );
        assert_eq!(
            sr.sender_info.rtp_timestamp,
            sr_esperado.sender_info.rtp_timestamp
        );
        assert_eq!(
            sr.sender_info.packet_count,
            sr_esperado.sender_info.packet_count
        );
        assert_eq!(
            sr.sender_info.octet_count,
            sr_esperado.sender_info.octet_count
        );
        assert_bloques_iguales(&sr.reports, &sr_esperado.reports);
        assert_eq!(sr.to_bytes(), sr_esperado.to_bytes());
    }

    #[test]
    fn rtcp_sr_solo_envio_arma_sr_con_report_count_0() {
        let mut peers = peers_con_bob();

        let (bloques, rr, eventos) = rtcp_rr(bob(&mut peers), SSRC_VIDEO_LOCAL, ctx().now);
        let sr = rtcp_sr(SSRC_VIDEO_LOCAL, bloques, &emisor(), NTP_FIJO);

        assert!(rr.is_none());
        assert!(eventos.is_empty());
        let Some(RtcpPacket::Sr(sr)) = sr else {
            panic!("rtcp_sr tiene que armar un SR");
        };
        assert_eq!(sr.header.report_count, 0);
        assert!(sr.reports.is_empty());
        assert_eq!(sr.ssrc, SSRC_VIDEO_LOCAL);
    }

    #[test]
    fn rtcp_sr_sin_envio_no_arma_sr() {
        let mut peers = peers_con_estadisticas_de_bob();

        let (bloques, rr, _) = rtcp_rr(bob(&mut peers), SSRC_VIDEO_LOCAL, ctx().now);
        let sr = rtcp_sr(
            SSRC_VIDEO_LOCAL,
            bloques,
            &LocalRtcpStats::default(),
            NTP_FIJO,
        );

        assert!(matches!(rr, Some(RtcpPacket::Rr(_))));
        assert!(sr.is_none());
    }

    #[test]
    fn rtcp_rr_devuelve_los_eventos_de_recepcion() {
        let mut peers = peers_con_estadisticas_de_bob();

        let (_, _, eventos) = rtcp_rr(bob(&mut peers), SSRC_VIDEO_LOCAL, ctx().now);

        let q = calidad(&eventos);
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].direction, QualityDirection::Recepcion);
        assert_eq!(q[0].media, RtcpMediaKind::Video);
    }

    #[test]
    fn rtcp_outputs_ordena_eventos_rr_y_sr() {
        let mut peers = peers_con_estadisticas_de_bob();
        let (bloques, rr, _) = rtcp_rr(bob(&mut peers), SSRC_VIDEO_LOCAL, ctx().now);
        let sr = rtcp_sr(SSRC_VIDEO_LOCAL, bloques.clone(), &emisor(), NTP_FIJO);
        let eventos = vec![EngineEvent::Bye(1), EngineEvent::Bye(2)];

        let salidas = rtcp_outputs(eventos, rr, sr);

        assert_eq!(salidas.len(), 4);
        assert!(matches!(salidas[0], RtcpOutput::Event(EngineEvent::Bye(1))));
        assert!(matches!(salidas[1], RtcpOutput::Event(EngineEvent::Bye(2))));
        assert!(matches!(salidas[2], RtcpOutput::Packet(RtcpPacket::Rr(_))));
        assert!(matches!(salidas[3], RtcpOutput::Packet(RtcpPacket::Sr(_))));

        // Sin RR (sin bloques): los eventos y después el SR.
        let sr = rtcp_sr(SSRC_VIDEO_LOCAL, Vec::new(), &emisor(), NTP_FIJO);
        let salidas = rtcp_outputs(vec![EngineEvent::Bye(3)], None, sr);

        assert_eq!(salidas.len(), 2);
        assert!(matches!(salidas[0], RtcpOutput::Event(EngineEvent::Bye(3))));
        assert!(matches!(salidas[1], RtcpOutput::Packet(RtcpPacket::Sr(_))));
    }

    /// `report_count` y `length` del cable, leídos de los bytes.
    fn cabecera_en_bytes(bytes: &[u8]) -> (u8, usize) {
        let length = usize::from(u16::from_be_bytes([bytes[2], bytes[3]]));
        (bytes[0] & 0x1F, length)
    }

    #[test]
    fn rtcp_rr_y_rtcp_sr_con_40_ssrc_arman_31_bloques() {
        let mut peers = peers_con_bob();
        for ssrc in 5000..5040 {
            bob(&mut peers)
                .remote_stats
                .insert(ssrc, RemoteRtcpStats::new(100, 0, 90_000));
        }

        let (bloques, rr, _) = rtcp_rr(bob(&mut peers), SSRC_VIDEO_LOCAL, ctx().now);
        assert_eq!(bloques.len(), MAX_REPORT_BLOCKS);
        let Some(RtcpPacket::Rr(rr)) = rr else {
            panic!("rtcp_rr tiene que armar un RR");
        };
        assert_eq!(usize::from(rr.header.report_count), rr.reports.len());
        assert_eq!(rr.reports.len(), MAX_REPORT_BLOCKS);
        let bytes = rr.to_bytes();
        assert_eq!(bytes.len(), 8 + 24 * MAX_REPORT_BLOCKS);
        assert_eq!(cabecera_en_bytes(&bytes), (31, bytes.len() / 4 - 1));
        assert_eq!(
            RrPacket::from_bytes(&bytes).reports.len(),
            MAX_REPORT_BLOCKS
        );

        // rtcp_sr también pone el tope si recibe los 40 bloques.
        let (todos, _) = reception_report(bob(&mut peers), ctx().now);
        assert_eq!(todos.len(), 40);
        let Some(RtcpPacket::Sr(sr)) = rtcp_sr(SSRC_VIDEO_LOCAL, todos, &emisor(), NTP_FIJO) else {
            panic!("rtcp_sr tiene que armar un SR");
        };
        assert_eq!(usize::from(sr.header.report_count), sr.reports.len());
        assert_eq!(sr.reports.len(), MAX_REPORT_BLOCKS);
        let bytes = sr.to_bytes();
        assert_eq!(bytes.len(), 28 + 24 * MAX_REPORT_BLOCKS);
        assert_eq!(cabecera_en_bytes(&bytes), (31, bytes.len() / 4 - 1));
        assert_eq!(
            SrPacket::from_bytes(&bytes).reports.len(),
            MAX_REPORT_BLOCKS
        );
    }
}
