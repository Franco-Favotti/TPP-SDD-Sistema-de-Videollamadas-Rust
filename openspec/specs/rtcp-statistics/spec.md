# rtcp-statistics Specification

## Purpose

Documenta el comportamiento actual (línea base `v0.1.0-baseline`) de las estadísticas RTCP del
cliente: cómo se calculan a partir del RTP recibido, cómo se envían en RR y SR, cómo se procesan
los SR, RR, BYE y PLI entrantes y qué ve el usuario. Describe el código tal como está, sin cambios;
lo que parece un defecto no se especifica como requisito y queda en "Observaciones".

Los escenarios describen la línea base y no tienen un test `calidad_<hito>_<n>_...` asociado: esa
regla de `openspec/config.yaml` aplica a los requisitos que agregue la feature de calidad.

## Requirements

### Requirement: Estadísticas de recepción por SSRC remoto

El cliente SHALL mantener en `PeerInfo::remote_stats` un `RemoteRtcpStats` por SSRC remoto, creado
con su primer paquete RTP (que fija `base_seq` y `highest_seq`) y actualizado con cada paquete. El
`clock_rate` es 90 000 en video y 48 000 en audio.

Implementación: `rtp_handler_video_thread` (`src/client/threads/video_threads.rs`) y
`rtp_handler_audio_thread` (`src/client/threads/audio_threads.rs`).

#### Scenario: Primer paquete de video de un SSRC
- **GIVEN** un peer sin entrada en `remote_stats` para el SSRC 2222
- **WHEN** llega un paquete RTP de video del SSRC 2222 con secuencia 100
- **THEN** se crea la entrada 2222 con `base_seq` 100, `highest_seq` 100, `clock_rate` 90 000
  y `packets_received` 1

#### Scenario: Primer paquete de audio de un SSRC
- **GIVEN** un peer sin entrada en `remote_stats` para el SSRC 3333
- **WHEN** llega un paquete RTP de audio del SSRC 3333
- **THEN** se crea la entrada 3333 con `clock_rate` 48 000

### Requirement: Secuencia más alta extendida

Por cada paquete RTP recibido, el cliente SHALL actualizar `highest_seq` como número de secuencia
extendido de 32 bits: los 16 bits altos cuentan los ciclos y los 16 bajos son la secuencia. Detecta
un ciclo nuevo cuando la secuencia anterior supera 32 768 y la nueva es menor que la anterior menos
32 768. `highest_seq` solo aumenta.

Implementación: `src/client/rtcp/packet.rs` (`update_remote_rtcp_stats`).

#### Scenario: Paquete en orden
- **GIVEN** una entrada con `highest_seq` 199
- **WHEN** llega la secuencia 200
- **THEN** `highest_seq` vale 200

#### Scenario: Vuelta de la secuencia de 16 bits
- **GIVEN** una entrada con `highest_seq` 65 535 (`0x0000_FFFF`)
- **WHEN** llega la secuencia 2
- **THEN** `highest_seq` vale `0x0001_0002`

#### Scenario: Paquete atrasado
- **GIVEN** una entrada con `highest_seq` 200
- **WHEN** llega la secuencia 150
- **THEN** `highest_seq` sigue en 200 y `packets_received` aumenta en 1

### Requirement: Pérdida acumulada

Por cada paquete RTP recibido, el cliente SHALL calcular `cumulative_lost` como paquetes esperados
(`highest_seq - base_seq + 1`, con aritmética wrapping) menos `packets_received`, recortado al rango
de 24 bits con signo (−8 388 608 a 8 388 607). Los duplicados cuentan como recibidos.

Implementación: `src/client/rtcp/packet.rs` (`update_remote_rtcp_stats`).

#### Scenario: Pérdida de 10 paquetes
- **GIVEN** una entrada con `base_seq` 100, `highest_seq` 198 y `packets_received` 89
- **WHEN** llega la secuencia 199
- **THEN** `packets_received` vale 90 y `cumulative_lost` vale 10

#### Scenario: Duplicados
- **GIVEN** una entrada con `base_seq` 100, `highest_seq` 109 y `packets_received` 10
- **WHEN** llega de nuevo la secuencia 109
- **THEN** `packets_received` vale 11 y `cumulative_lost` vale −1

### Requirement: Jitter entre llegadas

Por cada paquete RTP recibido, el cliente SHALL actualizar `jitter` según RFC 3550 A.8, en ticks
del reloj RTP de la entrada (`clock_rate`):
- el tránsito es la llegada (segundos desde `first_arrival` × `clock_rate`) menos el timestamp RTP;
- `D` es el tránsito actual menos el guardado;
- `J = J + (|D| − J) / 16`, con división entera.

