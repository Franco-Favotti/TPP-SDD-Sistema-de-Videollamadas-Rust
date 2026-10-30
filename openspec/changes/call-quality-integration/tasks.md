# Tasks

## 1. Tests de aceptación del Hito 4 (fase roja)

- [x] 1.1 Crear `.claude/fase-roja` para que el hook `Stop` saltee los tests `calidad_` mientras fallan, y verificar con `git check-ignore -v .claude/fase-roja` que está ignorado.
- [x] 1.2 Andamiaje sin cambio de comportamiento, para que el test de integración compile (design.md D2):
  - En `src/client/thread.rs`, `rtcp_rr`, `rtcp_sr`, `RtcpOutput` y `rtcp_outputs` con las firmas de D1, como stubs: `(Vec::new(), None, Vec::new())`, `None` y `Vec::new()`, con los parámetros con `_`.
  - `rtcp_sender_thread` no cambia todavía. Nada de `unwrap` ni `expect`.
  - Verificar que `cargo test` da 160 pasan y 0 fallan, y que `cargo clippy --all-targets` muestra solo los 2 avisos de la línea base.
- [x] 1.3 Agregar a `docs/feature/test_aceptacion_calidad.md`, en el Hito 4, un Background (alice y bob en memoria, solo video con SSRC 1111 y 2222, retardo de 25 ms, reportes cada 1 s, reloj simulado, umbrales de producción) y la tabla Given/When/Then de los criterios 4.1 a 4.3, con los textos de los escenarios de `specs/call-quality/spec.md`: 4.1 llega a "Buena" antes de t = 5 s y sigue a los 5 s; 4.2 con la fila "Envío video" de alice y la fila "Recepción video" de bob en "Mala", y la vuelta a "Buena" al tercer reporte "Buena" seguido con la red limpia. Verificar que los tres criterios nombran los tests `calidad_4_1` a `calidad_4_3`.
- [x] 1.4 Crear `tests/calidad_integracion.rs` con el arnés de D3 (`Lado`, `Red`, la cola de paquetes, `ntp`/`compacto`, el paso de 5 ms, `primera_buena` y el registro por fila con `classify`) y los tests de D5, con los nombres exactos de los escenarios: `calidad_4_1_red_limpia_llega_a_buena`, `calidad_4_2_perdida_simulada_lleva_a_mala` y `calidad_4_3_reportes_cortados_sin_datos_a_los_5_s`.
  - Los reportes se arman con `rtcp_rr`, `rtcp_sr` y `rtcp_outputs`. SR y RR pasan por `to_bytes` y `SrPacket::from_bytes` / `RrPacket::from_bytes`; los eventos llegan al panel por `drain_engine_events`.
  - Verificar que en el archivo, comentarios incluidos, no aparece `UdpSocket`, `TcpStream`, `CameraController`, `nokhwa`, `thread::sleep`, `Instant::now`, `SystemTime::now`, `Config::load`, `client.config` ni `Logger`.
- [x] 1.5 Registrar la fase roja:
  - `cargo test --test calidad_integracion` lista 3 tests y los 3 fallan en su aserción de nivel ("Sin datos" en vez del esperado), no por un panic del arnés.
  - `cargo test -- --skip calidad_4_` da 160 pasan en la lib.
  - Guardar la salida en `docs/experimento/salidas/paso-9-hito4-fase-roja.txt`.

## 2. Implementación

- [x] 2.1 Implementar `rtcp_rr`, `rtcp_sr` y `rtcp_outputs` según D1, con los mismos campos que arma hoy `rtcp_sender_thread` (`thread.rs:426-456`). Agregar en el módulo de tests de `thread.rs` los tests de soporte, sin el prefijo `calidad_`:
  - `rtcp_rr_y_rtcp_sr_arman_los_paquetes_del_hilo`: con entradas fijas (un peer con una entrada en `remote_stats` con valores dados, `local_ssrc` 1111, `LocalRtcpStats` con `packets_sent`, `bytes_sent` y `last_rtp_timestamp` dados, `now` y NTP dados), compara con un `RrPacket` y un `SrPacket` esperados, armados a mano como los arma hoy el hilo: `version`, `padding`, `length`, `report_count`, `ssrc`, `ntp_timestamp`, `rtp_timestamp`, `packet_count`, `octet_count` y cada campo de cada bloque, y además los bytes de `to_bytes`.
  - `rtcp_sr_solo_envio_arma_sr_con_report_count_0` (escenario "Solo envío, sin recepción" de `rtcp-statistics`): sin entradas en `remote_stats`, `rtcp_rr` no arma RR y `rtcp_sr` arma un SR con `report_count` 0.
  - `rtcp_sr_sin_envio_no_arma_sr`: con `packets_sent` 0, `rtcp_sr` devuelve `None`.
  - `rtcp_rr_devuelve_los_eventos_de_recepcion`: con RTP nuevo de bob, un `CallQuality` de sentido recepción.
  - `rtcp_outputs_ordena_eventos_rr_y_sr`: dos eventos, un RR y un SR salen como `Event`, `Event`, `Packet(Rr)`, `Packet(Sr)`; sin RR, los eventos y después el SR.
  - Verificar que pasan los 5 con `cargo test --lib -- rtcp_rr_ rtcp_sr_ rtcp_outputs_`.
