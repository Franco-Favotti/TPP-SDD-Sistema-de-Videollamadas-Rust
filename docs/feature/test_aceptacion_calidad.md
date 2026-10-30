## Roadmap y tests de aceptación

Cada hito tiene un **Background** y criterios Given/When/Then. Cada criterio `N.M` tiene un test en Rust nombrado `calidad_<N>_<M>_<descripcion>` (por ejemplo `calidad_1_4_calcula_rtt_desde_lsr_y_dlsr`).

**Para avanzar de hito:** (a) todos los tests del hito existen, se vio que fallaban antes de implementar y ahora pasan, (b) `cargo test` en verde sin regresiones respecto de la línea base (107 tests), (c) `cargo fmt --all -- --check` y `cargo clippy --all-targets` sin advertencias nuevas, (d) `/opsx:verify` sin CRITICAL, (e) el análisis de SonarQube Cloud de la rama no agrega bugs ni vulnerabilidades.


### Hito 1 — Cálculo y reglas de calidad (sin red ni UI)

**Background**
```yaml
umbrales_de_test:                 # el test pasa los umbrales explícitos al clasificador
  perdida_pct: [2, 10]            # buena < 2, mala >= 10
  jitter_ms: [30, 100]
  rtt_ms: [150, 400]
histeresis_de_test: 3 reportes
sin_datos_de_test: 5 s            # el reloj se inyecta; ningún test espera tiempo real
produccion:                       # solo se verifica en 1.12
  QUALITY_LOSS_PCT: [2, 10]
  QUALITY_JITTER_MS: [30, 100]
  QUALITY_RTT_MS: [150, 400]
  QUALITY_HYSTERESIS_REPORTS: 3
  QUALITY_STALE_SECS: 5
llamada: activa
usuarios: alice (local), bob (par)
```

| #    | Given / When / Then |
|------|---------------------|
| 1.1  | Dado `fraction_lost` 0, 26 y 255, cuando se convierte a porcentaje, entonces vale 0 %, 10,16 % y 99,61 % respectivamente |
| 1.2  | Dado jitter 4050 con reloj de 90 kHz y jitter 2160 con reloj de 48 kHz, cuando se convierte a milisegundos, entonces ambos valen 45 ms |
| 1.3  | Dada una muestra con pérdida 1 %, jitter 20 ms y RTT 100 ms, cuando se clasifica, entonces el nivel es "Buena" |
| 1.4  | Dados LSR `0x0001_0000` (1 s), DLSR `0x0000_8000` (0,5 s) y llegada `0x0001_C000` (1,75 s), cuando se calcula el RTT, entonces vale 250 ms |
| 1.5  | Dado LSR 0, cuando se calcula el RTT, entonces el resultado es "sin dato" y una muestra con pérdida 1 % y jitter 20 ms se clasifica "Buena" igual |
| 1.6  | Dadas tres muestras que solo superan un umbral cada una (pérdida 10 %; jitter 100 ms; RTT 400 ms), cuando se clasifican, entonces las tres son "Mala". Con 9,9 %, 99 ms y 399 ms son "Regular" |
| 1.7  | Dado que el sentido de envío es "Buena" y el de recepción es "Mala", cuando se combinan, entonces el nivel de la llamada es "Mala" |
| 1.8  | Dados un RTT negativo, un RTT de 61 s y un jitter de 11 s, cuando se valida la muestra, entonces cada una se rechaza con un error identificable y sin panic |
| 1.9  | Dado el nivel "Buena", cuando llega una muestra "Mala", entonces el nivel pasa a "Mala" de inmediato. Dado "Sin datos", la primera muestra fija su nivel de inmediato, sea cual sea |
| 1.10 | Dado el nivel "Mala", cuando llegan 2 muestras "Buena", entonces sigue en "Mala"; cuando llega la tercera consecutiva, pasa a "Buena". Si entre ellas llega una "Regular", el conteo vuelve a empezar |
| 1.11 | Dado un último reporte en t = 0 s, cuando se consulta el nivel en t = 4,9 s, entonces conserva su valor; en t = 5 s es "Sin datos". Al iniciar la llamada, antes de cualquier reporte, también es "Sin datos" |
| 1.12 | Dados los valores de producción, entonces las constantes valen 2/10 %, 30/100 ms, 150/400 ms, 3 reportes y 5 s |
| 1.13 | Dado un intervalo con 100 paquetes esperados y 90 recibidos, cuando se calcula la pérdida del intervalo, entonces `fraction_lost` vale 25; el intervalo siguiente con 100 esperados y 100 recibidos vale 0 |
| 1.14 | Dado un intervalo con más paquetes recibidos que esperados (duplicados), cuando se calcula la pérdida, entonces vale 0 y no hay overflow ni panic |


