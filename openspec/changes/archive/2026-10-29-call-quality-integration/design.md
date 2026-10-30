# Design

## Context

Ver `proposal.md` (Why) y el delta de `specs/`. Estado actual relevante:

- `rtcp_sender_thread` (`src/client/thread.rs:385`), cada 1 s:
  1. Con el lock de `peer_state`, llama `reception_report(peer, now)` por cada peer activo
     (bloques y eventos de calidad de sentido recepción) y suelta el lock.
  2. Si no hubo peers activos, sigue con el ciclo siguiente sin tomar `local_stats`.
  3. Toma el lock de `local_stats` y lo mantiene mientras, por cada peer, envía los eventos,
     arma y envía el `RrPacket` si hay bloques, y arma y envía el `SrPacket` si
     `packets_sent > 0`, con `ntp_timestamp: now_ntp()` (`SystemTime`). Así los contadores del
     SR y su NTP corresponden al mismo instante. `report_count` es la cantidad de bloques en
     los dos paquetes, y `length` va en 0 (lo calcula `to_bytes`).
- El único otro hilo que toma `local_stats` es `rtp_sender_thread` (`thread.rs:224`, `:243`),
  y no toma `peer_state`.
- Funciones puras que ya son públicas: `process_rtcp`, `RtcpContext`, `LocalSsrcs`,
  `reception_report` (`thread.rs`); `build_reception_reports`, `update_remote_rtcp_stats`
  (`rtcp/packet.rs`); `QualityPanel::{new, level, view}` y `drain_engine_events`
  (`ui/quality_panel.rs`); `classify` (`call/quality.rs`). `PeerInfo::new` arma un peer sin
  sockets. Los paquetes RTCP no derivan `PartialEq`.
- La entrada de `remote_stats` de un SSRC la crea el hilo de RTP de cada medio
  (`video_threads.rs:250`, `audio_threads.rs:264`) con `entry(..).or_insert_with(RemoteRtcpStats::new(..))`
  seguido de `update_remote_rtcp_stats` con la llegada del reloj del sistema. Eso no es una
  función aparte.
- `update_remote_rtcp_stats` recibe la llegada como `Instant` y calcula el tránsito contra
  `stats.first_arrival`, que fija `RemoteRtcpStats::new` con el reloj del sistema.
- Parsers sin `Logger`: `RrPacket::from_bytes` y `SrPacket::from_bytes`.
  `RtcpPacket::from_bytes` pide un `&Logger`, que escribe en `logs/`.
- `calidad.yml`: `cargo test` (incluye `tests/`), `cargo valgrind test --lib` y
  `cargo llvm-cov --lib`. No hay ningún directorio `tests/` todavía.
- El hook Stop corre `cargo test` (con `--skip calidad_` si existe `.claude/fase-roja`) y
  `cargo clippy --all-targets`. `--skip` aplica a todos los binarios de test, incluido el de
  `tests/`.
- R3 y el test 1.13: con 90 de 100 recibidos, `fraction_lost` vale 25, que es 9,77 %, por
  debajo del umbral de "Mala" (10 %).

## Goals / Non-Goals

**Goals:**
- Que el armado de RR y SR se pueda ejercitar sin hilos ni reloj del sistema, sin cambiar los
  bytes, el orden de lo que se envía ni el orden de los locks.
- Un test de integración determinista que recorra RTP → estadísticas → RR/SR en bytes →
  `process_rtcp` → eventos → `QualityPanel`, con los dos clientes.

**Non-Goals:**
- Extraer de los hilos de RTP la creación y actualización de la entrada de `remote_stats`.
  El test repite esas dos llamadas (ver Riesgos).
- Audio en el test de integración: con solo video, los slots de audio quedan en "Sin datos",
  que no empeora el nivel (R1). El audio ya lo cubren 2.9 y los tests del Hito 3. La
  limitación se documenta (D6).
- Cambiar `calidad.yml` para que la cobertura o valgrind incluyan `tests/`.
- Probar BYE, PLI o la UI con egui en el test de integración: ya los cubren 2.6 y el Hito 3.
- Testear el filtro `is_active` ni los envíos a los canales: quedan en el hilo y se revisan en
  el diff.

## Decisions

### D1. Tres funciones puras y el mismo orden de locks

Una sola función con `local` y `ntp` obligaría a leer `local_stats` y el NTP antes o durante el
lock de `peer_state`: o se separan los contadores del NTP, o se anidan los dos locks. Por eso el
armado se separa en dos funciones, una por lock, y una tercera fija el orden de salida:

