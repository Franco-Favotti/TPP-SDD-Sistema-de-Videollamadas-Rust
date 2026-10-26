# Spec Delta

## ADDED Requirements

### Requirement: Pérdida por intervalo en los bloques de reporte
El `fraction_lost` de cada bloque de reporte que arma el cliente SHALL medir la pérdida del
intervalo desde el reporte anterior para ese SSRC (RFC 3550 A.3, R8): esperados y recibidos del
intervalo, con 0 si no hubo pérdidas o hubo duplicados. Al armar el bloque, el cliente SHALL
guardar los esperados y recibidos acumulados como base del intervalo siguiente.

#### Scenario: calidad_2_4_fraction_lost_por_intervalo_en_el_reporte
- **GIVEN** estadísticas de recepción de bob con 100 paquetes esperados y 90 recibidos desde el último reporte
- **WHEN** se arma el reporte al final de ese intervalo
- **THEN** el bloque de bob tiene `fraction_lost` 25
- **AND** si en el intervalo siguiente se esperan 100 y llegan 100, el bloque del reporte siguiente tiene `fraction_lost` 0

### Requirement: Estadísticas de recepción solo desde RTP
Las entradas de estadísticas de recepción por SSRC remoto SHALL crearse solo al recibir RTP (R9).
Ni un RR ni un SR del par SHALL crear entradas, y un RR SHALL no modificar las existentes. Por
eso los reportes que arma el cliente no incluyen bloques sobre nuestros propios SSRC.

#### Scenario: calidad_2_3_rr_y_sr_no_crean_entradas_en_remote_stats
- **GIVEN** un peer bob conocido sin estadísticas de recepción y nuestros SSRC 1111 y 1112
- **WHEN** se procesa un RR de bob con un bloque sobre 1111
- **THEN** las estadísticas de recepción de bob no ganan ninguna entrada
- **AND** los bloques del reporte que arma el cliente para bob no incluyen el SSRC 1111
- **AND** un SR de bob con SSRC 2222 no crea ninguna entrada
- **AND** si la entrada 2222 ya existe, el SR actualiza su LSR con los 32 bits centrales del NTP del SR

## MODIFIED Requirements

### Requirement: LSR y DLSR de cada bloque de reporte

Al recibir un SR cuyo SSRC emisor ya tiene estadísticas de recepción, el cliente SHALL guardar en
esa entrada `last_sr_ntp = (ntp >> 16) as u32` (NTP compacto, en 1/65536 s) y `last_sr_at`, el
instante de llegada medido como `Duration` desde el inicio de la llamada (`call_start`). Si la
entrada no existe, no guarda nada (R9). Cada bloque de reporte SHALL llevar `lsr = last_sr_ntp` y
`dlsr` = tiempo desde `last_sr_at` hasta el momento de armar el bloque, en 1/65536 s, saturado a
`u32::MAX`. Si todavía no llegó ningún SR (`last_sr_ntp` 0), `dlsr` SHALL valer 0 (RFC 3550).

Implementación: `process_rtcp`, rama `RtcpPacket::Sr` (`src/client/thread.rs`), y `compute_dlsr`
(`src/client/rtcp/packet.rs`).

#### Scenario: LSR desde el NTP del SR
- **GIVEN** un peer conocido con una entrada para el SSRC 2222 y un SR de ese SSRC con timestamp
  NTP `0xAAAA_BBBB_CCCC_DDDD`
- **WHEN** se procesa
- **THEN** `last_sr_ntp` de la entrada 2222 vale `0xBBBB_CCCC`

#### Scenario: DLSR de 1,5 s
- **GIVEN** una entrada con un SR recibido (`last_sr_ntp` distinto de 0) y `last_sr_at` de 10 s desde `call_start`
- **WHEN** se arma su bloque de reporte a los 11,5 s desde `call_start`
- **THEN** `dlsr` vale 98 304 (1,5 × 65 536)

#### Scenario: DLSR 0 sin SR previo
- **GIVEN** una entrada con `last_sr_ntp` 0 (nunca llegó un SR)
- **WHEN** se arma su bloque de reporte a los 30 s desde `call_start`
- **THEN** `lsr` y `dlsr` valen 0

