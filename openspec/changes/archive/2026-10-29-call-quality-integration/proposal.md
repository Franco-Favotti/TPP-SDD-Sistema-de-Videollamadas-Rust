# Proposal

## Why

Los Hitos 1 a 3 probaron cada parte del indicador por separado: el cálculo, el motor RTCP y el
panel. Ningún test recorre el camino completo entre dos clientes, desde el RTP enviado hasta el
nivel del panel. Tampoco hay documentación del indicador para el usuario ni para quien mantenga
el código.

Además, el armado de RR y SR está dentro de `rtcp_sender_thread` y toma el NTP del reloj del
sistema (`now_ntp()`), así que un test no lo puede ejercitar sin hilos ni tiempo real. Este
change es el Hito 4: cierra la integración con un test en memoria, documenta el indicador y
prepara la prueba manual.

## What Changes

- Refactor sin cambio de comportamiento en `src/client/thread.rs`. Se extraen de
  `rtcp_sender_thread` tres funciones puras:
  - `rtcp_rr`: los bloques de reporte, el RR (si hay bloques) y los eventos de calidad de
    sentido recepción de un peer.
  - `rtcp_sr`: el SR (si `packets_sent > 0`), con las estadísticas locales y el NTP recibidos
    como parámetros.
  - `rtcp_outputs`: lo que se envía por cada peer, en el orden de hoy (eventos, RR y SR).
  - El hilo conserva su orden de locks: arma los RR con el lock de `peer_state` y, después,
    los SR con el de `local_stats` y `now_ntp()`, como hoy.
  - Tests de unidad de las tres funciones dentro de la lib, uno de ellos contra paquetes
    armados a mano como los arma hoy el hilo, para que la cobertura de `cargo llvm-cov --lib`
    alcance el código nuevo.
- Test de integración nuevo, `tests/calidad_integracion.rs`:
  - Dos lados, alice y bob, cada uno con su mapa de peers, su `QualityPanel` y su canal de
    eventos, en memoria: sin sockets, hilos, cámara ni tiempo real.
  - Un reloj simulado da el `now` y el NTP. El RTP y los SR y RR viajan por una red simulada
    con retardo y pérdida configurables.
  - Los SR y RR pasan por `RrPacket`/`SrPacket::to_bytes` y `from_bytes`, que no usan `Logger`.
  - El receptor procesa con `process_rtcp`. Los eventos llegan al panel con
    `drain_engine_events`.
  - `calidad_4_1_red_limpia_llega_a_buena`, `calidad_4_2_perdida_simulada_lleva_a_mala` y
    `calidad_4_3_reportes_cortados_sin_datos_a_los_5_s`.
- `docs/feature/test_aceptacion_calidad.md`: criterios 4.1 a 4.3 en Given/When/Then. La prueba
  manual del Hito 4 suma W1 (efectos del BYE del par), S3 (ubicación del detalle) y la vuelta a
  la lista de usuarios, y los Criterios globales pasan a "Hitos 1 a 4".
- Prueba manual del Hito 4 como tasks con checkbox, que `/opsx:verify` controla antes del
  archive.
- Documentación:
  - `README.md`: sección "Indicador de calidad de la llamada".
  - `docs/calidad_llamada.md` (nuevo): origen de cada métrica, sentidos, histéresis, "Sin
    datos", redondeo del 10 % y limitaciones de la medición en loopback.
  - `docs/Interfaz_UI.md`: párrafo sobre el indicador en `video_screen.rs`.
- Sin cambios: el formato de RTCP en el cable, `src/server/`, `src/client/rtcp/`, la UI y
  `.github/workflows/calidad.yml`.

## Capabilities

### New Capabilities
<!-- Ninguna. -->

### Modified Capabilities
- `call-quality`: se agrega la calidad de punta a punta entre dos clientes (red limpia,
  pérdida con recuperación y reportes cortados), cubierta por los criterios 4.1 a 4.3.

`rtcp-statistics` no cambia: el refactor de `rtcp_sender_thread` no modifica qué se envía, en
qué orden ni con qué contenido.

## Impact

- Código modificado: `src/client/thread.rs` (`rtcp_rr`, `rtcp_sr`, `RtcpOutput` y
  `rtcp_outputs` nuevas, `rtcp_sender_thread` las usa, tests de unidad).
- Código nuevo: `tests/calidad_integracion.rs`, el primer test de integración del repo (crea
  `tests/`).
- Documentación: `README.md`, `docs/calidad_llamada.md` (nuevo), `docs/Interfaz_UI.md` y
  `docs/feature/test_aceptacion_calidad.md`.
- CI: `calidad.yml` corre `cargo test`, que incluye `tests/`, pero la cobertura y valgrind son
  `--lib`. El test de integración no suma a la cobertura de SonarQube ni pasa por valgrind en
  CI. Por eso las funciones nuevas tienen tests de unidad propios.
- Sin dependencias nuevas.