### Hito 2 — Integración con el motor RTCP (sin sockets ni hilos)

**Background**
```yaml
estado: mapa HashMap<PeerId, PeerInfo> con un peer (bob), con su PeerInfo armado a mano como en insert_dummy_peer (peer.rs)
                                  # no se usa PeerState: PeerState::new exige los sockets y setup_peer_state
                                  # hace UdpSocket::bind("127.0.0.1:0"); la función pura recibe &mut HashMap<PeerId, PeerInfo>
ssrc_local: 1111                  # video
ssrc_local_audio: 1112
ssrc_bob: 2222
reloj: NTP compacto inyectado, y now: Duration desde call_start, inyectado
procesamiento: la función pura extraída de rtcp_handler_thread, que devuelve los eventos a emitir
reportes:
  rr_bob: bloque sobre ssrc 1111 con fraction_lost 26, jitter 4050 (video), LSR 0x0001_0000, DLSR 0x0000_8000
  llegada: 0x0001_C000
```

| #   | Given / When / Then |
|-----|---------------------|
| 2.1 | Dado `rr_bob`, cuando se procesa con la llegada del Background, entonces se emite exactamente un `EngineEvent::CallQuality` de sentido envío con pérdida 10,16 %, jitter 45 ms y RTT 250 ms. Si el RR trae además un bloque sobre un SSRC que no es nuestro (2222), sigue habiendo exactamente un evento de calidad |
| 2.2 | Dado `rr_bob` con LSR 0, cuando se procesa, entonces el evento de calidad tiene RTT "sin dato" y no hay panic |
| 2.3 | Regresión: dado `rr_bob`, cuando se procesa, entonces `remote_stats` del peer no gana ninguna entrada nueva, y los bloques que arma `build_reception_reports` no incluyen el SSRC local 1111. Un SR de bob con SSRC 2222 sin entrada previa tampoco crea ninguna; si la entrada 2222 ya existe, el SR actualiza su LSR |
| 2.4 | Dado un primer intervalo con 100 paquetes RTP esperados de bob de los que llegan 90, y un segundo intervalo con 100 esperados y 100 recibidos, cuando se arma un reporte al final de cada intervalo, entonces el primero tiene `fraction_lost` 25 y el segundo 0 |
| 2.5 | Dado que se arma el reporte de recepción de cada segundo, cuando hay estadísticas de bob, entonces también se emite un `EngineEvent::CallQuality` de sentido recepción con los mismos valores del bloque. Si en el intervalo no llegó RTP nuevo de bob, el bloque se sigue enviando pero no se emite evento de calidad (así R7 lleva a "Sin datos" a los 5 s si el par se cae sin BYE) |
| 2.6 | Regresión: dado un `BYE` de bob, cuando se procesa, entonces se emite `EngineEvent::Bye` como hoy y ningún evento de calidad. Dado un `PLI`, se activa `force_keyframe` como hoy |
| 2.7 | Dado un RR truncado (menos de 24 bytes por bloque) o con `report_count` mayor a los bloques presentes, cuando se procesa, entonces no hay panic y no se emite ningún evento de calidad con datos inventados. Dado un RR completo con un bloque sobre 1111 con jitter de 11 s, se emite su `RtcpStats` y ningún `EngineEvent::CallQuality` |
| 2.8 | Regresión: dados los RR y SR de los tests existentes, cuando se serializan, entonces los bytes son idénticos a los de la línea base (el formato en el cable no cambia) |
| 2.9 | Dado un RR de bob sobre nuestro SSRC de audio 1112 con jitter 2160 (reloj de 48 kHz), cuando se procesa, entonces el `EngineEvent::CallQuality` de sentido envío tiene jitter 45 ms |