```rust
/// Bloques de reporte, RR (si hay bloques) y eventos de calidad de sentido recepción de un peer.
pub fn rtcp_rr(
    peer: &mut PeerInfo,
    local_ssrc: u32,
    now: Duration,
) -> (Vec<ReceptionReportBlock>, Option<RtcpPacket>, Vec<EngineEvent>)

/// SR con los bloques del RR, si somos emisores (`packets_sent > 0`).
pub fn rtcp_sr(
    local_ssrc: u32,
    blocks: Vec<ReceptionReportBlock>,
    local: &LocalRtcpStats,
    ntp: u64,
) -> Option<RtcpPacket>

/// Lo que se envía por un peer, en orden.
pub enum RtcpOutput { Event(EngineEvent), Packet(RtcpPacket) }
pub fn rtcp_outputs(
    events: Vec<EngineEvent>,
    rr: Option<RtcpPacket>,
    sr: Option<RtcpPacket>,
) -> Vec<RtcpOutput>   // eventos, después el RR y después el SR
```

- `rtcp_rr` llama `reception_report(peer, now)` y arma el `RtcpPacket::Rr` con los campos de
  hoy (`version` 2, `padding` false, `length` 0, `report_count` = bloques, `ssrc` local). Con
  0 bloques devuelve `None`.
- `rtcp_sr` arma el `RtcpPacket::Sr` con los campos de hoy (`ntp_timestamp: ntp`,
  `rtp_timestamp`, `packet_count` y `octet_count` de `local`, `report_count` = bloques,
  `reports` = bloques). Con `packets_sent` 0 devuelve `None`.
- Ninguna filtra por `is_active`. Eso lo sigue haciendo el hilo.

`rtcp_sender_thread` queda así, en cada ciclo, con el mismo orden que hoy:
1. `now = call_start.elapsed()`. Con el lock de `peer_state`, por cada peer activo,
   `rtcp_rr(peer, local_ssrc, now)` y se junta `(remote_addr, bloques, rr, eventos)`. Se suelta
   el lock.
2. Si no hubo peers activos, `continue`, como hoy.
3. Con el lock de `local_stats`, por cada peer: `rtcp_sr(local_ssrc, bloques, &stats, now_ntp())`
   y se envía cada elemento de `rtcp_outputs(eventos, rr, sr)` por su canal (`event_tx` o
   `sender_tx`). Se suelta el lock.

Diferencias con hoy:
- El RR se arma en el paso 1 en vez de en el 3. Su contenido no depende de `local_stats` ni del
  NTP, así que los bytes son los mismos.
- Los contadores y el NTP del SR se leen dentro del mismo lock y en el mismo momento que hoy:
  no hay datos más viejos.
- Nunca hay dos locks tomados a la vez y el orden (`peer_state` y después `local_stats`) no
  cambia, así que no hay riesgo de deadlock nuevo.

Alternativas descartadas:
- Una sola `rtcp_reports(peer, local_ssrc, local, now, ntp)`: obliga a clonar `local_stats`
  antes del lock de `peer_state`, y el SR saldría con contadores anteriores a su NTP (revisión
  del change).
- Pasar `&Mutex<LocalRtcpStats>`: deja un lock dentro de una función pura.
- Dejar el orden de salida en el hilo: no se podría testear eventos → RR → SR.

### D2. Fase roja con stubs

Los tests de integración usan `rtcp_rr`, `rtcp_sr` y `rtcp_outputs`, así que tienen que existir
para que compilen; si no compilan, el hook Stop falla, aunque haya `--skip calidad_`. Por eso la
fase roja agrega primero las tres como stubs: `rtcp_rr` devuelve `(Vec::new(), None, Vec::new())`,
`rtcp_sr` devuelve `None` y `rtcp_outputs` devuelve `Vec::new()`, con los parámetros con `_`
para no sumar avisos. `rtcp_sender_thread` no se toca. Con los stubs nadie manda reportes y
los tres tests fallan en su aserción ("Sin datos" en vez del nivel esperado). Eso demuestra que
miden el armado real.

Los tests de unidad de las tres funciones (soporte, sin prefijo `calidad_`) se escriben junto
con la implementación y pasan desde el primer momento, así que nunca están en rojo con el hook
activo.

Alternativa descartada: escribir el refactor antes de los tests. Los tres tests pasarían desde
el primer momento, porque todo lo demás ya existe de los Hitos 1 a 3, y no habría fase roja.

### D3. El arnés del test: dos lados y una red con cola de eventos