Implementación: `src/client/rtcp/packet.rs` (`update_remote_rtcp_stats`).

#### Scenario: Variación de tránsito de 160 ticks
- **GIVEN** una entrada con `jitter` 0 y `transit` guardado 1000
- **WHEN** llega un paquete cuyo tránsito calculado es 1160
- **THEN** `jitter` vale 10 y `transit` pasa a 1160

#### Scenario: Conversión a milisegundos
- **GIVEN** una entrada de video (`clock_rate` 90 000) con `jitter` 4050
- **WHEN** se informa el jitter en un evento de estadísticas
- **THEN** `jitter_ms` vale 45,0 (`jitter / clock_rate × 1000`)

### Requirement: Envío periódico de RR y SR

Cada 1000 ms, por cada peer activo, el cliente SHALL armar un bloque de reporte por entrada de
`remote_stats` y enviar un RR si hay bloques, más un SR (NTP actual, `LocalRtcpStats` y los mismos
bloques) si `packets_sent` es mayor que 0. Los dos usan el SSRC de video local y salen como
datagramas separados.

Implementación: `rtcp_sender_thread` (`src/client/thread.rs`) y `build_reception_reports`
(`src/client/rtcp/packet.rs`).

#### Scenario: Peer con recepción y envío
- **GIVEN** un peer activo con 2 entradas en `remote_stats` y `packets_sent` 500
- **WHEN** transcurre un ciclo de 1 s
- **THEN** se encolan un RR y un SR hacia ese peer, ambos con `report_count` 2 y el SSRC de video
  local

#### Scenario: Solo envío, sin recepción
- **GIVEN** un peer activo sin entradas en `remote_stats` y `packets_sent` 500
- **WHEN** transcurre un ciclo de 1 s
- **THEN** se encola solo un SR con `report_count` 0

#### Scenario: Sin peers activos
- **GIVEN** ningún peer activo
- **WHEN** transcurre un ciclo de 1 s
- **THEN** no se encola ningún paquete RTCP

### Requirement: LSR y DLSR de cada bloque de reporte

Al recibir un SR, el cliente SHALL guardar `last_sr_ntp = (ntp >> 16) as u32` (NTP compacto, en
1/65536 s) y su instante de llegada. Cada bloque de reporte SHALL llevar `lsr = last_sr_ntp` y
`dlsr` = tiempo desde esa llegada en 1/65536 s, saturado a `u32::MAX`.

Implementación: `rtcp_handler_thread` (`src/client/thread.rs`) y `compute_dlsr`
(`src/client/rtcp/packet.rs`).

#### Scenario: LSR desde el NTP del SR
- **GIVEN** un SR con timestamp NTP `0xAAAA_BBBB_CCCC_DDDD`
- **WHEN** se procesa
- **THEN** `last_sr_ntp` vale `0xBBBB_CCCC`

#### Scenario: DLSR de 1,5 s
- **GIVEN** una entrada cuyo `last_sr_arrival` fue hace 1,5 s
- **WHEN** se arma su bloque de reporte
- **THEN** `dlsr` vale 98 304 (1,5 × 65 536)

### Requirement: Procesamiento de SR entrantes

Al recibir un SR de un peer conocido, el cliente SHALL emitir un `EngineEvent::RtcpStats` con
`source: Sr` y las estadísticas de recepción locales del SSRC emisor (`cumulative_lost`,
`highest_seq`, `jitter_ms`), con `media` Audio si `clock_rate` es 48 000 y Video si no. Si la
entrada no existe, la crea con `clock_rate` 90 000. Un SR de dirección desconocida no emite eventos.

Implementación: `rtcp_handler_thread`, rama `RtcpPacket::Sr` (`src/client/thread.rs`).

#### Scenario: SR de un peer con estadísticas de video
- **GIVEN** un peer conocido cuya entrada 2222 tiene `cumulative_lost` 3, `highest_seq` 500,
  `jitter` 4050 y `clock_rate` 90 000
- **WHEN** llega un SR del SSRC 2222 desde la dirección del peer
- **THEN** se emite un `RtcpStats` con `source` Sr, `media` Video, `cumulative_lost` 3,
  `highest_seq` 500 y `jitter_ms` 45,0

#### Scenario: SR de una dirección desconocida
- **GIVEN** ningún peer con esa dirección
- **WHEN** llega un SR
- **THEN** no se emite ningún evento

### Requirement: Procesamiento de RR entrantes

