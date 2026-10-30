//! Hito 4: alice y bob intercambian RTP y reportes RTCP en memoria, con una red simulada y un
//! reloj simulado. Sin sockets, hilos, cámara ni tiempo real.
//!
//! Cada lado arma sus reportes como `rtcp_sender_thread` (`rtcp_rr`, `rtcp_sr`, `rtcp_outputs`),
//! los procesa como `rtcp_handler_thread` (`process_rtcp`) y los muestra como `VideoScreen`
//! (`drain_engine_events` y `QualityPanel`). Solo hay video: los slots de audio quedan en
//! "Sin datos", que no empeora el nivel (R1).

use room_rtc::client::{
    call::{
        quality::{classify, QualityLevel, QualitySample, QualityThresholds},
        rtc_engine::{EngineEvent, QualityDirection, RtcpMediaKind},
    },
    peer::{PeerId, PeerInfo},
    rtcp::{
        packet::{update_remote_rtcp_stats, RtcpPacket},
        rr::{RemoteRtcpStats, RrPacket},
        sr::{LocalRtcpStats, SrPacket},
    },
    thread::{process_rtcp, rtcp_outputs, rtcp_rr, rtcp_sr, LocalSsrcs, RtcpContext, RtcpOutput},
    ui::quality_panel::{drain_engine_events, QualityPanel},
};
use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::mpsc::{self, Receiver, Sender},
    time::Duration,
};

const ALICE: usize = 0;
const BOB: usize = 1;
const SSRC_ALICE: u32 = 1111;
const SSRC_BOB: u32 = 2222;
/// SSRC de audio locales: `process_rtcp` los necesita, pero en estos tests no hay audio.
const SSRC_AUDIO_ALICE: u32 = 1112;
const SSRC_AUDIO_BOB: u32 = 2223;

const PASO: Duration = Duration::from_millis(5);
const CADA_RTP_MS: u128 = 20;
const CADA_REPORTE_MS: u128 = 1000;
const RETARDO: Duration = Duration::from_millis(25);
/// Segundos NTP del inicio de la llamada; cualquier valor distinto de 0 sirve.
const NTP_BASE: u64 = 3_900_000_000;

/// NTP de 64 bits del instante `t` de la llamada.
fn ntp(t: Duration) -> u64 {
    ((NTP_BASE + t.as_secs()) << 32) | ((u64::from(t.subsec_nanos()) << 32) / 1_000_000_000)
}

/// NTP compacto (los 32 bits centrales, en 1/65536 s) del instante `t`.
fn compacto(t: Duration) -> u32 {
    (ntp(t) >> 16) as u32
}

/// Un sentido de la red: retardo fijo, descarte periódico de RTP y corte total.
#[derive(Clone, Copy)]
struct Red {
    retardo: Duration,
    /// Descarta el RTP con `seq % n == n - 1`.
    descarta_1_de: Option<u16>,
    cortada: bool,
}

impl Red {
    fn limpia() -> Self {
        Red {
            retardo: RETARDO,
            descarta_1_de: None,
            cortada: false,
        }
    }
}

enum Paquete {
    Rtp { ssrc: u32, seq: u16, ts: u32 },
    Rtcp(Vec<u8>),
}

struct EnVuelo {
    llegada: Duration,
    destino: usize,
    paquete: Paquete,
}

/// Una muestra de calidad que llegó al panel y cómo quedó su fila después de procesarla.
struct Muestra {
    t: Duration,
    fila: &'static str,
    nivel: QualityLevel,
    fila_despues: &'static str,
}

struct Lado {
    ssrc: u32,
    local_ssrcs: LocalSsrcs,
    par: PeerId,
    addr_del_par: SocketAddr,
    peers: HashMap<PeerId, PeerInfo>,
    local: LocalRtcpStats,
    seq: u16,
    panel: QualityPanel,
    tx: Sender<EngineEvent>,
    rx: Receiver<EngineEvent>,
    primera_llegada: HashMap<u32, Duration>,
    ultimo_evento: Option<Duration>,
    ultima_muestra_envio: Option<QualitySample>,
    primera_buena: Option<Duration>,
    pendientes: Vec<(&'static str, QualityLevel)>,
    muestras: Vec<Muestra>,
}

impl Lado {
    fn nuevo(ssrc: u32, ssrc_audio: u32, par: &str, addr_del_par: SocketAddr) -> Self {
        let par = PeerId(par.to_string());
        let mut peer = PeerInfo::new(par.clone(), addr_del_par, par.0.clone());
        peer.is_active = true;
        let mut peers = HashMap::new();
        peers.insert(par.clone(), peer);
        let (tx, rx) = mpsc::channel();
        Lado {
            ssrc,
            local_ssrcs: LocalSsrcs {
                video: ssrc,
                audio: ssrc_audio,
            },
            par,
            addr_del_par,
            peers,
            local: LocalRtcpStats::default(),
            seq: 0,
            panel: QualityPanel::new(QualityThresholds::default()),
            tx,
            rx,
            primera_llegada: HashMap::new(),
            ultimo_evento: None,
            ultima_muestra_envio: None,
            primera_buena: None,
            pendientes: Vec::new(),
            muestras: Vec::new(),
        }
    }

