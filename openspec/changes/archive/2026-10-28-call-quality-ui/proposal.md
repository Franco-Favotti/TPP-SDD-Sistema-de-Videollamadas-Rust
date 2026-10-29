# Proposal

## Why

Con el Hito 2, el motor RTCP emite `EngineEvent::CallQuality` por sentido y por medio, pero
`VideoScreen::process_engine_events` los descarta (`EngineEvent::CallQuality(_) => {}`). Además,
la pantalla de video sigue mostrando la ventana "Estadísticas de Red (RTCP)", con `fraction_lost`
crudo (0 a 255) y la secuencia más alta: datos que el usuario no entiende (problema 1 de la spec
de la feature). Este change es el Hito 3. Muestra el semáforo de calidad y su detalle en
unidades legibles, y permite ajustar los umbrales desde `config/client.config` antes de la prueba
manual del Hito 4.

## What Changes

- Nuevo módulo `src/client/ui/quality_panel.rs`:
  - `QualityPanel` (con `Default`) guarda un `QualityTracker` y la última muestra por cada
    sentido (envío y recepción) y medio (video y audio), según D6 del Hito 2.
  - El nivel de la llamada es el peor de los cuatro (R1).
  - Expone un modelo de vista puro (texto, color y filas del detalle) y las funciones de
    dibujo, todo con el reloj (`Duration`) como parámetro.
- `VideoScreen`:
  - `process_engine_events` delega el vaciado del canal en `drain_engine_events`, que le pasa
    cada `CallQuality` al panel con `now = call_start.elapsed()`. Cada `Bye` sigue aplicando sus
    efectos en orden, a través de un callback.
  - Muestra en la fila del título un indicador con color y texto ("Buena", "Regular", "Mala",
    "Sin datos") (R10).
  - Al pulsar el indicador se abre o cierra el detalle: una fila por sentido y medio, con
    "Pérdida 10,2 %", "Jitter 45 ms" y "RTT 250 ms", o "RTT —" sin dato. El detalle es una
    ventana anclada abajo a la izquierda, sin redimensionar y con altura máxima.
- **BREAKING (UI)**: se elimina la ventana "Estadísticas de Red (RTCP)". `VideoScreen` deja de
  guardar `sr_stats` y `rr_stats`. El motor sigue emitiendo `RtcpStats` y la pantalla lo ignora.
- Umbrales configurables:
  - `QualityThresholds::from_config(&Config)` lee las claves enteras `quality_loss_good_pct`,
    `quality_loss_bad_pct`, `quality_jitter_good_ms`, `quality_jitter_bad_ms`,
    `quality_rtt_good_ms`, `quality_rtt_bad_ms`, `quality_hysteresis_reports` y
    `quality_stale_secs`.
  - Una clave que falta toma el valor de producción.
  - Una clave no numérica o negativa se rechaza con un error tipado.
  - `QualityThresholds::validate` (hallazgo 6 del Hito 1) rechaza NaN, valores negativos,
    buena > mala, histéresis 0 y tiempo sin datos 0, con un error tipado.
  - `from_config_or_default` devuelve los valores de producción y el error cuando la config no
    es válida, y el cliente lo loguea.
- `Config`:
  - `Config::parse(&str)` se extrae de `Config::load`, para poder testear la lectura sin
    archivos.
  - `Config::get_value(key)` distingue una clave ausente de una con un tipo que no corresponde.
  - `config/client.config` lleva las claves nuevas con los valores de producción.
- El dibujo de los controles pasa de `VideoScreen::show_controls` a una función pura
  `draw_controls`, que devuelve la acción pulsada. Los textos de los botones y lo que hace cada
  uno quedan idénticos; solo cambia dónde se dibujan. Así el render sin ventana puede
  comprobarlos.
- Sin cambios:
  - El comportamiento de los controles de la pantalla de video (Cámara ON/OFF, Mute, Enviar
    archivo, Finalizar llamada).
  - El manejo de BYE y PLI, el formato de RTCP en el cable y `src/server/` (R12, R13).
- Tests:
  - `calidad_3_1` a `calidad_3_11`, uno por criterio del Hito 3 de
    `docs/feature/test_aceptacion_calidad.md`. 3.10 y 3.11 se agregaron en la revisión de este
    change.
  - Dos tests de soporte sin el prefijo `calidad_`: `config_parse_lee_enteros_booleanos_y_texto`
    y `drain_aplica_cada_bye_en_orden`.

## Capabilities

### New Capabilities
<!-- Ninguna. -->

### Modified Capabilities
- `call-quality`: se agregan el indicador de calidad en la pantalla de video (nivel combinado
  de los cuatro sentidos y medios, colores y texto, detalle en unidades legibles), el ciclo de
  vida por llamada (R11), los controles sin cambios (R12) y los umbrales leídos de la
  configuración y validados. El requisito "Umbrales de producción" no cambia.
- `rtcp-statistics`:
  - La entrega de eventos a la pantalla de video cambia: `RtcpStats` ya no se guarda,
    `CallQuality` actualiza el indicador y cada `Bye` se aplica en orden.
  - Se elimina el requisito "Ventana de estadísticas de red".

## Impact

- Código nuevo: `src/client/ui/quality_panel.rs`.
- Código modificado:
  - `src/client/ui/mod.rs`.
  - `src/client/ui/video_screen.rs` (`draw_controls`; `VideoScreen::new` recibe los umbrales).
  - `src/client/call/quality.rs`.
  - `src/config_loader.rs` (`parse` y `get_value`).
  - `src/client/interfaz.rs`.
- Configuración: `config/client.config` gana 8 claves `quality_*`.
- Documentación: `docs/feature/test_aceptacion_calidad.md`, con los criterios 3.10 y 3.11, el
  3.7 ajustado, el Background del Hito 3 y la prueba manual del Hito 4.
- Sin cambios en `src/server/`, `src/client/rtcp/`, el formato de RTCP en el cable ni el motor
  RTCP. Sin dependencias nuevas: los tests dibujan con `egui::Context::default().run(...)`, de
  egui 0.33 (vía eframe).
