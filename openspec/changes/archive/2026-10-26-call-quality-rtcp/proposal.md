# Proposal

## Why

El Hito 1 dejó la lógica de calidad (`src/client/call/quality.rs`) como código puro, pero nadie la
usa: el motor RTCP no emite datos de calidad, la pérdida de los RR sigue siendo acumulada desde el
inicio (R8), el RR del par crea en `remote_stats` una entrada con nuestro propio SSRC y la
devolvemos en nuestros reportes (R9), y el jitter que el par informa sobre nuestro audio se
convierte con 90 kHz (R14). Este change es el Hito 2: conecta el módulo de calidad con RTCP, sin
sockets ni hilos en los tests, para que el Hito 3 solo tenga que mostrarlo.

## What Changes

- Se extrae de `rtcp_handler_thread` una función pura `process_rtcp` que procesa un `RtcpPacket`
  sobre `&mut HashMap<PeerId, PeerInfo>` con un `RtcpContext` (SSRC locales de video y audio,
  `now: Duration` desde el inicio de la llamada y la llegada en NTP compacto) y devuelve un
  `RtcpOutcome` (eventos, `force_keyframe` y el peer del BYE). El hilo queda como envoltorio.
- Nueva variante `EngineEvent::CallQuality`, una por bloque de reporte, con sentido (`Envio` o
  `Recepcion`), medio (audio o video), pérdida en %, jitter en ms y RTT opcional en ms:
  - `Envio`: por cada bloque del RR del par sobre uno de nuestros SSRC, con RTT desde LSR y DLSR.
  - `Recepcion`: por cada bloque de nuestro reporte de recepción de cada segundo cuyo SSRC recibió
    RTP en el intervalo, con RTT `None`. Sin RTP nuevo no hay evento, para que R7 pase a "Sin
    datos" si el par se cae sin BYE.
- El jitter se convierte con `quality::jitter_ms` según el SSRC local al que se refiere el bloque:
  90 kHz para video y 48 kHz para audio (R14).
- Los bloques de un RR que no se refieren a nuestros SSRC se filtran y no emiten eventos. Un RR
  truncado, o con `report_count` mayor a los bloques presentes, se descarta sin eventos (R5).
- **BREAKING (comportamiento interno)**: el RR del par ya no crea ni modifica entradas de
  `remote_stats`, y el SR solo actualiza el LSR de una entrada que ya existe (R9). Las entradas
  solo las crea el RTP recibido.
- `build_reception_reports(&mut PeerInfo, now)` se llama dentro del lock sobre el estado real y
  calcula `fraction_lost` por intervalo con `interval_fraction_lost`, guardando `expected_prior` y
  `received_prior` en `RemoteRtcpStats` (R8). Se elimina `calc_fraction_lost`.
- El reloj del motor RTCP es `Duration` desde un `call_start` compartido por los dos hilos RTCP;
  `last_sr_arrival: Instant` pasa a `last_sr_at: Duration` y `compute_dlsr` recibe `now`. Sin SR
  recibido (LSR 0), el DLSR vale 0 (RFC 3550).
- La búsqueda de peer por dirección queda en una sola función de `peer.rs`, y el log del SR
  recibido sale del paquete y no de los eventos (revisión del code review).
- `RemoteRtcpStats::new` y `PeerInfo::new` reemplazan los literales de struct repetidos. Se borra
  `rtp_handler_thread` (`thread.rs`), que no tiene llamadores.
- Sin cambios: el manejo de BYE y PLI, el formato de RTCP en el cable, `src/server/` y la UI
  (`VideoScreen` ignora el evento nuevo hasta el Hito 3).
- Tests `calidad_2_1` a `calidad_2_9`, uno por criterio del Hito 2 de
  `docs/feature/test_aceptacion_calidad.md`.

## Capabilities

### New Capabilities
<!-- Ninguna. -->

### Modified Capabilities
- `call-quality`: se agregan los eventos de calidad que emite el motor RTCP por sentido y medio,
  y las garantías de que BYE, PLI y el formato en el cable no cambian (R12, R13).
- `rtcp-statistics`: pérdida por intervalo en los bloques de reporte (R8); las estadísticas de
  recepción solo las crea el RTP (R9); el LSR solo se guarda en una entrada existente, con la
  llegada como `Duration` desde el inicio de la llamada; el procesamiento de SR y RR deja de crear
  entradas, filtra bloques ajenos, descarta reportes truncados y convierte el jitter con el reloj
  del SSRC local (R5, R14); BYE y PLI pasan por la función pura sin cambiar su comportamiento.

## Impact

- Código modificado: `src/client/thread.rs`, `src/client/rtcp/packet.rs`, `src/client/rtcp/rr.rs`,
  `src/client/peer.rs`, `src/client/call/rtc_engine.rs`, `src/client/threads/video_threads.rs`,
  `src/client/threads/audio_threads.rs`.
- `src/client/ui/video_screen.rs`: el `match` sobre `EngineEvent` de `process_engine_events` es
  exhaustivo y necesita una rama vacía para la variante nueva (el evento se ignora hasta el Hito 3).
- Sin cambios en `src/server/`, en el formato de RTCP en el cable ni en los tests existentes de
  `src/client/rtcp/`. Sin dependencias nuevas.
- Impacto en el Hito 3: `QualityPanel` mantiene un `QualityTracker` por sentido y por medio y los
  combina con `peor()`.