### Requirement: Procesamiento de SR entrantes

Al recibir un SR de un peer conocido cuyo SSRC emisor ya tiene estadísticas de recepción, el
cliente SHALL guardar el LSR y su llegada y emitir un `EngineEvent::RtcpStats` con `source: Sr` y
las estadísticas de recepción locales de ese SSRC (`cumulative_lost`, `highest_seq`, `jitter_ms`),
con `media` Audio si `clock_rate` es 48 000 y Video si no. Si el `clock_rate` de la entrada es 0,
guarda el LSR pero no emite `RtcpStats`. Si la entrada no existe, el SR no la crea y no emite
eventos (R9). Un SR de dirección desconocida no emite eventos.

Implementación: `process_rtcp`, rama `RtcpPacket::Sr` (`src/client/thread.rs`).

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
cada bloque de reporte sobre uno de nuestros SSRC, un `EngineEvent::RtcpStats` con `source: Rr` y
los valores del bloque: `fraction_lost`, `cumulative_lost` y `highest_seq` tal como llegan, y
`jitter_ms` calculado con el reloj del SSRC local (90 000 para video, 48 000 para audio; R14). Los
bloques sobre otros SSRC no emiten `RtcpStats` ni eventos de calidad. Un RR truncado o con
`report_count` mayor a los bloques presentes se descarta sin eventos (R5). Un RR de una dirección
desconocida no emite eventos.

Implementación: `src/client/thread.rs` (`process_rtcp`, rama `RtcpPacket::Rr`).

#### Scenario: RR con un bloque
- **GIVEN** un peer conocido y un RR con un bloque sobre nuestro SSRC de video 1111 con
  `fraction_lost` 26, `cumulative_lost` 5, `highest_seq` 900 y `jitter` 4050
- **WHEN** se procesa
- **THEN** se emite exactamente un `RtcpStats` con `source` Rr, `fraction_lost` 26,
  `cumulative_lost` 5, `highest_seq` 900 y `jitter_ms` 45,0

#### Scenario: RR con dos bloques
- **GIVEN** un peer conocido y un RR con bloques sobre nuestros SSRC 1111 (video) y 1112 (audio)
- **WHEN** se procesa
- **THEN** se emiten dos `RtcpStats` con `source` Rr, uno por bloque y en el orden del paquete

#### Scenario: calidad_2_7_rr_truncado_o_fuera_de_rango_sin_eventos_de_calidad
- **GIVEN** un peer bob conocido
- **WHEN** se procesa un RR parseado de bytes con un bloque de menos de 24 bytes, o con `report_count` mayor a los bloques presentes
- **THEN** no hay panic y no se emite ningún evento de calidad ni `RtcpStats`
- **AND** al procesar un RR completo con un bloque sobre 1111 con jitter de 11 s (990 000 ticks a 90 kHz), se emite su `RtcpStats` y ningún evento de calidad

### Requirement: Procesamiento de BYE

Al recibir un BYE, el cliente SHALL marcar inactivo al peer y emitir `EngineEvent::Bye`. Primero
busca el peer cuyo conjunto `ssrcs` contiene el SSRC del BYE y emite `Bye` con ese SSRC. Si no lo
encuentra, busca el peer por la dirección de origen, lo marca inactivo y emite `Bye` con uno de sus
SSRC conocidos, si tiene alguno.

Implementación: `src/client/thread.rs` (`process_rtcp`, rama `RtcpPacket::Bye`, que informa el
peer en `RtcpOutcome`; `rtcp_handler_thread` actualiza su `last_seen`).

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

Implementación: `src/client/thread.rs` (`process_rtcp`, rama `RtcpPacket::Pli`, que lo pide en
`RtcpOutcome`; `rtcp_handler_thread` hace el `store`) y `src/client/threads/video_threads.rs`
(`vp8_thread`, que consume la bandera).

#### Scenario: PLI recibido
- **GIVEN** `force_keyframe` en false
- **WHEN** llega un PLI
- **THEN** `force_keyframe` pasa a true y no se emite ningún evento
