# Design

## Context

Ver `proposal.md` (Why) y los deltas de `specs/`. Estado actual relevante:

- `rtcp_handler_thread` (`src/client/thread.rs`) procesa SR, RR, BYE y PLI dentro del hilo, con
  `Instant::now()` y `peer_state.lock()` mezclados con la lógica. La rama Rr hace
  `remote_stats.entry(bloque.ssrc).or_insert_with(..)`: como el bloque se refiere a nuestro SSRC,
  crea una entrada 1111 que después `build_reception_reports` le devuelve al par (bucle de R9).
- `rtcp_sender_thread` arma los bloques sobre copias (`get_active_peers().cloned()`), así que no
  puede guardar estado del intervalo, y no recibe `event_tx`.
- `RemoteRtcpStats` se construye con un literal de 11 campos en 6 lugares (`thread.rs:492,549,678`,
  `peer.rs:815`, `video_threads.rs:252`, `audio_threads.rs:266`). `rtp_handler_thread`
  (`thread.rs:678`) no tiene llamadores.
- `PeerState::new` exige dos `UdpSocket` y un certificado DTLS; `PeerInfo` tiene todos sus campos
  `pub` y se arma sin sockets (`insert_dummy_peer`, `peer.rs:927`).
- `RrPacket::from_bytes` corta en el primer bloque incompleto y conserva `header.report_count`.
- Nuestros SSRC salen de `connection.rtp_session_video.ssrc()` y `rtp_session_audio.ssrc()`; el
  SR y el RR salen con el de video.
- Regla 4 de `CLAUDE.md`: los tests `calidad_` no usan `Instant::now`, sockets ni tiempo real.

## Goals / Non-Goals

**Goals:**
- Toda la lógica de RTCP entrante y del reporte de recepción en funciones puras, testeables con un
  mapa de `PeerInfo` armado a mano y un reloj `Duration`.
- Que los hilos queden como envoltorios: lock, llamada, envío de eventos y efectos (`store`,
  `last_seen`, socket).

**Non-Goals:**
- Consumir `EngineEvent::CallQuality` en la UI (`QualityPanel`, Hito 3).
- Corregir el parser de RTCP (ver Riesgos) o `advance_timestamp`.
- Cambiar `last_seen` o `first_arrival` a `Duration` (opción B del explore, descartada).
- Unificar `PeerState::get_peer_by_addr` (versión inmutable, `peer.rs`), que conserva su propia
  copia de la regla de dirección; el hallazgo 5 solo cubre la versión `_mut`. Mejora posible: un
  método `PeerInfo::has_addr` que usen las dos (sugerencia del `/opsx:verify`, fuera de alcance).

## Decisions

### D1. `process_rtcp`: función pura sobre el mapa de peers

```
// src/client/thread.rs
pub struct LocalSsrcs { pub video: u32, pub audio: u32 }
pub struct RtcpContext {
    pub local: LocalSsrcs,
    pub now: Duration,          // desde call_start
    pub arrival_compact: u32,   // (now_ntp() >> 16) as u32, para el RTT
}
#[derive(Default)]
pub struct RtcpOutcome {
    pub events: Vec<EngineEvent>,
    pub force_keyframe: bool,   // PLI
    pub bye_peer: Option<PeerId>,
}
pub fn process_rtcp(packet: &RtcpPacket, addr: SocketAddr,
                    peers: &mut HashMap<PeerId, PeerInfo>, ctx: &RtcpContext) -> RtcpOutcome
```

El hilo: `from_bytes` → lock → `process_rtcp(&pkt, addr, &mut state.peers, &ctx)` → si
`bye_peer`, `last_seen = Instant::now()` → unlock → envía `events` → si `force_keyframe`,
`store(true)`. La búsqueda por dirección y por SSRC se hace sobre el mapa (lo que hoy hacen
`get_peer_by_addr_mut` y el `find` del BYE). La regla de búsqueda por dirección vive en una sola
función libre de `peer.rs`, `find_peer_by_addr_mut(&mut HashMap<PeerId, PeerInfo>, &SocketAddr)`,
que usan `process_rtcp` y `PeerState::get_peer_by_addr_mut` (hallazgo 5 del code review: había
dos copias).

El log "SR recibido" sale del paquete en `rtcp_handler_thread`, en el mismo `match` previo al lock
que loguea BYE y PLI (dirección, SSRC emisor y NTP compacto), y no de los eventos emitidos: así se
loguea todo SR recibido, aunque no emita `RtcpStats` (hallazgo 6 del code review).