En `tests/calidad_integracion.rs`, sin módulos compartidos (es el único archivo de `tests/`):

```
Lado { nombre, ssrc_video, peers: HashMap<PeerId, PeerInfo>, addr_del_par,
       local: LocalRtcpStats, seq, panel: QualityPanel, tx, rx,
       primera_llegada: HashMap<u32, Duration>, ultimo_evento: Option<Duration>,
       ultima_muestra_envio: Option<QualitySample>, primera_buena: Option<Duration> }

Red   { retardo: Duration, descarta_1_de: Option<u16>, cortada: bool }   // una por sentido
Cola  Vec<(llegada: Duration, destino, Paquete)>, Paquete = Rtp{ssrc, seq, ts} | Rtcp(Vec<u8>)
```

- Reloj simulado `t: Duration`, en pasos de 5 ms (el retardo de 25 ms cae justo en un paso).
  Cada 20 ms cada lado envía un RTP de video (`ts = t_ms × 90`) y suma 1 a
  `local.packets_sent`. Cada 1000 ms cada lado arma sus reportes como el hilo: `rtcp_rr`,
  `rtcp_sr(.., &local, ntp(t))` y `rtcp_outputs`. Los eventos van a su propio canal y los
  paquetes, como bytes (`to_bytes`), a la red.
- Al enviar, la red del sentido decide: si está cortada o el paquete toca descarte, no se
  encola; si no, se encola con llegada `t + retardo`.
- En cada paso se entregan los paquetes con `llegada <= t`, en orden:
  - RTP: repite lo del hilo de video (`peer.ssrcs.insert`, `entry(..).or_insert_with(RemoteRtcpStats::new(seq, ts, 90_000))`
    y `update_remote_rtcp_stats`). La llegada como `Instant` es
    `stats.first_arrival + (t - primera_llegada[ssrc])`, derivada del reloj simulado (regla 4).
    El tránsito, que es lo único que usa el jitter, sale del reloj simulado. El comentario que
    cita `video_threads.rs` no copia la llamada al reloj del sistema, para que el grep de la
    task 1.4 no la marque.
  - RTCP: el tipo sale del byte 1 (200 SR, 201 RR), se parsea con `SrPacket::from_bytes` o
    `RrPacket::from_bytes` y se procesa con `process_rtcp` y
    `RtcpContext { local, now: t, arrival_compact: compacto(t) }`. Los eventos van al canal.
- Al final de cada paso, `drain_engine_events(&rx, &mut panel, t, |_| {})`, y si
  `panel.level(t)` es "Buena" por primera vez se guarda `primera_buena`. El arnés copia antes
  los eventos de calidad que encola, para guardar `ultimo_evento`, la última muestra de envío
  (con su RTT, que el panel no expone como número) y, por fila, el nivel de cada muestra según
  `classify` con los umbrales de producción.
- NTP: `ntp(t) = ((BASE + t.as_secs()) << 32) | ((u64::from(t.subsec_nanos()) << 32) / 1_000_000_000)`
  con una `BASE` fija distinta de 0, y `compacto(t) = (ntp(t) >> 16) as u32`. Los dos lados
  comparten el reloj de la llamada.

RTT esperado: alice manda el SR en `t_sr`, bob lo recibe en `t_sr + d` y guarda `last_sr_at`;
el RR de bob sale en `t_rr` con `dlsr = t_rr − t_sr − d` y llega en `t_rr + d`. Entonces
`RTT = (t_rr + d) − t_sr − dlsr = 2d = 50 ms`, salvo el truncado a 1/65536 s (por eso la
tolerancia de 1 ms). El primer RR de bob sale antes de que llegue el primer SR de alice, con
LSR 0 y RTT "sin dato", que no baja el nivel (R4).

Alternativa descartada: un paso de 1 ms o un reloj por evento. Con 5 ms alcanza para el
retardo de 25 ms y el test corre rápido también bajo valgrind.

### D4. Pérdida de 12,5 % en vez de 10 %

Se descarta el RTP de alice hacia bob con `seq % 8 == 7` (el primero, `seq` 0, siempre llega,
así fija `base_seq`). En un intervalo de 1 s llegan 50 paquetes esperados y se pierden 6 o 7:
`fraction_lost` entre 30 y 35, o sea 11,7 % a 13,7 %, siempre "Mala". Con 10 % justo,
`fraction_lost` 25 da 9,77 % y el nivel sería "Regular" (R3, 1.13). Ese redondeo se documenta en
`docs/calidad_llamada.md`.

### D5. Qué afirma cada test

Las filas se leen de `panel.view(t).rows` por su `title` y su `level_label`.