    /// Encola un evento para la UI, como hacen los hilos, y anota lo que el panel no expone.
    fn recibir_evento(&mut self, ev: EngineEvent, t: Duration, umbrales: &QualityThresholds) {
        if let EngineEvent::CallQuality(cq) = &ev {
            let fila = fila(cq.direction, &cq.media);
            self.ultimo_evento = Some(t);
            if fila == "Envío video" {
                self.ultima_muestra_envio = Some(cq.sample);
            }
            self.pendientes.push((fila, classify(&cq.sample, umbrales)));
        }
        self.tx
            .send(ev)
            .expect("el canal de la llamada está abierto");
    }

    /// El frame de `VideoScreen`: vacía el canal en el panel.
    fn dibujar(&mut self, t: Duration) {
        drain_engine_events(&self.rx, &mut self.panel, t, |_| {});
        if self.primera_buena.is_none() && self.panel.level(t) == QualityLevel::Buena {
            self.primera_buena = Some(t);
        }
        for (fila, nivel) in std::mem::take(&mut self.pendientes) {
            let fila_despues = nivel_de_fila(&self.panel, t, fila);
            self.muestras.push(Muestra {
                t,
                fila,
                nivel,
                fila_despues,
            });
        }
    }
}

/// Título de la fila del detalle que corresponde a un sentido y un medio.
fn fila(direction: QualityDirection, media: &RtcpMediaKind) -> &'static str {
    match (direction, media) {
        (QualityDirection::Envio, RtcpMediaKind::Video) => "Envío video",
        (QualityDirection::Envio, RtcpMediaKind::Audio) => "Envío audio",
        (QualityDirection::Recepcion, RtcpMediaKind::Video) => "Recepción video",
        (QualityDirection::Recepcion, RtcpMediaKind::Audio) => "Recepción audio",
    }
}

/// Nivel que muestra una fila del detalle en `t`.
fn nivel_de_fila(panel: &QualityPanel, t: Duration, fila: &str) -> &'static str {
    panel
        .view(t)
        .rows
        .iter()
        .find(|row| row.title == fila)
        .map(|row| row.level_label)
        .expect("el detalle tiene una fila por sentido y medio")
}

fn encolar(cola: &mut Vec<EnVuelo>, red: Red, t: Duration, destino: usize, paquete: Paquete) {
    if !red.cortada {
        cola.push(EnVuelo {
            llegada: t + red.retardo,
            destino,
            paquete,
        });
    }
}

/// Alice y bob con la red entre ellos (`redes[ALICE]` va de alice a bob) y el reloj de la llamada.
struct Llamada {
    lados: [Lado; 2],
    redes: [Red; 2],
    cola: Vec<EnVuelo>,
    t: Duration,
    umbrales: QualityThresholds,
}