Alternativas descartadas: recibir `&mut PeerInfo` (el BYE busca entre todos los peers por SSRC);
recibir `&mut PeerState` (no se puede construir sin sockets); un constructor de test de
`PeerState` con sockets opcionales (toca ICE, DTLS y SCTP).

### D2. Reloj: `Duration` desde `call_start`, con la excepción (A)

- `RtcEngine` crea `call_start: Instant` una vez, antes de lanzar los hilos, y lo pasa a
  `rtcp_handler_thread` y a `rtcp_sender_thread`. Cada hilo calcula `now = call_start.elapsed()`.
  Tiene que ser el mismo origen: el DLSR es la resta entre el `now` del sender y el `last_sr_at`
  que guardó el handler.
- `RemoteRtcpStats.last_sr_arrival: Instant` pasa a `last_sr_at: Duration`, y
  `compute_dlsr(stats, now: Duration)` devuelve `now.saturating_sub(last_sr_at)` en 1/65536 s,
  saturado a `u32::MAX`, y 0 si `last_sr_ntp` es 0 (nunca llegó un SR; RFC 3550). Sin esa guarda,
  `last_sr_at` arranca en `Duration::ZERO` y el DLSR sería el tiempo desde `call_start` (hallazgo 2
  del code review).
- `process_rtcp` no toca `last_seen`: devuelve `bye_peer` y el hilo lo actualiza con
  `Instant::now()` (solo lo usa `cleanup_inactive`).
- **Excepción a la regla 4 (opción A):** `PeerInfo::new` y `RemoteRtcpStats::new` crean
  internamente los `Instant` de `last_seen` y `first_arrival`. **El `Instant` interno de los
  constructores es opaco; ningún test compara tiempos derivados de él.** `first_arrival` es el
  origen del jitter y se cancela en `D`; `last_seen` no participa del cálculo de calidad. En el
  código de los tests no aparece `Instant::now`.

Alternativa descartada (B): pasar `last_seen` y `first_arrival` a `Duration`; toca ICE,
`cleanup_inactive` y los hilos RTP de `threads/`, fuera del alcance del hito.

### D3. Constructores en lugar de literales

```
RemoteRtcpStats::new(base_seq: u32, first_rtp_timestamp: u32, clock_rate: u32) -> Self
    // highest_seq = base_seq; contadores, jitter, transit, LSR y priors en 0;
    // last_sr_at = Duration::ZERO; first_arrival = Instant::now()
PeerInfo::new(id: PeerId, remote_addr: SocketAddr, ice_ufrag: String) -> Self
    // last_seen = Instant::now(); is_active = false; Option en None; colecciones vacías
```

Reemplazan los literales de `video_threads.rs`, `audio_threads.rs`, `set_peer_ssrc` y los dos de
`PeerInfo` (`add_peer`, con `..PeerInfo::new(..)` para los campos que fija; e
`insert_dummy_peer`). Los literales de las ramas Sr y Rr desaparecen (D5) y `rtp_handler_thread`
se borra. En los hilos RTP, `first_arrival` pasa a ser el instante de construcción en vez del
`arrival` capturado antes; `Instant::duration_since` satura a 0 si `arrival` es anterior, y el
desfase de microsegundos es una constante que se cancela en el jitter.

Alternativa descartada: `Default` para `RemoteRtcpStats` (`Instant` no implementa `Default`).

### D4. Pérdida por intervalo dentro del lock

```
// src/client/rtcp/packet.rs
pub fn build_reception_reports(peer: &mut PeerInfo, now: Duration) -> Vec<ReceptionReportBlock>
  por cada (ssrc, stats):
    expected = highest_seq.wrapping_sub(base_seq).wrapping_add(1)
    fraction_lost = interval_fraction_lost(expected.wrapping_sub(expected_prior),
                                           packets_received.wrapping_sub(received_prior))
    expected_prior = expected; received_prior = packets_received
    dlsr = compute_dlsr(stats, now)
```

`rtcp_sender_thread` toma el lock, recorre los peers activos con `values_mut()`, arma bloques y
eventos de recepción (D6) sobre el estado real, guarda `(remote_addr, bloques, eventos)` y suelta
el lock antes de enviar RR, SR y eventos. Se elimina `calc_fraction_lost` (hallazgo 4 del Hito 1: desbordaba si
`highest_seq < base_seq`); las restas `wrapping` y el `u64` de `interval_fraction_lost` no pueden
desbordar. Priors en 0 = el primer intervalo cuenta desde `base_seq` (A.3).