- 4.1: con red limpia, `primera_buena` de alice y de bob es menor que 5 s; a los 5 s
  simulados, `alice.panel.level(t)` y `bob.panel.level(t)` son "Buena", y
  `|ultima_muestra_envio(alice).rtt_ms() − 50| <= 1`.
- 4.2:
  - A los 5 s simulados con la red de D4, la fila "Envío video" de alice y la fila "Recepción
    video" de bob están en "Mala". No hay pérdida de bob hacia alice, así que el "Mala" de
    cada uno sale de esa fila.
  - Desde ahí la red de alice hacia bob vuelve a estar limpia. Por cada una de esas dos filas
    se sigue la secuencia de muestras que registra el arnés: después de la segunda muestra
    "Buena" seguida la fila sigue en "Mala", y con la tercera pasa a "Buena" (R6). Si entre
    ellas llega una "Regular" (el intervalo del cambio puede tener un paquete perdido), la
    cuenta vuelve a empezar, como en 1.10.
- 4.3: red limpia hasta "Buena" en los dos (como 4.1), con las filas "Envío video" (los
  reportes de bob) y "Recepción video" de alice en "Buena". Desde ahí la red de bob hacia
  alice se corta, y alice sigue con sus ciclos. Desde que se conoce `ultimo_evento` (un evento
  de "Recepción video" con el RTP que estaba en vuelo), el test mira el panel después de cada
  frame hasta `ultimo_evento + 5 s`: no llega ningún evento nuevo, el nivel y la fila
  "Recepción video" están en "Buena" en todo frame anterior a `+ 5 s` (incluido `+ 4,9 s`) y en
  "Sin datos" en `+ 5 s`. Los RR de alice siguen saliendo, sin eventos de recepción (2.5).
  Revisado por el hallazgo 5 del code review: antes consultaba esos instantes al final de la
  simulación y solo con el nivel combinado.

Los umbrales son los de producción (`QualityThresholds::default()`), pasados al panel.

### D6. Documentación

- `README.md`: sección "Indicador de calidad de la llamada", después de "Como usar": los 4
  estados con su color y su condición, el detalle al pulsar, las 8 claves `quality_*` de
  `config/client.config` con su valor por defecto y cómo probarlo
  (`./test_network.sh clean|4g-bad|extreme`, `cargo test calidad_`).
- `docs/calidad_llamada.md` (nuevo), para quien mantiene el código:
  - De dónde sale cada métrica (pérdida por intervalo, A.3; jitter con el reloj de cada medio;
    RTT con LSR y DLSR), los sentidos de envío y recepción y por qué el RTT solo existe en
    envío, la histéresis y "Sin datos".
  - El flujo `rtcp_sender_thread` / `rtcp_handler_thread` → `EngineEvent` → `QualityPanel`
    (diagrama ASCII).
  - El redondeo del 10 % (D4).
  - Las limitaciones: en loopback (con `tc netem` en `lo`) el retardo se aplica en los dos
    sentidos, y el test de integración es solo de video, así que en él los slots de audio
    quedan en "Sin datos".
  - Los valores observados en la prueba manual, que se agregan al hacerla.
- `docs/Interfaz_UI.md`: en `video_screen.rs`, un párrafo sobre el indicador en la fila del
  título y el detalle anclado abajo a la izquierda, que reemplazaron la ventana de estadísticas
  crudas.

## Risks / Trade-offs

- [El test repite la creación de la entrada de `remote_stats` del hilo de video; si el hilo
  cambia, el test no se entera] → Son dos llamadas públicas y el comentario del arnés cita
  `video_threads.rs`. El camino real lo cubre la prueba manual.
- [`tests/` no entra en `cargo llvm-cov --lib` ni en `cargo valgrind test --lib`] → Las tres
  funciones tienen tests de unidad en la lib. En local, `cargo valgrind test --test calidad_integracion`
  se corre una vez antes del PR y se anota en la bitácora.
- [`calidad_2_8` no ejercita el armado: serializa paquetes escritos a mano] → Un test de
  soporte compara los paquetes de `rtcp_rr` y `rtcp_sr`, campo por campo y en bytes, con
  paquetes armados a mano como los arma hoy el hilo, y otro fija el orden de `rtcp_outputs`.
- [El filtro `is_active`, el `continue` sin peers y los envíos a los canales quedan en el hilo,
  sin test] → Se revisan en el diff (task 2.2).
- [El cálculo de la llegada en ticks trunca y el tránsito puede variar en 1 tick] → El jitter
  queda en una fracción de ms, muy por debajo de 30 ms.