impl Llamada {
    fn nueva() -> Self {
        let addr_alice = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 5000);
        let addr_bob = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 2)), 5000);
        Llamada {
            lados: [
                Lado::nuevo(SSRC_ALICE, SSRC_AUDIO_ALICE, "bob", addr_bob),
                Lado::nuevo(SSRC_BOB, SSRC_AUDIO_BOB, "alice", addr_alice),
            ],
            redes: [Red::limpia(), Red::limpia()],
            cola: Vec::new(),
            t: Duration::ZERO,
            umbrales: QualityThresholds::default(),
        }
    }

    /// Simula pasos de 5 ms hasta `fin` inclusive.
    fn avanzar_hasta(&mut self, fin: Duration) {
        while self.t <= fin {
            self.paso();
            self.t += PASO;
        }
    }

    fn paso(&mut self) {
        let t = self.t;
        let (llegan, siguen): (Vec<EnVuelo>, Vec<EnVuelo>) = std::mem::take(&mut self.cola)
            .into_iter()
            .partition(|p| p.llegada <= t);
        self.cola = siguen;
        for en_vuelo in llegan {
            self.entregar(en_vuelo);
        }
        for i in [ALICE, BOB] {
            if t.as_millis().is_multiple_of(CADA_RTP_MS) {
                self.enviar_rtp(i);
            }
            if !t.is_zero() && t.as_millis().is_multiple_of(CADA_REPORTE_MS) {
                self.enviar_reportes(i);
            }
        }
        for lado in &mut self.lados {
            lado.dibujar(t);
        }
    }

    fn enviar_rtp(&mut self, i: usize) {
        let t = self.t;
        let red = self.redes[i];
        let lado = &mut self.lados[i];
        let seq = lado.seq;
        lado.seq = seq.wrapping_add(1);
        let ts = (t.as_millis() as u32).wrapping_mul(90);
        lado.local.packets_sent += 1;
        lado.local.bytes_sent += 1_000;
        lado.local.last_rtp_timestamp = ts;
        let descartado = red.descarta_1_de.is_some_and(|n| seq % n == n - 1);
        if !descartado {
            let paquete = Paquete::Rtp {
                ssrc: lado.ssrc,
                seq,
                ts,
            };
            encolar(&mut self.cola, red, t, 1 - i, paquete);
        }
    }

    /// El ciclo de 1 s de `rtcp_sender_thread` para el par de este lado.
    fn enviar_reportes(&mut self, i: usize) {
        let t = self.t;
        let red = self.redes[i];
        let lado = &mut self.lados[i];
        let peer = lado
            .peers
            .get_mut(&lado.par)
            .expect("el par está en el mapa");
        let (bloques, rr, eventos) = rtcp_rr(peer, lado.ssrc, t);
        let sr = rtcp_sr(lado.ssrc, bloques, &lado.local, ntp(t));
        for salida in rtcp_outputs(eventos, rr, sr) {
            match salida {
                RtcpOutput::Event(ev) => lado.recibir_evento(ev, t, &self.umbrales),
                RtcpOutput::Packet(paquete) => encolar(
                    &mut self.cola,
                    red,
                    t,
                    1 - i,
                    Paquete::Rtcp(paquete.to_bytes()),
                ),
            }
        }
    }

    fn entregar(&mut self, en_vuelo: EnVuelo) {
        let t = self.t;
        let lado = &mut self.lados[en_vuelo.destino];
        match en_vuelo.paquete {
            Paquete::Rtp { ssrc, seq, ts } => {
                // Lo mismo que hace el hilo de RTP de video (`video_threads.rs`) con cada paquete,
                // con la llegada tomada del reloj simulado.
                let primera = *lado.primera_llegada.entry(ssrc).or_insert(t);
                let peer = lado
                    .peers
                    .get_mut(&lado.par)
                    .expect("el par está en el mapa");
                peer.ssrcs.insert(ssrc);
                let stats = peer
                    .remote_stats
                    .entry(ssrc)
                    .or_insert_with(|| RemoteRtcpStats::new(u32::from(seq), ts, 90_000));
                let llegada = stats.first_arrival + (t - primera);
                update_remote_rtcp_stats(stats, seq, ts, llegada);
            }
            Paquete::Rtcp(bytes) => {
                // El cable: se parsea con los parsers de cada paquete, que no escriben logs,
                // según el tipo del byte 1 (200 SR, 201 RR).
                let paquete = match bytes.get(1) {
                    Some(200) => RtcpPacket::Sr(SrPacket::from_bytes(&bytes)),
                    Some(201) => RtcpPacket::Rr(RrPacket::from_bytes(&bytes)),
                    otro => panic!("tipo RTCP inesperado en el cable: {otro:?}"),
                };
                let ctx = RtcpContext {
                    local: lado.local_ssrcs,
                    now: t,
                    arrival_compact: compacto(t),
                };
                let salida = process_rtcp(&paquete, lado.addr_del_par, &mut lado.peers, &ctx);
                for ev in salida.events {
                    lado.recibir_evento(ev, t, &self.umbrales);
                }
            }
        }
    }
}

/// Comprueba que la fila, desde `desde`, sigue en "Mala" con uno y dos reportes "Buena"
/// seguidos y pasa a "Buena" con el tercero (R6). Otro nivel en el medio reinicia la cuenta.
fn vuelve_a_buena_al_tercer_reporte(lado: &Lado, fila: &str, desde: Duration) {
    let mut seguidas = 0;
    for muestra in lado
        .muestras
        .iter()
        .filter(|m| m.fila == fila && m.t > desde)
    {
        seguidas = if muestra.nivel == QualityLevel::Buena {
            seguidas + 1
        } else {
            0
        };
        match seguidas {
            1 | 2 => assert_eq!(
                muestra.fila_despues, "Mala",
                "la fila {fila} con {seguidas} reportes \"Buena\" seguidos (t = {:?})",
                muestra.t
            ),
            3 => {
                assert_eq!(
                    muestra.fila_despues, "Buena",
                    "la fila {fila} con el tercer reporte \"Buena\" (t = {:?})",
                    muestra.t
                );
                return;
            }
            _ => {}
        }
    }
    panic!("la fila {fila} no recibió tres reportes \"Buena\" seguidos después de {desde:?}");
}