- [x] 2.2 Hacer que `rtcp_sender_thread` use las tres funciones según D1: con el lock de `peer_state`, `rtcp_rr` por cada peer activo, y se suelta; `continue` sin peers; con el lock de `local_stats`, `rtcp_sr(.., &stats, now_ntp())` por peer y el envío de `rtcp_outputs` en orden. Verificar:
  - `cargo build` termina con exit 0.
  - `calidad_2_8_rr_y_sr_con_bytes_de_la_linea_base` y los tests de `src/client/rtcp/` pasan sin editarse (`git diff -- src/client/rtcp/` vacío).
  - En el diff: el orden de los locks es el de hoy (`peer_state` y después `local_stats`), nunca hay dos tomados a la vez, el filtro `is_active` y el `continue` sin peers siguen, y `now_ntp()` se llama con el lock de `local_stats` tomado.
- [x] 2.3 Borrar `.claude/fase-roja` y verificar que pasan `calidad_4_1`, `calidad_4_2` y `calidad_4_3` (`cargo test --test calidad_integracion`), y que `cargo test` da 165 pasan en la lib (160 + 5 de 2.1) y 3 en `calidad_integracion`, con 0 fallos.

## 3. Documentación

- [x] 3.1 Agregar al `README.md` la sección "Indicador de calidad de la llamada" (D6): los 4 estados con color y condición, el detalle al pulsar, las 8 claves `quality_*` con sus valores por defecto (que coincidan con `config/client.config` y las constantes `QUALITY_*`) y cómo probarlo. Verificar que `cargo test calidad_` corre como está escrito.
- [x] 3.2 Crear `docs/calidad_llamada.md` según D6, con el diagrama ASCII del flujo, el redondeo del 10 % (D4: 25 → 9,77 % → "Regular"), la limitación de loopback y la de solo video en la integración (los slots de audio quedan en "Sin datos"). Verificar que cada nombre de función o archivo que cita existe (`grep -n`).
- [x] 3.3 Agregar a `docs/Interfaz_UI.md`, en la sección de `video_screen.rs`, el párrafo sobre el indicador y su detalle (D6). Verificar que no queda en el archivo ninguna mención a la ventana de estadísticas crudas como algo vigente.
- [x] 3.4 Agregar a la prueba manual del Hito 4 en `docs/feature/test_aceptacion_calidad.md`, explícitamente: W1 (al recibir un BYE del par, la llamada se cierra, se detiene la cámara y el estado dice "Peer … finalizó la llamada"), S3 (el detalle no llega a la fila de controles, ni al achicar la ventana) y la vuelta a la lista de usuarios. Verificar que los ítems de la prueba manual existentes siguen sin cambios de sentido.
- [x] 3.5 En "Criterios globales" de `docs/feature/test_aceptacion_calidad.md`, cambiar "Todos los tests de los Hitos 1 a 3 pasan" por "Todos los tests de los Hitos 1 a 4 pasan". Verificar con `grep -n "Hitos 1 a" docs/feature/test_aceptacion_calidad.md`.

## 4. Verificación del hito

- [x] 4.1 Verificar las reglas de `CLAUDE.md`:
  - `cargo fmt --all -- --check` termina con exit 0.
  - `cargo clippy --all-targets` muestra solo los 2 avisos de la línea base, y `cargo clippy --lib --bins -- -D clippy::unwrap_used -D clippy::expect_used` termina con exit 0.
  - En el diff no hay `-> Result<_, String>` ni `Box<dyn Error>` nuevos.
  - `cargo test calidad_ -- --list` da 37 nombres (14 + 9 + 11 + 3) que coinciden con `calidad_[0-9]+_[0-9]+_[a-z0-9_]+`.