`rtcp_sender_thread` pierde el parámetro `_logger`, que no se usaba: al sumar `event_tx` y
`call_start` habría quedado con 8 parámetros, y `clippy::too_many_arguments` avisa desde 8 (según
`CLAUDE.md`, ningún cambio puede sumar avisos de clippy a la línea base). Con el cambio queda en 7.

### D5. SR y RR no crean entradas (R9)

- Sr: si `remote_stats` tiene la entrada del SSRC emisor, actualiza `last_sr_ntp` y
  `last_sr_at = ctx.now` y emite `RtcpStats` como hoy (salvo con `clock_rate` 0, ver D6); si no,
  no hace nada. Es el MODIFIED de "LSR y DLSR de cada bloque de reporte" y de "Procesamiento de
  SR entrantes".
- Rr: no toca `remote_stats`. Si `rr.header.report_count as usize != rr.reports.len()`, descarta
  el paquete entero (RR truncado, R5) sin eventos. Por cada bloque, `media_of(bloque.ssrc,
  &ctx.local)`:
  - video local → (Video, 90 000); audio local → (Audio, 48 000); otro → se ignora el bloque.
  - emite `RtcpStats` (source Rr) y, si la muestra es válida, `CallQuality` de envío (D6).

Al no existir la entrada 1111, `build_reception_reports` no la reporta: no hace falta filtrar
nuestros SSRC al armar los bloques.

Excepción: `PeerState::set_peer_ssrc` (`peer.rs`) sigue creando una entrada vacía en
`remote_stats` al registrar un SSRC, sin RTP. Solo la usa un test de `peer.rs`
(`test_peer_ssrc_and_stats`) y ningún camino de producción, así que no se modifica en este change.

### D6. `EngineEvent::CallQuality`

```
// src/client/call/rtc_engine.rs
pub enum QualityDirection { Envio, Recepcion }
pub struct CallQualityEvent {
    pub direction: QualityDirection,
    pub media: RtcpMediaKind,      // reutiliza el enum existente
    pub sample: QualitySample,     // pérdida %, jitter ms, RTT Option<ms>, ya validada (R5)
}
EngineEvent::CallQuality(CallQualityEvent)
```

- Envío (rama Rr): `QualitySample::new(loss_percent(fl), jitter_ms(j, clock)?,
  compact_rtt_ms(ctx.arrival_compact, lsr, dlsr))`. Si cualquiera da `Err`, el bloque no emite
  `CallQuality` (sí su `RtcpStats`). Así una muestra fuera de rango nunca llega a la UI.
- Recepción: `reception_report(peer: &mut PeerInfo, now) -> (Vec<ReceptionReportBlock>,
  Vec<EngineEvent>)` en `thread.rs` llama a `build_reception_reports` y arma un evento por bloque
  con el `clock_rate` de la entrada (48 000 → Audio, otro → Video) y RTT `None`, solo para las
  entradas que recibieron RTP desde el reporte anterior. Antes de llamar a
  `build_reception_reports` (que actualiza `received_prior`), anota qué entradas tienen
  `packets_received != received_prior`; los bloques de las demás se envían igual pero no emiten
  evento. Sin esto, un par que se cae sin BYE deja las estadísticas congeladas y cada segundo sale
  una muestra con pérdida 0 %, así que R7 nunca lleva a "Sin datos" (hallazgo 1 del code review).
  Queda en
  `thread.rs` y no en `rtcp/packet.rs` para que `rtcp/` no dependa de `call/`.
- Un evento por bloque (opción a del explore). **Impacto en el Hito 3:** `QualityPanel` mantiene un
  `QualityTracker` por sentido y por medio y los combina con `peor()`; con un tracker por sentido,
  las muestras alternadas de audio y video romperían la histéresis de R6. El code review (hallazgo
  7) contó unas 4 muestras por segundo en total; con un tracker por sentido y por medio, cada uno
  recibe una por segundo y los "3 reportes seguidos" de R6 siguen contando reportes. No aplica
  mientras el Hito 3 respete esta estructura.
- La conversión de jitter de las ramas Sr y Rr usa `quality::jitter_ms` (guarda de `clock_rate`
  0, hallazgo 5 del Hito 1); las tres copias de `thread.rs` desaparecen. En la rama Sr, un
  `clock_rate` 0 no emite `RtcpStats`.
- `VideoScreen::process_engine_events` suma la rama `EngineEvent::CallQuality(_) => {}`.

### D7. Tests

