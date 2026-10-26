# RoomRTC · Feature: indicador de calidad de la llamada

> **Resumen.** Mientras dura una videollamada, el cliente informa con un semáforo cómo está la conexión con el otro participante. El dato sale de los reportes RTCP que el sistema ya intercambia; no hace falta tráfico nuevo.


## 1. Problema actual

RoomRTC envía y recibe reportes RTCP (SR y RR) una vez por segundo, pero esa información hoy no le sirve al usuario:

1. **Valores ilegibles.** La ventana "Estadísticas de Red (RTCP)" muestra la pérdida como un número de 0 a 255 y la secuencia RTP más alta, datos que solo entiende quien conoce el protocolo.
2. **RTT ausente.** Los bloques de reporte traen los campos LSR y DLSR, pero nadie calcula el tiempo de ida y vuelta.
3. **Pérdida que no se recupera.** La fracción perdida se calcula desde el comienzo de la llamada y no por intervalo. Después de un corte de red, el valor queda alto aunque la conexión se normalice.
4. **Estadísticas mezcladas.** Al procesar el RR del par, `thread.rs` guarda una entrada con nuestro propio SSRC dentro de `remote_stats`, junto a los datos de recepción (a confirmar en el checklist previo).


## 2. Comportamiento esperado

En la pantalla de video aparece un indicador con uno de estos estados. El estado de la llamada es el **peor** entre lo que recibimos (medido localmente) y lo que enviamos (según el reporte del par).

| Estado        | Color | Condición                                                                  |
| ------------- | ----- | -------------------------------------------------------------------------- |
| **Buena**     | Verde | Pérdida menor a 2 %, jitter menor a 30 ms y RTT menor a 150 ms             |
| **Regular**   | Amarillo | Alguna métrica supera el umbral de "Buena" pero ninguna llega a "Mala"  |
| **Mala**      | Rojo  | Pérdida de 10 % o más, jitter de 100 ms o más, o RTT de 400 ms o más       |
| **Sin datos** | Gris  | Comienzo de la llamada, o 5 segundos sin recibir reportes                  |

Al pulsar el indicador se despliega el detalle de ambos sentidos con pérdida en %, jitter en ms y RTT en ms. Cuando la llamada termina, el indicador vuelve a "Sin datos" y la llamada siguiente empieza de cero.


## 3. Reglas de negocio

| ID  | Regla |
| --- | ----- |
| R1  | El nivel surge de la peor métrica (pérdida, jitter o RTT) y del peor de los dos sentidos. |
| R2  | Los límites son exactos: menor estricto para "Buena" y mayor o igual para "Mala". |
| R3  | La pérdida en porcentaje se obtiene como `fraction_lost × 100 / 256`. |
| R4  | El RTT se calcula como llegada − LSR − DLSR, todo en NTP compacto (1/65536 s). Con LSR igual a 0 todavía no hay dato de RTT, y su ausencia no baja el nivel. |
| R5  | Los datos del par no se dan por buenos: un RTT negativo o mayor a 60 s, un jitter mayor a 10 s o un reporte truncado se descartan, sin que la aplicación falle. Un RTT negativo de menos de 1 ms se toma como 0 ms, porque sale del redondeo de DLSR en enlaces cortos (loopback, LAN); uno de 1 ms o más se descarta. |
| R6  | Bajar de nivel es inmediato. Subir exige 3 reportes seguidos en el nivel mejor, para que el indicador no parpadee. Desde "Sin datos", la primera muestra fija el nivel directamente. |
| R7  | Si pasan 5 s sin reportes, el estado pasa a "Sin datos". |
| R8  | La pérdida se mide por intervalo (RFC 3550, apéndice A.3): un intervalo sin pérdidas reporta 0, aunque antes haya habido un corte. |
| R9  | El RR del par no crea entradas en `remote_stats`; las estadísticas de envío y de recepción quedan separadas. |
| R10 | La interfaz usa unidades legibles (%, ms) y acompaña el color con texto. |
| R11 | Al cortar la llamada se descarta el estado del indicador; los eventos rezagados de una llamada no se muestran en la siguiente. |
| R12 | El indicador no altera los controles existentes (cámara, mute, archivos, finalizar llamada) ni el manejo de BYE y PLI. |
| R13 | No se tocan `src/server/servidor.rs`, `src/server/protocol.rs` ni el formato de RTCP que viaja por la red. |
| R14 | El jitter se convierte a ms con el reloj del medio al que se refiere: 90 kHz para video y 48 kHz para audio. Incluye el jitter que informa el par en su RR sobre nuestros SSRC, que hoy se divide siempre por 90 kHz. |


## 4. Tareas de implementación