- [x] 4.2 Verificar el alcance:
  - `git diff --stat v0.1.0-baseline -- src/server/` sale vacío.
  - El código de producción de `src/` que cambia es solo `src/client/thread.rs`, y `.github/workflows/calidad.yml` no cambia.
  - En `src/client/rtcp/` solo se agregó un test (el del demux, task 6.5), dentro de `mod packet_tests`: sin cambios en el código de producción ni en el formato en el cable.
  - `src/logger.rs` suma un helper solo para tests (`Logger::sin_archivo()`, bajo `#[cfg(test)]`, task 6.5).
  - Revisado después del code review (grupo 6): antes decía que los archivos de `src/` modificados eran solo `thread.rs` y que `git diff -- src/client/rtcp/` salía vacío. `git diff --stat 05315df HEAD -- src .github` → `packet.rs` +63, `thread.rs` +390 / −47 y `logger.rs` +7; en `packet.rs` y `logger.rs`, solo líneas agregadas.
- [x] 4.3 Verificar que `cargo valgrind test --lib` y `cargo valgrind test --test calidad_integracion` terminan sin errores ni fugas, y que `openspec validate call-quality-integration --strict` pasa.

## 5. Prueba manual (Hito 4)

Dos procesos `cliente` reales con el `servidor` local, audio y video activos. La hace el usuario. Cada task pide **ejecutar** el paso y **registrar el resultado real** (nivel y, para los perfiles de red, pérdida, jitter y RTT del detalle) en la tabla "Prueba manual (paso 9)" de la bitácora y en `docs/calidad_llamada.md`. El resultado esperado figura como referencia: una task se tilda cuando se ejecutó y su resultado quedó registrado, se cumpla o no lo esperado.

Contexto de la ejecución (2026-10-29): dos clientes en la misma VM de VirtualBox, con una sola webcam. El cliente A no pudo abrir la cámara (`Device or resource busy`), así que sus filas de video quedan en "Sin datos" o reflejan solo el video de B. Los valores de 5.1 a 5.4 se tomaron en una repetición de la prueba en la misma VM.

- [x] 5.1 Ejecutar `./test_network.sh clean` y registrar el nivel y los valores de los dos clientes. Esperado: "Buena" en menos de 5 s.
  - Resultado: **no cumplido**. "Mala" en los dos clientes, por el jitter: audio unos 946 a 948 ms y video 345 ms con 0,0 % de pérdida, y RTT de video 2 ms. El jitter está inflado por `advance_timestamp` (timestamps RTP ×90 en video y ×48 en audio). Se propone corregirlo en un Hito 5.
- [x] 5.2 Ejecutar `./test_network.sh 4g-bad` y registrar nivel, pérdida, jitter y RTT de los dos clientes. Esperado: "Regular" o "Mala".
  - Resultado: cumplido, "Mala" en los dos. A: Envío audio 5,5 % / 4770 ms; Recepción audio 8,2 % / 5498 ms. B: Envío video 0,0 % / 345 ms / RTT 375 ms; Envío audio 2,3 % / 3994 ms; Recepción audio 0,0 % / 3386 ms.
- [x] 5.3 Ejecutar `./test_network.sh extreme` y registrar nivel, pérdida, jitter y RTT de los dos clientes. Esperado: "Mala".
  - Resultado: cumplido, "Mala" en los dos. A: Envío audio 18,4 % / 3273 ms; Recepción audio 25,4 % / 4413 ms. B: Envío video 0,0 % / 345 ms / RTT 424 ms; Envío audio 16,8 % / 3775 ms; Recepción audio 18,0 % / 4540 ms.
- [x] 5.4 Volver a `./test_network.sh clean` y registrar el nivel de los dos clientes. Esperado: "Buena" después de 3 reportes.
  - Resultado: **no cumplido**. Sigue en "Mala", con los mismos valores que la 5.1. Mismo motivo: el jitter inflado por `advance_timestamp`.
- [x] 5.5 Cerrar un cliente sin colgar (matar el proceso o cortar su red) durante la llamada y registrar qué muestra el otro. Esperado: "Sin datos" a los 5 s.
  - Resultado: cumplido, según informó el usuario en la primera ejecución.
- [x] 5.6 Iniciar una llamada nueva después de la 5.5 y registrar el nivel inicial. Esperado: "Sin datos".
  - Resultado: cumplido, según informó el usuario en la primera ejecución.
- [x] 5.7 W1: colgar desde un cliente y registrar qué pasa en el otro. Esperado: la llamada se cierra, se detiene la cámara y el estado dice "Peer … finalizó la llamada".
  - Resultado: cumplido, según informó el usuario. En los logs: `Recibido BYE` y `thread camara finalizado` en `6_client`.
- [x] 5.8 S3: abrir el detalle, achicar la ventana y usar los controles (Cámara ON/OFF, mute, enviar archivo, Finalizar llamada), y registrar el resultado. Esperado: el detalle, anclado abajo a la izquierda, sin redimensionar y con altura máxima, no llega a la fila de controles, y los controles funcionan como antes.
  - Resultado: cumplido, según informó el usuario.
