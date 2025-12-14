use std::{
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Sender, Receiver, RecvTimeoutError},
    },
    thread,
    time::{Duration, Instant},
};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use opus::{
    Application,
    Channels,
    Decoder as OpusDecoder,
    Encoder as OpusEncoder,
};

use crate::{
    client::{
        call::audio_jitter_buffer::AudioJitterBuffer, packets::rtp::{RtpPacket, RtpSession}, peer::SharedPeerState, rtcp::{rr::RemoteRtcpStats, rtcp::update_remote_rtcp_stats}
    }, logger::Logger
};

//
// =====================
// Captura y encode
// =====================
//

// Captura de micrófono → PCM i16
pub fn audio_capture_thread(
    running: Arc<AtomicBool>,
    audio_muted: Arc<AtomicBool>,
    pcm_tx: Sender<Vec<i16>>,
    logger: Logger,
) {
    let running_cb = Arc::clone(&running);
    let muted_cb = Arc::clone(&audio_muted);

    thread::spawn(move || {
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

        let stream = device
            .build_input_stream(
                &config.into(),
                move |data: &[i16], _| {
                    if running_cb.load(Ordering::SeqCst)
                        && !muted_cb.load(Ordering::SeqCst)
                    {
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

        while running.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(50));
        }
    });
}

// Opus encoder
pub fn opus_encoder_thread(
    pcm_rx: Receiver<Vec<i16>>,
    opus_tx: Sender<Vec<u8>>,
    logger: Logger,
) {
    thread::spawn(move || {
        let mut encoder = OpusEncoder::new(
            48_000,
            Channels::Mono,
            Application::Voip,
        )
        .expect("No se pudo crear encoder Opus");

        const FRAME_SIZE: usize = 960;
        let mut pcm_buffer = Vec::new();

        for pcm in pcm_rx {
            pcm_buffer.extend_from_slice(&pcm);

            while pcm_buffer.len() >= FRAME_SIZE {
                let frame: Vec<i16> =
                    pcm_buffer.drain(..FRAME_SIZE).collect();

                let mut output = vec![0u8; 4000];
                match encoder.encode(&frame, &mut output) {
                    Ok(len) => {
                        output.truncate(len);
                        let _ = opus_tx.send(output);
                    }
                    Err(e) => {
                        logger.error(format!(
                            "[OPUS] Encode error: {:?}",
                            e
                        ));
                    }
                }
            }
        }
    });
}

//
// =====================
// RTP audio
// =====================
//

pub fn rtp_audio_packetizer_thread(
    opus_rx: Receiver<Vec<u8>>,
    rtp_tx: Sender<Vec<RtpPacket>>,
    rtp_session: Arc<RtpSession>,
    audio_muted: Arc<AtomicBool>,
    logger: Logger,
) {
    thread::spawn(move || {
        const FRAME_SAMPLES: u32 = 960;

        for opus in opus_rx {
            if audio_muted.load(Ordering::SeqCst) {
                continue;
            }

            let mut pkt = rtp_session.create_packet(opus);
            pkt.header.payload_type = 111;
            pkt.header.marker = true;
            pkt.header.timestamp = rtp_session.current_timestamp();

            rtp_session.advance_timestamp(FRAME_SAMPLES);

            let _ = rtp_tx.send(vec![pkt]);
        }

        logger.info("[AUDIO] RTP packetizer detenido".to_string());
    });
}

// RTP → jitter buffer
pub fn rtp_handler_audio_thread(
    rtp_rx: Receiver<(SocketAddr, Vec<u8>)>,
    rtp_jitter_tx: Sender<(u32, RtpPacket)>,
    peer_state: SharedPeerState,
    logger: Logger,
) {
    thread::spawn(move || {
        for (addr, data) in rtp_rx {
            let mut pkt = match RtpPacket::from_bytes(&data) {
                Ok(p) => p,
                Err(_) => continue,
            };

            let ssrc = pkt.header.ssrc;
            let seq = pkt.header.sequence_number;
            let timestamp = pkt.header.timestamp;
            let arrival = Instant::now();

            {
                let mut state = peer_state.lock().unwrap();

                if let Some(peer) = state.get_peer_by_addr_mut(&addr) {
                    peer.ssrcs.insert(ssrc);

                    let stats = peer.remote_stats.entry(ssrc).or_insert_with(|| {
                        RemoteRtcpStats {
                            base_seq: seq as u32,
                            highest_seq: seq as u32,
                            packets_received: 0,
                            cumulative_lost: 0,
                            jitter: 0,
                            transit: 0,
                            last_sr_ntp: 0,
                            last_sr_arrival: arrival,
                            clock_rate: 48_000, // AUDIO
                            first_arrival: arrival,
                            first_rtp_timestamp: timestamp,
                        }
                    });

                    update_remote_rtcp_stats(
                        stats,
                        seq,
                        timestamp,
                        arrival,
                    );

                    if let Ok(mut ctx_opt) = peer.srtp_context.lock() {
                        if let Some(ctx) = ctx_opt.as_mut() {
                            let header_bytes = pkt.header.to_bytes();
                            if ctx
                                .unprotect(&mut pkt.payload, &header_bytes)
                                .is_err()
                            {
                                logger.error(
                                    "[AUDIO] SRTP unprotect failed".to_string(),
                                );
                                continue;
                            }
                        }
                    }
                }
            }

            if rtp_jitter_tx.send((ssrc, pkt)).is_err() {
                logger.error("[AUDIO] Jitter buffer desconectado".to_string());
                break;
            }
        }
    });
}

//
// =====================
// Jitter buffer AUDIO
// =====================
//

pub fn audio_jitter_buffer_thread(
    rtp_in: Receiver<(u32, RtpPacket)>,
    opus_tx: Sender<Vec<u8>>,
    running: Arc<AtomicBool>,
    logger: Logger,
    jitter_delay_ms: u64,
) {
    thread::spawn(move || {
        let mut buffer = AudioJitterBuffer::new(jitter_delay_ms);

        logger.info(format!(
            "[AUDIO] Jitter buffer iniciado ({} ms)",
            jitter_delay_ms
        ));

        while running.load(Ordering::SeqCst) {
            match rtp_in.recv_timeout(Duration::from_millis(5)) {
                Ok((_ssrc, pkt)) => {
                    buffer.insert(
                        pkt.header.sequence_number,
                        pkt.payload,
                    );
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }

            while let Some(opus) = buffer.pop() {
                let _ = opus_tx.send(opus);
            }
        }

        logger.info("[AUDIO] Audio jitter buffer detenido".to_string());
    });
}

//
// =====================
// Decode y playback
// =====================
//

pub fn opus_decoder_thread(
    opus_rx: Receiver<Vec<u8>>,
    pcm_tx: Sender<Vec<i16>>,
    logger: Logger,
) {
    thread::spawn(move || {
        let mut decoder =
            OpusDecoder::new(48_000, Channels::Mono)
                .expect("No se pudo crear decoder Opus");

        let mut output = vec![0i16; 1920];

        for opus in opus_rx {
            match decoder.decode(&opus, &mut output, false) {
                Ok(len) => {
                    let _ =
                        pcm_tx.send(output[..len].to_vec());
                }
                Err(e) => {
                    logger.error(format!(
                        "[OPUS] Decode error: {:?}",
                        e
                    ));
                }
            }
        }
    });
}

pub fn audio_playback_thread(
    pcm_rx: Receiver<Vec<i16>>,
    running: Arc<AtomicBool>,
    logger: Logger,
) {
    thread::spawn(move || {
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

        let mut playback_buffer = Vec::new();

        let stream = device
            .build_output_stream(
                &config.into(),
                move |data: &mut [i16], _| {
                    while let Ok(pcm) = pcm_rx.try_recv() {
                        playback_buffer.extend_from_slice(&pcm);
                    }

                    let n =
                        data.len().min(playback_buffer.len());

                    data[..n]
                        .copy_from_slice(&playback_buffer[..n]);

                    for s in &mut data[n..] {
                        *s = 0;
                    }

                    playback_buffer.drain(..n);
                },
                move |err| {
                    eprintln!(
                        "[AUDIO] output error: {:?}",
                        err
                    );
                },
                None,
            )
            .unwrap();

        stream.play().unwrap();

        while running.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(50));
        }
    });
}