#[test]
fn calidad_4_1_red_limpia_llega_a_buena() {
    let mut llamada = Llamada::nueva();
    let cinco = Duration::from_secs(5);

    llamada.avanzar_hasta(cinco);

    let [alice, bob] = &llamada.lados;
    assert_eq!(
        alice.panel.level(cinco),
        QualityLevel::Buena,
        "alice a los 5 s"
    );
    assert_eq!(bob.panel.level(cinco), QualityLevel::Buena, "bob a los 5 s");
    for (nombre, lado) in [("alice", alice), ("bob", bob)] {
        let primera = lado.primera_buena.expect("llegó a \"Buena\"");
        assert!(primera < cinco, "{nombre} llegó a \"Buena\" en {primera:?}");
    }
    let rtt = alice
        .ultima_muestra_envio
        .as_ref()
        .and_then(QualitySample::rtt_ms)
        .expect("alice tiene RTT de envío");
    assert!((rtt - 50.0).abs() <= 1.0, "RTT de envío de alice: {rtt} ms");
}

#[test]
fn calidad_4_2_perdida_simulada_lleva_a_mala() {
    let mut llamada = Llamada::nueva();
    let cinco = Duration::from_secs(5);
    llamada.redes[ALICE].descarta_1_de = Some(8);

    llamada.avanzar_hasta(cinco);

    let [alice, bob] = &llamada.lados;
    assert_eq!(nivel_de_fila(&alice.panel, cinco, "Envío video"), "Mala");
    assert_eq!(nivel_de_fila(&bob.panel, cinco, "Recepción video"), "Mala");

    llamada.redes[ALICE] = Red::limpia();
    llamada.avanzar_hasta(Duration::from_secs(12));

    let [alice, bob] = &llamada.lados;
    vuelve_a_buena_al_tercer_reporte(alice, "Envío video", cinco);
    vuelve_a_buena_al_tercer_reporte(bob, "Recepción video", cinco);
}

#[test]
fn calidad_4_3_reportes_cortados_sin_datos_a_los_5_s() {
    let mut llamada = Llamada::nueva();
    let tres = Duration::from_secs(3);
    let fin = Duration::from_secs(13);

    llamada.avanzar_hasta(tres);
    let [alice, bob] = &llamada.lados;
    assert_eq!(alice.panel.level(tres), QualityLevel::Buena);
    assert_eq!(bob.panel.level(tres), QualityLevel::Buena);
    // Los reportes de bob mantienen "Buena" en alice, no solo su propia recepción.
    assert_eq!(nivel_de_fila(&alice.panel, tres, "Envío video"), "Buena");
    assert_eq!(
        nivel_de_fila(&alice.panel, tres, "Recepción video"),
        "Buena"
    );

    // Después del corte, alice emite un último evento de recepción con el RTP que estaba en vuelo.
    llamada.redes[BOB].cortada = true;
    let seis = Duration::from_secs(6);
    llamada.avanzar_hasta(seis);
    let alice = &llamada.lados[ALICE];
    let ultimo = alice
        .ultimo_evento
        .expect("alice recibió eventos de calidad");
    let ultima = alice.muestras.last().expect("alice registró muestras");
    assert_eq!((ultima.t, ultima.fila), (ultimo, "Recepción video"));
    let sin_datos = ultimo + Duration::from_secs(5);
    assert!(
        ultimo + Duration::from_millis(4_900) > seis && sin_datos <= fin,
        "último evento en {ultimo:?}"
    );

    // Frame a frame, como lo dibuja VideoScreen, hasta los 5 s sin eventos.
    while llamada.t <= sin_datos {
        let t = llamada.t;
        llamada.paso();
        llamada.t += PASO;
        let alice = &llamada.lados[ALICE];
        assert_eq!(alice.ultimo_evento, Some(ultimo), "evento nuevo en {t:?}");
        let (nivel, fila) = if t < sin_datos {
            (QualityLevel::Buena, "Buena")
        } else {
            (QualityLevel::SinDatos, "Sin datos")
        };
        assert_eq!(
            alice.panel.level(t),
            nivel,
            "nivel en {t:?} (último {ultimo:?})"
        );
        assert_eq!(
            nivel_de_fila(&alice.panel, t, "Recepción video"),
            fila,
            "fila \"Recepción video\" en {t:?} (último {ultimo:?})"
        );
    }
}