- [x] 5.9 Terminar una llamada por "Finalizar llamada" y otra por un BYE del par, y registrar a dónde vuelve la app. Esperado: la lista de usuarios.
  - Resultado: cumplido, según informó el usuario.

Hallazgos de la prueba que quedan fuera de este change y se proponen para un Hito 5 (ver la bitácora): el defecto de `advance_timestamp` y el congelamiento de la recepción de video en el cliente A (su Recepción video queda en "Sin datos" y el bloque de video que manda en sus RR queda fijo en 0,0 % / 345 ms).

## 6. Hallazgos del code review

Hallazgos del `/code-review` de la rama (2026-10-29), numerados como en el reporte (design.md, "Hallazgos del code review").

- [x] 6.1 Hallazgo 1 (defecto heredado de `v0.1.0-baseline`, corregido): `rtcp_rr` y `rtcp_sr` arman a lo sumo `MAX_REPORT_BLOCKS` (31) bloques, el máximo que admite el campo de 5 bits. Agregar en el módulo de tests de `thread.rs` un test de soporte con 40 SSRC remotos que verifique que en el RR y en el SR `report_count` y la cantidad de bloques coinciden y valen 31, que el byte 0 lleva 31 en sus 5 bits bajos, que el campo `length` vale (bytes / 4) − 1 y que `from_bytes` lee de vuelta los 31 bloques.
- [x] 6.2 Hallazgo 2 (no lo introdujo D1: `now` ya se leía antes del lock de `peer_state` desde el Hito 2, commit `28b3a0e`, y en `05315df` era igual): corregir el comentario "en el mismo instante" de `rtcp_sender_thread` para que diga que eso vale para los contadores y el NTP del SR, no para el DLSR, y documentar en design.md el riesgo y su origen.
- [x] 6.3 Hallazgo 5: `calidad_4_3` evalúa el panel de alice frame a frame mientras avanza la simulación. Antes del corte, las filas "Envío video" (los reportes de bob) y "Recepción video" están en "Buena". Después del corte, en cada frame hasta `ultimo_evento + 5 s` no llega ningún evento de calidad nuevo; el nivel combinado y la fila "Recepción video" (la del último evento) siguen en "Buena" en todos los frames anteriores a `ultimo_evento + 5 s`, incluido `+ 4,9 s`, y en `+ 5 s` pasan a "Sin datos".
- [x] 6.4 Hallazgo 7: `rtcp_rr` y `rtcp_sr` arman su cabecera con un único helper `report_header`, sin cambiar los bytes. Verificar que `calidad_2_8_rr_y_sr_con_bytes_de_la_linea_base` y `rtcp_rr_y_rtcp_sr_arman_los_paquetes_del_hilo` pasan sin editarse.
- [x] 6.5 Hallazgo 3: no había test del demux de `RtcpPacket::from_bytes` (los de `packet.rs` están comentados desde la línea base). Agregar en `src/logger.rs` un `Logger::sin_archivo()` solo para tests (`#[cfg(test)]`, no crea `logs/` ni escribe) y en `src/client/rtcp/packet.rs` un test de soporte que serialice un RR y un SR y verifique que `RtcpPacket::from_bytes` devuelve la variante correcta con sus campos. Esto agrega un test a `src/client/rtcp/` (la verificación 4.2 "`git diff -- src/client/rtcp/` vacío" deja de valer): los tests existentes del módulo no se editan y el formato en el cable no cambia.
- [x] 6.6 Hallazgos 4, 6 y 8: documentarlos en design.md, 4 y 6 como riesgos aceptados y 8 como rechazado por la decisión D1.
- [x] 6.7 Verificar con la skill `roomrtc-verify` (lib 167 = 165 + 6.1 + 6.5, 3 en `calidad_integracion`, 37 `calidad_`, clippy con los 2 avisos de la línea base), `cargo valgrind test --lib` y `cargo valgrind test --test calidad_integracion`, y que `openspec validate call-quality-integration --strict` pasa.

## Workflow follow-up

- Correr la skill `roomrtc-verify` y `/opsx:verify call-quality-integration` **antes** de `/opsx:archive` (en el Hito 3 el orden quedó al revés). El verify tiene que encontrar tildadas todas las tasks, incluidas las de la prueba manual (grupo 5), y 0 CRITICAL.
- `/opsx:archive call-quality-integration`.
- PR hacia `feat/indicador_calidad` y análisis de SonarQube Cloud. Al cerrar la feature, versión `0.2.0-call-quality`.
