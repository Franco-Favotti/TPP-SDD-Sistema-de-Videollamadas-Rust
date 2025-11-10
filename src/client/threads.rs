use vpx_rs::{
    DecodedImageData, Decoder, DecoderConfig, Encoder, EncoderConfig, EncoderFrameFlags,
    EncodingDeadline, ImageFormat, Packet, RateControl, Timebase, YUVImageData,
};

use crate::{
    client::{
        camera::{
            CameraController, HEIGHT, RgbFrame, WIDTH, i420_to_rgb_vpx, rgb_to_i420, start_camera,
        },
        network::NetworkPacket,
        peer::{PeerState, SharedPeerState},
        rtcp::{RtcpPacket, RtcpPacketType},
        rtp::{RtpPacket, RtpSession},
    },
    rtc_engine::EngineEvent,
};
use std::{
    collections::HashMap,
    io::{self, Write},
    net::{SocketAddr, UdpSocket},
    num::NonZero,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender, SyncSender},
    },
    thread,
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

pub fn rtp_sender_thread(receiver: Receiver<(SocketAddr, NetworkPacket)>, socket: Arc<UdpSocket>) {
    for (addr, packet) in receiver {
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
}

pub fn packet_router_thread(
    route_rx: Receiver<(SocketAddr, Vec<u8>)>,
    rtp_tx: Sender<(SocketAddr, Vec<u8>)>,
    rtcp_tx: Sender<(SocketAddr, Vec<u8>)>,
    stun_tx: Sender<(SocketAddr, Vec<u8>)>,
) {
    for (addr, data) in route_rx {
        // STUN Binding Request
        if data.len() >= 20 && data[0] == 0x00 && data[1] == 0x01 {
            let _ = stun_tx.send((addr, data));
        } else if data.len() >= 20 && data[0] == 0x01 && data[1] == 0x01 {
            let _ = stun_tx.send((addr, data));
        } else if RtcpPacket::is_rtcp(&data) {
            println!("[RTCP] Paquete RTCP desde enrutamiento de: {:?}", addr);
            let _ = rtcp_tx.send((addr, data));
        } else if RtpPacket::is_rtp(&data) {
            let _ = rtp_tx.send((addr, data));
        } else {
            println!("[Router] Paquete desconocido de {}", addr);
        }
    }
}

pub fn rtcp_handler_thread(
    rtcp_rx: Receiver<(SocketAddr, Vec<u8>)>,
    peer_state: SharedPeerState,
    decoders: Arc<Mutex<HashMap<u32, Decoder>>>,
    event_tx: Sender<crate::rtc_engine::EngineEvent>,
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

            // Intentamos localizar mutablemente al peer por SSRC primero, sino por addr
            if let Ok(mut state) = peer_state.lock() {
                //*  1) buscar por ssrc mutably
                let mut found = false;
                if let Some(peer) = state.peers.values_mut().find(|p| p.ssrc == Some(ssrc)) {
                    let peer_id = peer.id.clone();
                    let msg = format!("El usuario '{}' se desconectó", peer_id.0);

                    // marcar inactivo en lugar de eliminar
                    peer.is_active = false;
                    peer.last_seen = std::time::Instant::now();

                    // guardar evento para UI
                    state.last_event = Some((msg.clone(), std::time::Instant::now()));
                    println!("[RTCP] {}", msg);

                    // emitir evento al engine
                    let _ = event_tx.send(EngineEvent::Bye(ssrc));
                    found = true;
                }

                //*  2) si no lo encontramos por SSRC, intentar por dirección (mutable)
                if !found {
                    if let Some(peer) = state.peers.values_mut().find(|p| p.remote_addr == addr) {
                        let peer_id = peer.id.clone();
                        // Borrar eso para la presentación
                        let msg = format!("El usuario '{}' se desconectó (por addr)", peer_id.0);

                        peer.is_active = false;
                        peer.last_seen = std::time::Instant::now();

                        state.last_event = Some((msg.clone(), std::time::Instant::now()));
                        println!("[RTCP] {}", msg);

                        let _ = event_tx.send(EngineEvent::Bye(ssrc));
                        found = true;
                    }
                }

                if !found {
                    println!(
                        "[RTCP] No se encontró el peer para SSRC {} desde {}",
                        ssrc, addr
                    );
                }
            } else {
                eprintln!("[RTCP] No se pudo bloquear peer_state para procesar BYE");
            }

            // Limpiar el decoder (si existe) —> evitar fugas de memoria
            if let Ok(mut map) = decoders.lock() {
                if map.remove(&ssrc).is_some() {
                    println!("[RTCP] Decoder asociado a SSRC {} eliminado", ssrc);
                }
            }
        }
    }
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

            // Enviar al canal del ICE agent (si existe)
            if let Ok(state) = peer_state.lock()
                && let Some(ref stun_tx) = state.stun_tx
            {
                let response_data = data.clone();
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
    }
}