Al recibir un RR de una dirección que corresponde a un peer conocido, el cliente SHALL emitir, por
cada bloque de reporte, un `EngineEvent::RtcpStats` con `source: Rr` y los valores del bloque:
`fraction_lost`, `cumulative_lost` y `highest_seq` tal como llegan, y `jitter_ms` calculado con el
`clock_rate` de la entrada asociada al SSRC del bloque. Un RR de una dirección desconocida no emite
eventos.

Implementación: `src/client/thread.rs` (`rtcp_handler_thread`, rama `RtcpPacket::Rr`).

#### Scenario: RR con un bloque
- **GIVEN** un peer conocido y un RR con un bloque sobre el SSRC 1111 con `fraction_lost` 26,
  `cumulative_lost` 5, `highest_seq` 900 y `jitter` 4050
- **WHEN** se procesa
- **THEN** se emite exactamente un `RtcpStats` con `source` Rr, `fraction_lost` 26,
  `cumulative_lost` 5, `highest_seq` 900 y `jitter_ms` 45,0

#### Scenario: RR con dos bloques
- **GIVEN** un peer conocido y un RR con bloques sobre los SSRC 1111 y 1112
- **WHEN** se procesa
- **THEN** se emiten dos `RtcpStats` con `source` Rr, uno por bloque y en el orden del paquete

### Requirement: Procesamiento de BYE

Al recibir un BYE, el cliente SHALL marcar inactivo al peer y emitir `EngineEvent::Bye`. Primero
busca el peer cuyo conjunto `ssrcs` contiene el SSRC del BYE y emite `Bye` con ese SSRC. Si no lo
encuentra, busca el peer por la dirección de origen, lo marca inactivo y emite `Bye` con uno de sus
SSRC conocidos, si tiene alguno.

Implementación: `src/client/thread.rs` (`rtcp_handler_thread`, rama `RtcpPacket::Bye`).

#### Scenario: BYE con SSRC conocido
- **GIVEN** un peer activo con el SSRC 2222 en `ssrcs`
- **WHEN** llega un BYE del SSRC 2222
- **THEN** el peer queda con `is_active` en false y se emite `EngineEvent::Bye(2222)`

#### Scenario: BYE con SSRC desconocido desde la dirección del peer
- **GIVEN** un peer activo con el SSRC 2222 en `ssrcs` y un BYE del SSRC 9999 desde su dirección
- **WHEN** se procesa
- **THEN** el peer queda inactivo y se emite `EngineEvent::Bye(2222)`

### Requirement: Procesamiento de PLI

Al recibir un PLI, el cliente SHALL activar `force_keyframe` para que el codificador de video genere
un keyframe. No emite ningún `EngineEvent`.

Implementación: `src/client/thread.rs` (`rtcp_handler_thread`, rama `RtcpPacket::Pli`) y
`src/client/threads/video_threads.rs` (`vp8_thread`, que consume la bandera).

#### Scenario: PLI recibido
- **GIVEN** `force_keyframe` en false
- **WHEN** llega un PLI
- **THEN** `force_keyframe` pasa a true y no se emite ningún evento

### Requirement: Entrega de eventos a la pantalla de video

Cada llamada SHALL tener su propio canal de `EngineEvent`, creado en `RtcEngine::new` y entregado
a `VideoScreen` por `CallSession::new`. En cada frame, `VideoScreen` SHALL vaciar todos los eventos
pendientes: `Bye` cierra la llamada y detiene la cámara; `RtcpStats` reemplaza `sr_stats` o
`rr_stats` según su `source`, así que gana el último de cada tipo.

Implementación: `process_engine_events` (`src/client/ui/video_screen.rs`) y `RtcEngine::new`
(`src/client/call/rtc_engine.rs`).

#### Scenario: Varios eventos pendientes en un frame
- **GIVEN** tres `RtcpStats` Rr pendientes, con `highest_seq` 10, 20 y 30
- **WHEN** se dibuja un frame
- **THEN** se consumen los tres y `rr_stats` queda con `highest_seq` 30

#### Scenario: BYE del par
- **GIVEN** una llamada activa
- **WHEN** llega `EngineEvent::Bye(2222)`
- **THEN** la pantalla pide cerrar la llamada, se detiene la cámara y el estado dice
  "Peer 2222 finalizó la llamada"

### Requirement: Ventana de estadísticas de red

Mientras haya `sr_stats` o `rr_stats`, la pantalla de video SHALL mostrar la ventana
"Estadísticas de Red (RTCP)", con una sección "SR (Recepción):" y otra "RR (Transmisión):" según
cuáles haya. Cada sección muestra el jitter en ms con 2 decimales, `fraction_lost` crudo (0 a 255),
`cumulative_lost` y `highest_seq`.