### Hito 3 — Integración con la UI (egui)

**Background**
```yaml
panel: QualityPanel::default() dentro de VideoScreen, actualizado por drain_engine_events (D4 de call-quality-ui), al que delega process_engine_events
render: egui::Context headless (Context::default().run(...)), sin ventana ni cámara
reloj: inyectado
limites: los de producción
eventos_pendientes: tres CallQuality "Buena" seguidos de uno "Mala"
```

| #   | Given / When / Then |
|-----|---------------------|
| 3.1 | Dada una llamada recién iniciada sin eventos, cuando se dibuja la pantalla, entonces el indicador muestra "Sin datos" en gris y el render no falla |
| 3.2 | Dados tres eventos "Buena", cuando se procesan, entonces el indicador muestra "Buena" en verde |
| 3.3 | Dado un evento con `fraction_lost` 26, jitter 45 ms y RTT 250 ms, cuando se abre el detalle, entonces se lee "Pérdida 10,2 %", "Jitter 45 ms" y "RTT 250 ms", y no aparece ningún valor crudo de 0 a 255 |
| 3.4 | Dado un evento con RTT "sin dato", cuando se abre el detalle, entonces se lee "RTT —" y el render no falla |
| 3.5 | Dado el indicador en "Buena", cuando pasan 5 s del reloj inyectado sin eventos, entonces el indicador muestra "Sin datos" |
| 3.6 | Dados los eventos pendientes del Background, cuando se procesan en un solo frame, entonces el indicador termina en "Mala" (el último evento empeora de inmediato) |
| 3.7 | Dado un indicador con datos, cuando empieza una llamada nueva (con su propio panel y su propio canal de eventos), entonces el indicador arranca en "Sin datos" y un evento de la llamada anterior no se muestra |
| 3.8 | Dados 2 eventos de calidad de la llamada anterior que llegan después de cortar, cuando empieza una llamada nueva y se procesan, entonces no hay panic y el indicador sigue en "Sin datos" |
| 3.9 | Regresión: en el render sin ventana siguen dibujados los botones de la pantalla de video (Cámara ON/OFF, mute, enviar archivo, Finalizar llamada), con los mismos textos, y el indicador está en la fila del título y no en la de controles; los tests existentes del proyecto pasan sin cambiar su semántica |
| 3.10 | Dada una configuración que solo trae `quality_loss_good_pct: 3`, cuando se leen los umbrales, entonces la pérdida vale 3/10 % y el resto toma los valores de producción; sin claves `quality_*`, los umbrales son exactamente los de producción |
| 3.11 | Dados umbrales en la configuración no numéricos (`abc`), negativos, con "Buena" mayor que "Mala", con histéresis 0 o con tiempo sin datos 0, cuando se leen, entonces se rechazan con un error identificable que nombra la clave, sin panic, y se usan los umbrales de producción; unos umbrales con NaN también se rechazan |

> Los criterios 3.10 y 3.11 se agregaron en la revisión del change `call-quality-ui` (2026-10-28): los umbrales se leen de `config/client.config`. En la misma revisión, 3.7 pasó a describir lo que prueba el test, y la vuelta a la lista de usuarios quedó en la prueba manual del Hito 4.


### Hito 4 — Integración y prueba manual

**Background**
```yaml
lados: alice y bob en memoria (tests/calidad_integracion.rs), cada uno con su mapa de peers, su QualityPanel y su canal de eventos
                                  # sin sockets, hilos, cámara ni tiempo real
medio: solo video                 # los slots de audio quedan en "Sin datos", que no empeora el nivel (R1)
ssrc_alice: 1111
ssrc_bob: 2222
rtp: un paquete de video cada 20 ms por lado
reportes: SR y RR cada 1 s, pasados por to_bytes / from_bytes y procesados con process_rtcp
retardo: 25 ms en cada sentido
reloj: simulado, en pasos de 5 ms; el NTP sale del mismo reloj
limites: los de producción
```