pub fn rtp_handler_thread(
    rtp_rx: Receiver<(SocketAddr, Vec<u8>)>,
    frame_tx: SyncSender<(u32, Vec<u8>)>, // (ssrc, datos VP8)
    peer_state: SharedPeerState,
    rgb_senders: Arc<Mutex<HashMap<Option<u32>, SyncSender<RgbFrame>>>>,
    rgb_receivers: Arc<Mutex<HashMap<Option<u32>, Receiver<RgbFrame>>>>,
) {
    let mut buffers: HashMap<(u32, u32), Vec<u8>> = HashMap::new();

    for (addr, data) in rtp_rx {
        let peer_exists = {
            if let Ok(state) = peer_state.lock() {
                state.get_peer_by_addr(&addr).is_some()
            } else {
                false
            }
        };

        if !peer_exists {
            // Registrar automáticamente un peer si llega RTP desde un origen no conocido
            if let Ok(mut state) = peer_state.lock() {
                let temp_id = format!("auto_{}", addr.port());
                println!("[RTP] Nuevo peer detectado automáticamente: {}", temp_id);
                let new_peer = crate::client::peer::PeerInfo {
                    id: crate::client::peer::PeerId(temp_id.clone()),
                    remote_addr: addr,
                    ice_ufrag: temp_id.clone(),
                    last_seen: std::time::Instant::now(),
                    is_active: true,
                    ssrc: None,
                    ice_agent: None,
                };
                state.peers.insert(crate::client::peer::PeerId(temp_id), new_peer);
            }
        }

        let pkt = match RtpPacket::from_bytes(&data) {
            Ok(p) => p,
            Err(_) => continue,
        };

        println!("[RTP] Recibiendo paquetes RTP desde: {:?}", addr);

        let ssrc = pkt.header.ssrc;
        let timestamp = pkt.header.timestamp;

        // Asociar un ssrc con un peer
        if let Ok(mut state) = peer_state.lock() {
            if let Some(peer) = state.get_peer_by_addr_mut(&addr) {
                if peer.ssrc != Some(ssrc) {
                    println!("[RTP] Actualizando SSRC para peer '{}': {:?} -> {}", peer.ice_ufrag, peer.ssrc, ssrc);
                    peer.ssrc = Some(ssrc);
                }
            }
        }


        // --- Crear canal UI si no existe ---
        {
            let mut senders = rgb_senders.lock().unwrap();
            let mut receivers = rgb_receivers.lock().unwrap();

            if !senders.contains_key(&Some(ssrc)) {
                println!("[RTP] Creando canal UI para SSRC {}", ssrc);
                let (tx, rx) = mpsc::sync_channel(5);
                senders.insert(Some(ssrc), tx);
                receivers.insert(Some(ssrc), rx);
            }
        }

        // Guardar payload parcial
        buffers
            .entry((ssrc, timestamp))
            .or_default()
            .extend_from_slice(&pkt.payload);

        // Si marker=1 entonces es el fin de frame
        if pkt.header.marker {
            if let Some(frame_data) = buffers.remove(&(ssrc, timestamp)) {
                // Enviar el frame completo al decoder
                let _ = frame_tx.try_send((ssrc, frame_data));
            }
        }
    }
}

pub fn vp8_decoder_thread(
    frame_rx: Receiver<(u32, Vec<u8>)>,
    decoders: Arc<Mutex<HashMap<u32, Decoder>>>,
     rgb_senders: Arc<Mutex<HashMap<Option<u32>, SyncSender<RgbFrame>>>>,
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
                        let senders = rgb_senders.lock().unwrap();
                        if let Some(tx) = senders.get(&Some(ssrc)){
                            let _ = tx.try_send(rgb);
                        }
                    }
                }
            }
            Err(e) => {
                eprintln!("[DECODE] Error decodificando SSRC {}: {:?}", ssrc, e);
            }
        }
    }
}

// #[cfg(test)]
// mod tests {
//     use super::*;
//     use std::sync::Arc;
//     use std::sync::mpsc::{RecvTimeoutError, channel};
//     use std::thread;
//     use std::time::{Duration, Instant};