**Lógica (sin dependencias de red ni de UI)**
- [ ] Crear `src/client/call/quality.rs` con la conversión de pérdida a porcentaje, el cálculo de RTT, la clasificación por niveles y un error tipado para muestras inválidas.
- [ ] Agrupar umbrales, histéresis y tiempo máximo sin datos en `QualityThresholds` (su `Default` usa los valores de producción) y exponer esos valores como constantes públicas: 2/10 %, 30/100 ms, 150/400 ms, 3 reportes y 5 s.
- [ ] Recibir el reloj como parámetro (`Duration` desde el inicio de la llamada) en toda función que dependa del tiempo, para que los tests no tengan que esperar.

**Motor RTCP**
- [ ] Agregar `expected_prior` y `received_prior` a `RemoteRtcpStats` y calcular `fraction_lost` por intervalo.
- [ ] Separar de `rtcp_handler_thread` (`src/client/thread.rs`) una función pura sobre el mapa de `PeerInfo` que reciba un `RtcpPacket` y devuelva los eventos que corresponde emitir.
- [ ] Sumar la variante `EngineEvent::CallQuality`, con sentido (`Envio` o `Recepcion`), pérdida en %, jitter en ms y RTT opcional en ms.

**Interfaz (egui)**
- [ ] Modelar el estado del indicador en `QualityPanel` (con `Default`) dentro de `VideoScreen`, separado del código que dibuja, para poder testearlo.
- [ ] Reemplazar la ventana de estadísticas crudas por el indicador y su detalle en unidades legibles.


## 5. Criterio de terminado

La feature se da por cerrada cuando se cumplen todos estos puntos:

- Los escenarios de `test_aceptacion_calidad.md` tienen cada uno su test, con nombre `calidad_<hito>_<n>_<descripcion>` (por ejemplo `calidad_1_4_calcula_rtt_desde_lsr_y_dlsr`), y todos pasan.
- La verificación local termina sin errores nuevos respecto de la línea base:

```bash
cargo test calidad_
cargo test
cargo fmt --all -- --check
cargo clippy --all-targets
cargo valgrind test --lib
```

- SonarQube Cloud aprueba el Quality Gate de la rama sobre el código nuevo: sin bugs ni vulnerabilidades nuevas y con al menos 80 % de cobertura en lo agregado.


## 6. Qué no incluye

- Adaptar bitrate o resolución según la calidad medida.
- Terminar la llamada sola cuando la calidad es mala o faltan datos.
- Guardar, graficar o exportar el historial de calidad.
- Indicadores separados por sentido o por medio (audio y video) en la vista principal; esa apertura queda solo en el detalle.
- Modificar el servidor de señalización, su protocolo o el formato de RTCP (por ejemplo, agregar paquetes XR).


## 7. Checklist previo a la implementación

| Punto | Qué verificar |
| ----- | ------------- |
| Línea base local | Correr `cargo build`, `cargo test`, `cargo fmt --all -- --check`, `cargo clippy --all-targets` y `cargo valgrind test --lib`, y anotar dependencias del sistema (libvpx, ALSA, Opus, udev, OpenSSL). Medición previa: 107 tests en verde, formato sin cambios, Valgrind sin errores, y `cargo clippy -- -D warnings` con 2 errores ya existentes en Rust 1.97 (`for_kv_map` en `video_jitter_buffer.rs:268` y `unnecessary_sort_by` en `ice/agent.rs:103`). |
| Línea base en SonarQube Cloud | Analizar el código original sin cambios en `src/` (versión `0.1.0-baseline`) y anotar bugs, vulnerabilidades, code smells, cobertura, duplicación y complejidad. |
| Flujo de RTCP | Quién arma los RR/SR (`rtcp_sender_thread`, cada 1 s), quién los procesa (`rtcp_handler_thread`) y qué SSRC se guarda en `remote_stats`. Confirmar la mezcla de estadísticas en la rama `RtcpPacket::Rr` de `thread.rs`. |
| Unidades | NTP compacto (los 32 bits centrales), LSR y DLSR en 1/65536 s, jitter en unidades del reloj RTP (90 kHz en video, 48 kHz en audio). |
| Ciclo de vida | Confirmar que cada `CallSession` crea su propio `event_rx` y que un evento de una llamada anterior no puede llegar a la siguiente. |
| Consumo de eventos | Verificar que `process_engine_events` vacía todos los eventos pendientes en cada frame (`while let`). |
| Umbrales | Probar los valores con los perfiles `clean`, `4g-bad` y `extreme` de `test_network.sh` y ajustarlos acá si hace falta. Tienen que poder inyectarse, igual que el reloj. |


## 8. Planificación

**Día 1.** Checklist previo y línea base en SonarQube Cloud, `openspec init`, Hito 1 (lógica) e Hito 2 (motor RTCP).

**Día 2.** Hito 3 (interfaz), Hito 4 (integración y prueba manual), `/opsx:archive` y análisis final en SonarQube Cloud.