- `calidad_2_1`, `2_2`, `2_3`, `2_6`, `2_7` y `2_9` en el módulo de tests de `thread.rs`, con un
  fixture que arma `HashMap<PeerId, PeerInfo>` con bob (`PeerInfo::new`, dirección fija, SSRC 2222)
  y `RtcpContext { local: {1111, 1112}, now, arrival_compact: 0x0001_C000 }`. Los RR se arman
  con `RrPacket`. Para 2.7, los bytes truncados se parsean con `RrPacket::from_bytes`, que no
  necesita `Logger` (`RtcpPacket::from_bytes` lo pide y `Logger::new` escribe en `logs/`); el
  mismo test procesa un RR completo con jitter de 11 s (990 000 ticks) y verifica que sale su
  `RtcpStats` y ningún `CallQuality` (regla 2 de `CLAUDE.md`: valores fuera de rango).
- `calidad_2_1` verifica además que el bloque sobre 2222 no emite `RtcpStats` ni `CallQuality`.
- `calidad_2_4` en el módulo de tests de `packet.rs` (`build_reception_reports` sobre un
  `PeerInfo` con `RemoteRtcpStats::new` y contadores fijados a mano). `calidad_2_5` en `thread.rs`
  (`reception_report`).
- `calidad_2_8` compara `to_bytes()` de los RR y SR de los tests existentes de `rr.rs` y `sr.rs`
  contra arreglos de bytes literales calculados en `v0.1.0-baseline`, en un `git worktree`
  temporal sobre ese tag (fuera del árbol de trabajo, que no se toca). Es una regresión: pasa desde
  la fase roja, y así se registra.
- Comparaciones de `f64` con tolerancia (`clippy::float_cmp`).
- Revisión del code review (tasks del grupo 4): `calidad_2_5` suma una segunda llamada a
  `reception_report` sin RTP nuevo; `dlsr_cero_sin_sr_previo` (`packet.rs`) cubre el escenario
  "DLSR 0 sin SR previo"; `sdes_tipico_no_emite_calidad` (`thread.rs`) parsea un SDES con un
  CNAME (tipo 202) con `RrPacket::from_bytes`, que es lo que hace `RtcpPacket::from_bytes` con un
  tipo desconocido, y verifica que `process_rtcp` no emite eventos. Los dos últimos no llevan
  prefijo `calidad_` porque no son criterios de `test_aceptacion_calidad.md`.

## Risks / Trade-offs

- [Los bloques sobre nuestro audio llegan con LSR 0, porque nuestro SR sale con el SSRC de video y
  el par solo guarda LSR en esa entrada] → El RTT de audio es "sin dato" (R4) y no baja el nivel;
  el de video sí se mide. Se acepta. Con la cámara apagada el cliente sigue enviando RTP de video
  (frames negros, `camera.rs`), así que el par tiene la entrada de nuestro SSRC de video, acepta
  el SR y el RTT de video se mide igual (hallazgo 3 del code review). Si no hay cámara física,
  `start_camera` falla, no sale RTP de video, el par descarta nuestros SR y nuestro RTT de envío
  es siempre "sin dato"; también se acepta.
- [`RtcpPacket::from_bytes` interpreta un tipo desconocido (por ejemplo SDES, 202) como RR y puede
  producir bloques basura] → Fuera de alcance (formato y parser sin cambios). Mitigación parcial:
  el filtro por SSRC local y la validación de R5. Un SDES típico (un CNAME) no alcanza a formar un
  bloque de 24 bytes y su `report_count` no coincide, así que se descarta;
  `sdes_tipico_no_emite_calidad` lo verifica (hallazgo 4 del code review).
- [El parser no extiende el signo de los 24 bits de `cumulative_lost`] → Fuera de alcance; el
  indicador no usa `cumulative_lost`.
- [Un SR que llega antes del primer RTP ya no crea la entrada, así que ese LSR se pierde] → Se
  recupera con el SR siguiente (1 s). Evita la entrada con `base_seq` 0 que daba ~255 de pérdida
  en el primer intervalo.
- [Excepción (A) a la regla 4] → Los `Instant` internos no se comparan en ningún test; queda
  documentado en D2.
- [`build_reception_reports` ahora corre dentro del lock] → Es O(entradas) por segundo, sin I/O;
  el envío sigue fuera del lock.
- [`QualityThresholds` no valida buena ≤ mala ni NaN] → Pendiente del Hito 3 (hallazgo 6).

## Migration Plan

Sin migración: estado en memoria por llamada. El formato en el cable no cambia, así que un cliente
con este change interopera con uno de la línea base (cuyos bloques sobre su propio SSRC se filtran).