//     ///Verifica que un paquete RTP válido sea reconocido como RTP
//     #[test]
//     fn test_rtp_packet_validation() {
//         let valid_rtp = vec![
//             0x80, 0x60, 0x00, 0x01, // Version, PT, Seq
//             0x00, 0x00, 0x00, 0x00, // Timestamp
//             0x12, 0x34, 0x56, 0x78, // SSRC
//         ];

//         assert!(RtpPacket::is_rtp(&valid_rtp));

//         // Paquete inválido (muy corto)
//         let invalid_rtp = vec![0x80, 0x60];
//         assert!(!RtpPacket::is_rtp(&invalid_rtp));
//     }

//     ///Verifica el formato mínimo de un STUN Binding Request
//     #[test]
//     fn test_stun_binding_request_format() {
//         let stun_request = create_binding_request().unwrap();

//         // Verificar header STUN (primeros 2 bytes)
//         assert_eq!(stun_request[0], 0x00);
//         assert_eq!(stun_request[1], 0x01);

//         // Verificar longitud mínima
//         assert_eq!(stun_request.len(), 20);
//     }

//     ///Verifica que una respuesta STUN de éxito tenga formato correcto
//     #[test]
//     fn test_stun_response_validation() {
//         let stun_response = [
//             0x01, 0x01, 0x00, 0x00, 0x21, 0x12, 0xA4, 0x42, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
//             0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
//         ];

//         //Verificar que es una respuesta STUN válida
//         assert_eq!(stun_response[0], 0x01);
//         assert_eq!(stun_response[1], 0x01);
//         assert!(stun_response.len() >= 20);
//     }

//     ///Verifica que el mensaje KEEPALIVE tenga el formato correcto
//     #[test]
//     fn test_keepalive_message_format() {
//         let keepalive = b"KEEPALIVE";
//         assert_eq!(keepalive.len(), 9);
//         assert_eq!(keepalive, b"KEEPALIVE");
//     }

//     ///Verifica la creación de un VP8FrameBuffer
//     #[test]
//     fn test_vp8_frame_buffer_creation() {
//         let buffer = VP8FrameBuffer {
//             data: Vec::new(),
//             timestamp: 12345,
//             started: true,
//             received_time: Instant::now(),
//         };

//         assert_eq!(buffer.timestamp, 12345);
//         assert!(buffer.started);
//         assert_eq!(buffer.data.len(), 0);
//     }

//     ///Verifica que el VP8FrameBuffer acumula correctamente datos de múltiples payloads
//     #[test]
//     fn test_vp8_frame_buffer_data_accumulation() {
//         let mut buffer = VP8FrameBuffer {
//             data: Vec::new(),
//             timestamp: 12345,
//             started: true,
//             received_time: Instant::now(),
//         };

//         let payload1 = vec![1, 2, 3, 4, 5];
//         let payload2 = vec![6, 7, 8, 9, 10];

//         buffer.data.extend_from_slice(&payload1);
//         buffer.data.extend_from_slice(&payload2);

//         assert_eq!(buffer.data.len(), 10);
//         assert_eq!(buffer.data, vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
//     }

//     ///Verifica que AtomicBool es seguro para hilos y puede ser modificado desde otro hilo
//     #[test]
//     fn test_atomic_bool_thread_safety() {
//         let running = Arc::new(AtomicBool::new(true));
//         let running_clone = running.clone();

//         let handle = thread::spawn(move || {
//             thread::sleep(Duration::from_millis(10));
//             running_clone.store(false, Ordering::SeqCst);
//         });

//         thread::sleep(Duration::from_millis(50));
//         assert!(!running.load(Ordering::SeqCst));
//         handle.join().unwrap();
//     }

//     ///Verifica que un canal MPSC con timeout devuelve Timeout si no hay mensaje
//     #[test]
//     fn test_mpsc_channel_with_timeout() {
//         let (_tx, rx) = channel::<String>();

//         let result = rx.recv_timeout(Duration::from_millis(10));
//         assert!(matches!(result, Err(RecvTimeoutError::Timeout)));
//     }

//     ///Verifica que la duración de frame para un FPS dado sea correcta
//     #[test]
//     fn test_encoder_config_fps_settings() {
//         const FPS: u32 = 30;
//         let frame_duration = Duration::from_millis(1000 / FPS as u64);

//         assert_eq!(frame_duration.as_millis(), 33);
//     }

//     ///Verifica que el tamaño del buffer sea el esperado
//     #[test]
//     fn test_buffer_size_constants() {
//         let buffer = [0u8; 2048];
//         assert_eq!(buffer.len(), 2048);
//     }
// }