| #   | Given / When / Then |
|-----|---------------------|
| 4.1 | Dada una red sin pérdida, cuando alice y bob intercambian RTP y reportes durante varios ciclos de 1 s, entonces el indicador de los dos llega a "Buena" antes de t = 5 s y sigue en "Buena" a los 5 s, y el RTT del sentido de envío de alice vale 50 ms (± 1 ms). Test: `calidad_4_1_red_limpia_llega_a_buena` |
| 4.2 | Dada una red que descarta 1 de cada 8 paquetes RTP de alice hacia bob (12,5 %), cuando intercambian RTP y reportes durante varios ciclos de 1 s, entonces la fila "Envío video" del detalle de alice y la fila "Recepción video" del de bob muestran "Mala". Cuando la red vuelve a estar limpia, cada una de esas filas sigue en "Mala" después de dos reportes "Buena" seguidos y pasa a "Buena" con el tercero. Test: `calidad_4_2_perdida_simulada_lleva_a_mala` |
| 4.3 | Dados alice y bob en "Buena" por una red limpia, cuando bob deja de enviar RTP y reportes y alice sigue con sus ciclos, entonces 4,9 s después del último evento de calidad de alice su indicador conserva "Buena", y a los 5 s muestra "Sin datos". Test: `calidad_4_3_reportes_cortados_sin_datos_a_los_5_s` |

> 4.2 usa 12,5 % y no 10 %: con 90 de 100 recibidos, `fraction_lost` vale 25, que es 9,77 % y da "Regular" (R3, 1.13). Ver el design del change `call-quality-integration` (D4).

**Prueba manual**

- Dos procesos `cliente` reales con el `servidor` local, audio y video activos. Con `./test_network.sh clean` el indicador llega a "Buena" en menos de 5 s.
- Con `./test_network.sh 4g-bad` (8 % de pérdida, 120 ms de delay) el indicador pasa a "Regular" o "Mala" en ambos clientes. Con `./test_network.sh extreme` pasa a "Mala". Al volver a `clean`, regresa a "Buena" después de 3 reportes. Consignar los valores observados y las limitaciones de la medición (por ejemplo, que en la interfaz loopback el delay se aplica en ambos sentidos).
- Cortar la red de un cliente (o matar el proceso) durante la llamada: el otro muestra "Sin datos" a los 5 s. Llamada nueva: el indicador arranca en "Sin datos".
- Al terminar la llamada por "Finalizar llamada" o por un `BYE` del par, la app vuelve a la lista de usuarios (movido desde 3.7 en la revisión del change `call-quality-ui`).
- El detalle del indicador, anclado abajo a la izquierda, sin redimensionar y con altura máxima, no llega a la fila de controles, ni siquiera al achicar la ventana del cliente. Los controles (Cámara ON/OFF, mute, enviar archivo, Finalizar llamada) funcionan como antes.
- Cuando el par cuelga (llega su `BYE`), la llamada se cierra, se detiene la cámara y el estado dice "Peer … finalizó la llamada".
- `cargo valgrind test --lib` sin errores ni fugas.
- Análisis final de SonarQube Cloud (versión `0.2.0-call-quality`): Quality Gate aprobado y métricas registradas frente a la línea base.

> Del verify del Hito 3 vienen W1 (los efectos del `BYE` del par, que no se pueden construir en un test) y S3 (la ubicación del detalle respecto de los controles). La vuelta a la lista de usuarios viene de 3.7. Cada ítem tiene su task con checkbox en el grupo 5 del change `call-quality-integration`.


### Criterios globales (Definition of Done de la feature)
- [ ] Todos los tests de los Hitos 1 a 4 pasan, cada uno con su nombre `calidad_<N>_<M>_...`.
- [ ] Ningún test existente se rompe. Resultado igual o mejor que la línea base.
- [ ] Ningún test de calidad depende de red real, cámara, tiempo real ni archivos de configuración.
- [ ] Sin cambios en `src/server/servidor.rs`, en `src/server/protocol.rs` ni en el formato de RTCP en el cable.
- [ ] Quality Gate de SonarQube Cloud aprobado sobre el código nuevo, con cobertura del código nuevo ≥ 80 %.
- [ ] `openspec/specs/` contiene la spec de calidad de la llamada archivada.