Implementación: `show_stats` (`src/client/ui/video_screen.rs`).

#### Scenario: Llamada sin estadísticas
- **GIVEN** `sr_stats` y `rr_stats` vacíos
- **WHEN** se dibuja la pantalla
- **THEN** no aparece la ventana "Estadísticas de Red (RTCP)"

#### Scenario: Estadísticas de transmisión
- **GIVEN** `rr_stats` con `fraction_lost` 26, `cumulative_lost` 5, `highest_seq` 900 y
  `jitter_ms` 45,0
- **WHEN** se dibuja la pantalla
- **THEN** la sección "RR (Transmisión):" muestra "Jitter: 45.00 ms", "Pérdida (frac): 26",
  "Pérdida (acum): 5" y "Secuencia más alta: 900"

## Observaciones

Comportamientos que parecen defectos. No se especifican como requisitos; quedan registrados para la
feature de calidad de la llamada (`docs/feature/spec_indicador_calidad.md`).

### A. El RR entrante mezcla estadísticas de envío con las de recepción

En la rama `RtcpPacket::Rr` de `rtcp_handler_thread` (`src/client/thread.rs`), cada bloque hace
`peer.remote_stats.entry(report.ssrc).or_insert_with(...)` y pisa `jitter`, `cumulative_lost` y
`highest_seq`. En un RR del par, `report.ssrc` es nuestro propio SSRC, así que el mapa de
estadísticas de recepción gana entradas con datos de envío (`base_seq` 0, `packets_received` 0,
`clock_rate` 90 000). Efectos:
- `build_reception_reports` (`src/client/rtcp/packet.rs`) recorre todo el mapa, y en el ciclo
  siguiente se reporta un bloque sobre nuestro propio SSRC con `fraction_lost` 255.
- El jitter que el par informa sobre nuestro audio se convierte a ms con 90 kHz en lugar de 48 kHz.

Lo corrige la regla R9 de la feature.

### B. `fraction_lost` acumulado desde el inicio de la llamada

`calc_fraction_lost` (`src/client/rtcp/packet.rs`) calcula
`(expected − packets_received) × 256 / expected` con `expected = highest_seq − base_seq + 1` y
totales desde el primer paquete. No existen `expected_prior` ni `received_prior`, así que después de
un corte el valor no vuelve a 0 aunque la red se normalice. Además, la resta, el `+ 1` y
`lost × 256` no usan aritmética wrapping, y pueden hacer panic en debug con `highest_seq`
`u32::MAX` o menor que `base_seq`. Lo corrige la regla R8 de la feature.

### C. El RTT no se calcula

Los campos `lsr` y `dlsr` de los bloques entrantes se parsean (`src/client/rtcp/rr.rs`) pero
ningún código los lee: no hay cálculo de RTT en `src/`. Lo agrega la regla R4 de la feature.

### Otras observaciones

Las marcadas **(fuera del alcance de la feature)** no las corrige el indicador de calidad: quedan
para otro change.

- El evento `RtcpStats` del SR lleva `fraction_lost` fijo en 0 y no usa los bloques de reporte que
  trae el SR (`sr.reports`).
- `compute_dlsr` informa un DLSR distinto de 0 aunque nunca haya llegado un SR (LSR 0), porque
  `last_sr_arrival` toma el instante en que se creó la entrada. RFC 3550 pide DLSR 0 en ese caso.
- En el primer paquete de una entrada, `transit` guardado vale 0, así que `D` arrastra el timestamp
  completo y el jitter arranca con un pico.
- **(fuera del alcance de la feature)** `RtpSession::advance_timestamp(duration_ms)`
  (`src/client/packets/rtp.rs`) recibe ticks y no ms
  (`video_threads.rs`, `audio_threads.rs`). Los timestamps RTP avanzan unas 90 veces de más en
  video y unas 48 en audio, y el jitter calculado queda inflado. Es un defecto de RTP, fuera de
  esta capacidad, que afecta sus valores.
- **(fuera del alcance de la feature)** `RtcpPacket::from_bytes` (`src/client/rtcp/packet.rs`)
  parsea como RR los tipos desconocidos (202, 204, 205). Ante paquetes truncados devuelve paquetes
  por defecto con SSRC 0; la feature solo exige no emitir eventos de calidad con esos datos (R5).
- **(fuera del alcance de la feature)** El RTCP viaja sin SRTCP.