- [`cargo test calidad_ -- --list` pasa a listar también el binario de integración] → Los
  nombres siguen el patrón y son uno por criterio (4.1 a 4.3).

## Hallazgos del code review

`/code-review` de la rama (2026-10-29), con la numeración del reporte. Tasks del grupo 6.

1. **`report_count` sin tope** (corregido, 6.1). Defecto heredado: `v0.1.0-baseline` ya armaba
   un bloque por entrada de `remote_stats` con `report_blocks.len() as u8`. Con 32 o más SSRC
   remotos, `to_bytes` enmascaraba el conteo a 5 bits y escribía todos los bloques. Ahora
   `rtcp_rr` y `rtcp_sr` arman a lo sumo `MAX_REPORT_BLOCKS` (31); los que sobran no se envían,
   y como `remote_stats` es un `HashMap`, cuáles quedan afuera no está definido. En una llamada
   1 a 1 hay 2 SSRC remotos y el tope no se alcanza. Queda fuera de este change, como riesgo
   aceptado, que `remote_stats` crezca sin límite con RTP de SSRC nuevos desde la dirección del
   par.
2. **El DLSR no cuenta la espera de los locks** (riesgo aceptado, comentario corregido, 6.2).
   No lo introdujo D1: desde el Hito 2 (`28b3a0e`, reloj inyectado) `now` se lee antes del lock
   de `peer_state`, y en `05315df` el hilo era igual. En `v0.1.0-baseline` el DLSR salía de
   `Instant::now()` dentro de `build_reception_reports`, después de los dos locks. Lo que
   esperen los locks se suma al RTT que mide el par; depende de cuánto retengan `peer_state`
   los hilos de media (SRTP y jitter buffer) y no se midió. En la prueba manual en `clean` el
   RTT de video fue de 2 ms. El comentario "en el mismo instante" ahora aclara que vale para
   los contadores y el NTP del SR, no para el DLSR. Leer el reloj después de los locks queda
   para un change propio: el RR se arma dentro del lock de `peer_state`, así que habría que
   recalcular el DLSR al enviar.
3. **El test de integración no pasa por `RtcpPacket::from_bytes`** (corregido en parte, 6.5).
   Ese demux no tenía test: los de `packet.rs` están comentados desde la línea base. Se agregó
   un test de soporte que serializa un RR y un SR y comprueba que `from_bytes` devuelve su
   variante con sus campos, con `Logger::sin_archivo()` (solo en tests). El arnés sigue
   usando los parsers de cada tipo, porque `Logger::new` crea archivos.
4. **`RemoteRtcpStats::new` toma `Instant::now()`** (riesgo aceptado). El arnés calcula la
   llegada como `first_arrival + (t − primera)`: el jitter solo usa diferencias entre llegadas,
   así que el resultado depende del reloj simulado y no del real, y el test es determinista.
   Cambiar la firma de `new` toca los hilos de media, fuera del alcance de este change.
5. **4.3 consultaba el pasado y solo el nivel combinado** (corregido, 6.3). Como
   `QualityPanel::level` no cambia el estado, consultarlo al final daba el mismo valor que en
   el frame, pero el test no veía que no llegaran eventos nuevos ni de qué fila salía el
   "Buena": la fila "Envío video" ya había vencido y, si los reportes de bob se hubieran
   ignorado, "Recepción video" sola lo habría sostenido. Ver D5.
6. **`rtcp_rr` clona los bloques** (riesgo aceptado). Es un `Vec` de a lo sumo 31 bloques de
   24 bytes por peer y por segundo. Evitarlo obliga a cambiar la firma de D1 (el SR por
   referencia o un `Option` de bloques), sin beneficio medible.
7. **Cabecera duplicada** (corregido, 6.4). `rtcp_rr` y `rtcp_sr` usan `report_header`. Los
   bytes no cambian: `calidad_2_8` y `rtcp_rr_y_rtcp_sr_arman_los_paquetes_del_hilo` pasan sin
   editarse.
8. **`RtcpOutput` y `rtcp_outputs`** (rechazado). Es la decisión de D1: el orden eventos → RR
   → SR queda en una función que se puede testear (`rtcp_outputs_ordena_eventos_rr_y_sr`) y
   que el arnés de integración reutiliza, en vez de repetirlo en el hilo y en el test. El
   costo es un `Vec` de a lo sumo cuatro elementos por peer y por segundo.

## Migration Plan

No aplica: no hay datos, configuración ni formato en el cable que migrar.
