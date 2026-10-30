# Indicador de calidad de la llamada

Este documento explica, para quien mantiene el código, de dónde sale cada número del indicador de calidad, cómo se combina en un nivel y qué limitaciones tiene la medición. La descripción para el usuario está en el [README](../README.md#indicador-de-calidad-de-la-llamada); los requisitos, en `openspec/specs/call-quality/spec.md`.

## Flujo

```
  cliente A (nosotros)                                             cliente B (el par)
  ------------------------------------------------                ------------------
  RTP recibido de B
    |  video_threads / audio_threads
    |  update_remote_rtcp_stats -> remote_stats[ssrc de B]
    v
  rtcp_sender_thread (cada 1 s)
    |  lock peer_state:  rtcp_rr(peer)  -> bloques, RR, eventos de Recepcion
    |  lock local_stats: rtcp_sr(..., now_ntp()) -> SR
    |  rtcp_outputs: eventos -> event_tx ;  RR, SR -> socket  ---------->  B
    |
    |                                     RR de B sobre nuestros SSRC  <---------  B
    |                                         |
    |                     rtcp_handler_thread: process_rtcp
    |                                         |  evento de Envio (con RTT)
    v                                         v
  event_tx  ---- EngineEvent::CallQuality ---->  event_rx (canal propio de la llamada)
                                                    |
                         VideoScreen::process_engine_events (cada frame)
                                                    |  drain_engine_events
                                                    v
                         QualityPanel: un QualityTracker por sentido y medio
                                                    |  peor de los 4
                                                    v
                         show_header (indicador) y show_detail (ventana de detalle)
```

- `rtcp_rr`, `rtcp_sr`, `rtcp_outputs`, `reception_report`, `process_rtcp`, `rtcp_sender_thread` y `rtcp_handler_thread` están en `src/client/thread.rs`.
- `update_remote_rtcp_stats`, `build_reception_reports`, `interval_fraction_lost` y `compute_dlsr` están en `src/client/rtcp/packet.rs`.
- `loss_percent`, `jitter_ms`, `compact_rtt_ms`, `QualitySample`, `classify` y `QualityTracker` están en `src/client/call/quality.rs`.
- `QualityPanel`, `drain_engine_events`, `show_header` y `show_detail` están en `src/client/ui/quality_panel.rs`.

## Los dos sentidos

| Sentido | Qué mide | De dónde sale | RTT |
| --- | --- | --- | --- |
| **Envío** | Cómo nos recibe el par | El RR del par, con un bloque por cada uno de nuestros SSRC (`process_rtcp`) | Sí |
| **Recepción** | Cómo recibimos al par | Nuestro propio reporte de recepción, armado cada 1 s (`reception_report`) | No |

El RTT solo existe en el sentido de envío: se calcula con el LSR y el DLSR que el par pone en su RR sobre nuestros SR. Nuestro propio reporte describe lo que recibimos y no tiene con qué medir el tiempo de ida y vuelta.

El sentido de recepción solo emite una muestra si llegó RTP nuevo del par desde el reporte anterior. El bloque del RR se sigue enviando igual, pero sin muestra el indicador llega a "Sin datos" a los 5 s si el par se cae sin mandar BYE.

## Las métricas

| Métrica | Origen | Conversión |
| --- | --- | --- |
| Pérdida | `fraction_lost` del bloque, 0 a 255, **por intervalo** (RFC 3550, A.3): esperados y recibidos desde el reporte anterior, con 0 si no hubo pérdidas o hubo duplicados (`interval_fraction_lost`) | `fraction_lost × 100 / 256`, sin redondear (`loss_percent`) |
| Jitter | `jitter` del bloque, en ticks del reloj RTP (RFC 3550, A.8; `update_remote_rtcp_stats`) | `ticks × 1000 / reloj`, con 90 kHz para video y 48 kHz para audio (`jitter_ms`). En el sentido de envío el reloj es el de nuestro SSRC al que se refiere el bloque |
| RTT | llegada del RR − LSR − DLSR, los tres en NTP compacto (1/65536 s). LSR son los 32 bits centrales del NTP del último SR; DLSR, el tiempo desde que llegó ese SR hasta que se armó el bloque (`compute_dlsr`) | `× 1000 / 65536` (`compact_rtt_ms`). Con LSR 0 todavía no hay dato, y su ausencia no baja el nivel |

Antes de clasificar, `QualitySample::new` descarta las muestras que no tienen sentido: RTT negativo o mayor a 60 s, jitter mayor a 10 s, o pérdida fuera de 0 a 100 %. Un RTT negativo de menos de 1 ms se toma como 0 ms: sale del redondeo del DLSR en enlaces cortos (loopback, LAN).

### Redondeo del 10 %

`fraction_lost` es un entero de 8 bits, así que la pérdida se cuantiza en pasos de 1/256 (≈ 0,39 %). Con exactamente 10 % de pérdida en un intervalo (90 de 100 recibidos), `fraction_lost` vale `(10 × 256) / 100 = 25`, que es **9,77 %**: menor que el umbral de "Mala" (10 %), así que el nivel es **"Regular"**. Para llegar a "Mala" por pérdida hace falta `fraction_lost` ≥ 26 (10,16 %). Por eso el test de integración `calidad_4_2` simula 12,5 % de pérdida y no 10 %.

## Nivel, histéresis y "Sin datos"

- **Clasificación** (`classify`): una muestra es "Mala" si alguna métrica llega a su umbral de "Mala" (mayor o igual), "Buena" si todas las métricas presentes están por debajo de su umbral de "Buena" (menor estricto), y "Regular" en otro caso.
- **Histéresis** (`QualityTracker`): bajar de nivel es inmediato; subir exige 3 muestras seguidas del mismo nivel mejor. Una muestra de otro nivel reinicia la cuenta. Desde "Sin datos", la primera muestra fija el nivel directamente.
- **"Sin datos"**: cada sentido y medio pasa a "Sin datos" cuando pasaron 5 s desde su última muestra. El reloj es el tiempo desde el inicio de la llamada y se recibe como parámetro, así que los tests no esperan tiempo real.
- **Nivel de la llamada**: `QualityPanel` tiene un tracker por sentido (envío, recepción) y medio (video, audio). El indicador muestra el peor de los cuatro; un slot en "Sin datos" no empeora a los demás.
- Cada llamada crea su propio panel y su propio canal de eventos: lo que quede de una llamada anterior no aparece en la siguiente.

Los umbrales, la histéresis y el tiempo sin datos se leen de `config/client.config` (claves `quality_*`, ver el README).

## Limitaciones de la medición

- **Loopback.** `test_network.sh` aplica `tc netem` sobre la interfaz `lo`. Con los dos clientes en la misma máquina, todos sus paquetes pasan por `lo` en los dos sentidos, así que el delay, la pérdida y el jitter configurados afectan a ida y vuelta, y a los dos clientes por igual. Por ejemplo, el RTT medido es del orden del doble del delay del perfil.
  - Esto vale aunque los clientes se conecten por la IP de la LAN y no por `127.0.0.1`. En la prueba manual se conectaron por `192.168.0.15`, y Linux enruta las direcciones propias por `lo` (`ip route get 192.168.0.15` → `local 192.168.0.15 dev lo`). Por eso `netem` sobre `lo` sí afectó la llamada.
  - Como los dos sentidos se degradan a la vez, la prueba no distingue un problema de envío de uno de recepción. Eso queda para una prueba en dos máquinas, con `INTERFACE=wlan0` o `eth0`.
- **El test de integración es solo de video.** `tests/calidad_integracion.rs` simula alice y bob en memoria intercambiando RTP de video y reportes RTCP. Los slots de audio quedan en "Sin datos" en ese test (no empeoran el nivel); el audio lo cubren los tests de unidad (`calidad_2_9`) y los de la interfaz.
- **El test de integración prueba el armado puro, no el hilo.** El arnés llama a `rtcp_rr`, `rtcp_sr` y `rtcp_outputs` como lo hace `rtcp_sender_thread`; el hilo en sí (locks, filtro `is_active`, envío por los canales) no se ejecuta en los tests.
- **El RTT depende del video.** El SR sale con el SSRC de video, y el par solo guarda su LSR si ya tiene estadísticas de recepción de ese SSRC (es decir, si recibió video). Si un cliente no envía video, el par no guarda el LSR y el RTT de envío de ese cliente queda "sin dato". Por el mismo motivo, las filas de audio del detalle muestran "RTT —".

## Valores observados en la prueba manual

Prueba manual del Hito 4 (tasks 5.1 a 5.4 del change `call-quality-integration`), el 2026-10-29, con dos clientes y el servidor en la misma máquina. En los dos clientes el indicador se comportó como se esperaba. Los valores numéricos del detalle no se registraron.

| Perfil | Pérdida | Jitter | RTT | Indicador |
| --- | --- | --- | --- | --- |
| `clean` | no registrada | no registrado | no registrado | "Buena" en menos de 5 s |
| `4g-bad` (8 %, 120 ms) | no registrada | no registrado | no registrado | "Regular" o "Mala", como se esperaba (no se anotó cuál) |
| `extreme` (20 %, 200 ms) | no registrada | no registrado | no registrado | "Mala" |
| vuelta a `clean` | no registrada | no registrado | no registrado | "Buena" después de 3 reportes |

También salieron como se esperaba:
- Un cliente cerrado sin colgar: el otro pasa a "Sin datos" a los 5 s.
- La llamada nueva arranca en "Sin datos".
- El BYE del par cierra la llamada y detiene la cámara (en los logs: `[VideoScreen] Recibido BYE` y `thread camara finalizado`).
- El detalle no llega a los controles, que funcionan como antes.
- La app vuelve a la lista de usuarios.
