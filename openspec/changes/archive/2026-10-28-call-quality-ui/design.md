# Design

## Context

Ver `proposal.md` (Why) y los deltas de `specs/`. Estado actual relevante:

- `VideoScreen` (`src/client/ui/video_screen.rs`):
  - `process_engine_events` vacía `event_rx` con `while let`.
  - Cada `Bye` loguea, cambia el estado, pide cerrar, detiene la cámara y pide repintar en el
    momento en que se procesa. `RtcpStats` llena `sr_stats` y `rr_stats`, y `CallQuality(_)` cae
    en una rama vacía.
  - `show_stats` dibuja la ventana cruda anclada en `LEFT_BOTTOM`. Las otras ventanas ocupan
    `RIGHT_TOP` (notificaciones), `RIGHT_BOTTOM` (transferencias) y `CENTER` (ofertas).
  - Los controles son una fila `ui.horizontal` debajo del heading, dentro del `CentralPanel`.
    Los dibuja `show_controls`, que mezcla el dibujo con los efectos (cámara, mute, diálogo de
    archivo en otro hilo y `close_requested`).
- No se puede construir `VideoScreen` en un test sin `CameraController` ni `RtcEngine`, y la
  regla 4 prohíbe `CameraController` en los tests `calidad_`. Por eso la lógica y el dibujo que
  hay que testear tienen que vivir fuera de `VideoScreen`.
- `GuiApp` (`src/client/interfaz.rs`) crea un `VideoScreen` por llamada en
  `transition_to_video` y lo descarta (`video_screen = None`) al cortar, tanto por "Finalizar
  llamada" como por BYE. Cada `CallSession` crea su propio canal de eventos.
- Las piezas del Hito 2: `CallQualityEvent { direction: QualityDirection, media: RtcpMediaKind,
  sample: QualitySample }` (`rtc_engine.rs`). `RtcpMediaKind` no deriva `Copy`, `Eq` ni `Hash`.
- Las piezas del Hito 1 (`quality.rs`): `QualityTracker::{new, on_sample, level, reset}`,
  `QualityLevel::peor`, y `QualityThresholds` (sin validación: hallazgo 6) con sus constantes
  `QUALITY_*`.
- `Config` (`src/config_loader.rs`):
  - Solo se construye con `Config::load(path)`, que la regla 4 prohíbe en los tests.
  - Parsea `clave: valor` como `Number(i32)`, `Flag(bool)` o `Text`.
  - `get_int(key, default)` devuelve el default tanto si la clave falta como si no es entera, así
    que no distingue un `abc` o un `2.5` de una clave ausente.
- `Logger` solo tiene `info` y `error`.
- egui 0.33.3: `Context::run(&self, RawInput, impl FnMut(&Context)) -> FullOutput`. Corre sin
  ventana ni GPU.

## Goals / Non-Goals

**Goals:**
- El estado del indicador, el vaciado de eventos, el formato y el dibujo de la cabecera, los
  controles y el detalle quedan en código testeable sin `VideoScreen`, con el reloj y los
  umbrales como parámetro.
- Las funciones de dibujo se ejercitan con un `egui::Context` headless.

**Non-Goals:**
- Cambiar el motor RTCP, `EngineEvent`, `RtcpMediaKind` o el formato en el cable.
- Cambiar los textos o el comportamiento de los controles. Solo se mueve su dibujo (D8).
- Simular clics de puntero en los tests. El clic del indicador llama a `toggle_detail`, y los
  tests llaman a ese método directamente.
- Umbrales con decimales en `client.config`: `Config` solo parsea enteros, y los valores de
  producción lo son. Un `2.5` se rechaza como no numérico (D6).
- Tocar el flujo de `GuiApp` al cortar, que ya descarta el `VideoScreen`. Que la app vuelva a la
  lista de usuarios se comprueba en la prueba manual del Hito 4.
- Modificar los requisitos de histéresis y "Sin datos" de `call-quality` (ver D9).

## Decisions

### D1. `QualityPanel` en `src/client/ui/quality_panel.rs`

```
pub struct QualityPanel { slots: [Slot; 4], detail_open: bool }
struct Slot { tracker: QualityTracker, last: Option<QualitySample> }

impl Default for QualityPanel        // new(QualityThresholds::default())
impl QualityPanel {
    pub fn new(thresholds: QualityThresholds) -> Self
    pub fn on_event(&mut self, ev: &CallQualityEvent, now: Duration)   // tracker.on_sample + last
    pub fn level(&self, now: Duration) -> QualityLevel                 // fold con peor() (R1, D6)
    pub fn view(&self, now: Duration) -> QualityView
    pub fn toggle_detail(&mut self)
    pub fn detail_open(&self) -> bool
}
fn slot_index(direction: QualityDirection, media: &RtcpMediaKind) -> usize
```

- El orden fijo de los slots es Envío video, Envío audio, Recepción video y Recepción audio, que
  también es el orden de las filas del detalle.
- `slot_index` hace `match` sobre los dos enums, así no hace falta cambiar los derives de
  `RtcpMediaKind`, que está en `rtc_engine.rs`, fuera del alcance.
- Alternativas descartadas:
  - Un `HashMap<(QualityDirection, RtcpMediaKind), _>`: obliga a derivar `Hash`.
  - Dos trackers, uno por sentido: mezclan audio y video en la misma histéresis, que es justo
    lo que D6 del Hito 2 evitó.
- El módulo nuevo deja `video_screen.rs` sin crecer y concentra la cobertura del código nuevo
  (Sonar ≥ 80 %).

### D2. Modelo de vista y formato

```
pub struct QualityView { pub label: &'static str, pub color: Color32, pub rows: Vec<DetailRow> }
pub struct DetailRow {
    pub title: &'static str,      // "Envío video", ...
    pub level_label: &'static str,
    pub color: Color32,
    pub values: Option<[String; 3]>,  // None si el slot está en "Sin datos"
}
fn level_label(QualityLevel) -> &'static str    // "Buena" | "Regular" | "Mala" | "Sin datos"
fn level_color(QualityLevel) -> Color32         // GREEN | YELLOW | RED | GRAY
fn format_loss(pct: f64) -> String              // "Pérdida 10,2 %": {:.1} y '.' -> ','
fn format_jitter(ms: f64) -> String             // "Jitter 45 ms": {:.0}
fn format_rtt(ms: Option<f64>) -> String        // "RTT 250 ms" | "RTT —"
```

- `values` es `None` cuando `tracker.level(now)` es "Sin datos". Así una fila vencida no muestra
  los últimos valores como si fueran actuales.
- Las tres cadenas se dibujan cada una con su propio `ui.label`, para que cada texto sea un solo
  galley que los tests puedan encontrar.
- La coma decimal sale de un `replace('.', ",")` sobre el formato con un decimal. No se agrega
  una dependencia de locale.

### D3. Dibujo y ubicación

```
pub fn show_header(ui: &mut egui::Ui, panel: &mut QualityPanel, now: Duration)
//   ui.horizontal: heading "Bogosoft - Videollamada" + with_layout(right_to_left, badge)
//   badge = ui.button(RichText("● <label>").color(color)); clicked -> toggle_detail()
pub fn show_detail(ctx: &egui::Context, panel: &QualityPanel, now: Duration)
//   si detail_open: Window "Calidad de la llamada"
//     .anchor(LEFT_BOTTOM, [10, -10]).resizable(false).collapsible(false)
//     .max_height(DETAIL_MAX_HEIGHT)
//   y una fila por DetailRow (título, nivel en color, y valores o "Sin datos")
```

- El indicador va dentro de la fila del título y forma parte del layout, así que no puede tapar
  la fila de controles.
- El detalle ocupa la esquina que deja libre la ventana cruda eliminada. Para que no llegue a
  la fila de controles:
  - Está anclado abajo, así que crece hacia arriba desde el borde inferior.
  - No se puede redimensionar.
  - Tiene una altura máxima `DETAIL_MAX_HEIGHT` (constante del módulo, unos 160 px: el título y
    4 filas).
  - Con la ventana por defecto de eframe, el borde superior del detalle queda muy por debajo
    de la fila de controles (unos 80 px desde arriba).
- Ningún test automático lo verifica: el tamaño real depende de la ventana del sistema. Se
  comprueba en la prueba manual del Hito 4, achicando la ventana del cliente.
- `VideoScreen::update` reemplaza el `ui.heading(...)` por `show_header`, y `show_stats` por
  `show_detail`.
- Alternativas descartadas:
  - Una ventana flotante con todo: queda sobre el contenido.
  - El indicador en la fila de controles: cambia la fila que R12 protege.

### D4. Vaciado de eventos fuera de `VideoScreen`

```
// src/client/ui/quality_panel.rs
pub fn drain_engine_events(rx: &Receiver<EngineEvent>, panel: &mut QualityPanel,
                           now: Duration, mut on_bye: impl FnMut(u32))
```

- Vacía el canal con `while let Ok(event) = rx.try_recv()` y trata cada evento en el momento en
  que lo saca:
  - `Bye(ssrc)` llama a `on_bye(ssrc)`.
  - `CallQuality(ev)` llama a `panel.on_event(&ev, now)`.
  - `RtcpStats` se descarta.
- `RtcpStats` sigue en el canal aunque la UI ya no lo use: el escenario 2.7 de `call-quality`
  exige que el motor lo emita (un RR completo con jitter fuera de rango emite su `RtcpStats` y
  ningún `CallQuality`), y quitarlo cambiaría `thread.rs`, que este change no toca. El costo es
  un evento por reporte por segundo que la UI descarta (hallazgo 6 del code review). Es
  candidato a sacarse más adelante, en un change que modifique ese escenario.
- `VideoScreen::process_engine_events` le pasa un closure con los efectos de hoy, sin cambios:
  el log `[VideoScreen] Recibido BYE de {ssrc}`, el estado `Peer {ssrc} finalizó la llamada`,
  `close_requested = true`, `stop_camera()` y `request_repaint()`. Así se mantiene un log por
  BYE, con los efectos aplicados en orden.
  - El closure toma prestados `logger`, `status`, `close_requested` y `camera_controller`, y
    `drain_engine_events` toma `&mut self.quality`. Como son campos distintos de `self`, el
    préstamo es disjunto; si el compilador lo rechaza, se toman antes las referencias a cada
    campo.
- Los tests 3.6 y 3.8 usan esta misma función sobre un `mpsc::channel` propio, así que prueban
  el código de producción y no una copia del bucle. El test de soporte
  `drain_aplica_cada_bye_en_orden` manda `Bye(1)`, un `CallQuality` y `Bye(2)`, y verifica que
  `on_bye` recibe `[1, 2]` en ese orden y que el panel registró el evento de calidad.
- Alternativas descartadas:
  - Devolver el SSRC del último `Bye`: pierde los BYE anteriores y aplica los efectos al final
    del bucle (revisión del change).
  - Dejar el `match` en `VideoScreen`, que no se puede construir en un test.

### D5. Reloj de la llamada

`VideoScreen` gana `call_start: Instant`, que se fija en `new`, y `quality: QualityPanel`. En cada
frame calcula `now = call_start.elapsed()` una vez y lo pasa a `drain_engine_events`,
`show_header` y `show_detail`. `Instant` solo aparece en `VideoScreen`, que no se testea. Como
cada `VideoScreen` es de una sola llamada, el reloj y el panel arrancan de cero en cada una (R11).

### D6. Umbrales: validación y lectura de config

```
// src/client/call/quality.rs
QualityError::UmbralInvalido(&'static str)        // la clave o el campo; Display "Umbral invalido: <clave>"
impl QualityThresholds {
    pub fn validate(&self) -> Result<(), QualityError>
    pub fn from_config(config: &Config) -> Result<Self, QualityError>
    pub fn from_config_or_default(config: &Config) -> (Self, Option<QualityError>)
}
// src/config_loader.rs
impl Config {
    pub fn parse(contents: &str) -> Self                     // load = leer archivo + parse
    pub fn get_value(&self, key: &str) -> Option<&ConfigValue>
}
```

- `validate` revisa cada par `[buena, mala]`: los dos tienen que ser finitos, mayores o iguales
  a 0 y con buena ≤ mala. Además exige `hysteresis_reports ≥ 1` y `stale_after > 0`.
  - Buena == mala se acepta: no queda banda "Regular", pero los límites siguen bien definidos.
  - El campo que falla se nombra con su clave de config (por ejemplo,
    `"quality_loss_good_pct"`).
- `from_config` lee las 8 claves `quality_*` con `get_value`:
  - `None` toma la constante `QUALITY_*`.
  - `Some(Number(n))` toma `n`.
  - Cualquier otro valor (`Text`, como `abc` o `2.5`, o `Flag`) da `UmbralInvalido(clave)`.
  - Los porcentajes y los ms pasan con `f64::from`. La histéresis y los segundos pasan con
    `u32::try_from` / `u64::try_from`, y un negativo da `UmbralInvalido(clave)`.
  - Al final llama a `validate`.
- `from_config_or_default` devuelve `(umbrales, None)` si `from_config` da `Ok`, y
  `(QualityThresholds::default(), Some(e))` si da `Err(e)`. Es la regla "en ese caso se usan los
  de producción" del requisito "Umbrales desde configuración", testeable sin `GuiApp`.
- `GuiApp::new` llama a `from_config_or_default` una vez, loguea el error con
  `logger.error("[CONFIG] Umbrales de calidad inválidos ({e}); se usan los de producción")` si
  lo hay, guarda los umbrales, y `transition_to_video` se los pasa a `VideoScreen::new`. No se
  usa `unwrap` (regla 1).
- `Config::parse` mueve el bucle de `load` sin cambiar el comportamiento. `load` conserva su
  aviso por archivo faltante. `get_value` expone el `ConfigValue` sin cambiar los `get_*`
  existentes.
- Tests, todos sobre `Config::parse` con texto en el mismo test, sin `Config::load` ni
  `config/client.config`:
  - `calidad_3_10_umbrales_desde_config_con_valores_de_produccion_por_defecto` y
    `calidad_3_11_umbrales_invalidos_se_rechazan_y_se_usan_los_de_produccion`, en `quality.rs`.
    3.11 también cubre el NaN de `validate` (hallazgo 6).
  - El test de soporte `config_parse_lee_enteros_booleanos_y_texto`, en `config_loader.rs`, sin
    scenario.
  - El requisito "Umbrales de producción" y `calidad_1_12` no se tocan.

### D7. Tests headless de egui

```
fn render(panel: &mut QualityPanel, now: Duration) -> FullOutput  (+ textos(&FullOutput) -> Vec<String>)
//   let ctx = egui::Context::default();
//   dos pasadas de ctx.run(RawInput::default(), |ctx| {
//       CentralPanel::default().show(ctx, |ui| {
//           show_header(ui, panel, now);
//           draw_controls(ui, &ControlsState { is_muted: false, sctp_ready: false });
//       });
//       show_detail(ctx, panel, now);
//   }) — la primera es la pasada de dimensionado de las Window nuevas
//   textos(): galley.text() de cada Shape::Text en output.shapes (recorriendo Shape::Vec)
```

- Los tests revisan el nivel y el color en `view(now)`, que es puro, y los textos con
  `render(...)`. Así 3.1 y 3.4 cubren "el render no falla".
- Para 3.9 se buscan en los textos "Camara ON", "Camara OFF", "Mute",
  "⏳ Esperando conexión..." y "Finalizar llamada". Después se ubican los galleys del título, del
  indicador y de "Camara ON", y se comprueba que el indicador comparte fila con el título (sus
  rectángulos se solapan en y) y no con los controles.
- Para 3.7, el panel de una llamada con datos se descarta y uno nuevo, `QualityPanel::default()`
  (que es lo que hace `VideoScreen::new`), empieza en "Sin datos". Después se manda un evento
  por el `tx` de la llamada anterior y se vacía el canal nuevo con `drain_engine_events`: el
  panel nuevo sigue en "Sin datos".
- Para 3.8, se mandan 2 eventos por `tx1`, se suelta `rx1` y se comprueba que un tercer `send`
  da `Err` sin panic. Después, `drain_engine_events` sobre el canal nuevo deja el panel nuevo
  en "Sin datos".
- Ningún test usa `Instant::now`, sockets, cámara, `Config::load` ni `config/client.config`.

### D8. Dibujo de los controles fuera de `VideoScreen`

```
// src/client/ui/video_screen.rs
pub struct ControlsState { pub is_muted: bool, pub sctp_ready: bool }
pub enum ControlAction { CameraOn, CameraOff, ToggleMute, SendFile, EndCall }
pub fn draw_controls(ui: &mut egui::Ui, state: &ControlsState) -> Option<ControlAction>
```

- `draw_controls` dibuja la misma fila `ui.horizontal` que `show_controls` hoy:
  - Los mismos textos: "Camara ON", "Camara OFF", "Mute"/"Unmute", "📎 Enviar archivo" o
    "⏳ Esperando conexión..." y "Finalizar llamada".
  - El mismo `add_enabled_ui(sctp_ready)` y el mismo tooltip "Esperando que se complete el
    handshake DTLS...".
  - Devuelve la acción del botón pulsado, sin efectos.
- `VideoScreen::show_controls` queda como envoltorio: llama a `draw_controls` y, según la acción,
  ejecuta exactamente el código de hoy. Ese código es `start_camera` con su estado,
  `stop_camera` con su estado, el cambio de mute con `set_audio_mute` y su estado, el hilo con
  `rfd::FileDialog` y `send_file` con el estado "Seleccionando archivo...", y
  `close_requested = true`.
- Se elige porque es la única forma de comprobar en un render sin ventana que los controles
  siguen dibujados, ya que `VideoScreen` no se puede construir en un test. Los textos y lo que
  hace cada botón no cambian; solo cambia dónde se dibujan.

### D9. Granularidad de los requisitos existentes

Los requisitos "Cambio de nivel con histéresis" y "Sin datos por falta de reportes" de
`call-quality` dicen "el nivel de cada sentido". La implementación usa un `QualityTracker` por
sentido y por medio (D6 del Hito 2, D1 de este change), y el nivel del sentido es el peor de sus
dos medios. Para cada tracker, la histéresis y el "Sin datos" siguen exactamente esas reglas, así
que no hay cambio de comportamiento observable para un sentido con un solo medio activo. Por
decisión de la revisión del change, esos requisitos no se modifican en este delta.

### D10. Ajustes del code review

```
// src/client/ui/video_screen.rs
pub struct CallChannels { pub ui: UiReceivers, pub events: Receiver<EngineEvent>,
                          pub sctp_events: Receiver<SctpEvent> }
VideoScreen::new(peer_state, camera_controller, channels: CallChannels, engine, logger, thresholds)
```

- Con los umbrales, `VideoScreen::new` llegaba a 8 parámetros y `clippy::too_many_arguments`
  sumaba un aviso a la línea base. Se agrupan los tres receptores que devuelve
  `CallSession::new` para cada llamada; los umbrales siguen siendo un parámetro propio. No se
  usa `#[allow]`.
- El helper `frame` de D7 dibuja en el orden de `VideoScreen::update`: primero `show_detail` y
  después el `CentralPanel` con `show_header` y `draw_controls`.

## Risks / Trade-offs

- [En la primera pasada, egui dibuja una `Window` nueva invisible para medirla, y sus textos
  podrían no aparecer en `shapes`.] → `render` corre dos pasadas sobre el mismo `Context`. Si
  aun así faltan, se usa `Window::default_size` o se mira la segunda salida.
- [3.7 no ejercita `GuiApp` ni la vuelta a la lista de usuarios, porque necesitan cámara y
  sockets.] → El ciclo de vida queda garantizado por construcción: un `VideoScreen` y un canal
  nuevos por llamada (requisito "Entrega de eventos" de `rtcp-statistics`). La vuelta a la
  lista de usuarios se comprueba en la prueba manual del Hito 4.
- [Mover el dibujo de los controles (D8) toca el código que protege R12.] → Los textos se copian
  tal cual, los efectos quedan en el mismo orden dentro de `VideoScreen`, y `calidad_3_9` y la
  prueba manual del Hito 4 lo verifican.
- [Con una ventana del cliente muy chica, el detalle podría solaparse con los videos o con las
  ventanas de transferencias y ofertas.] → La altura máxima y el anclaje abajo lo alejan de los
  controles. El resto se acepta y se revisa en la prueba manual.
- [Un umbral inválido en `client.config` pasa desapercibido si solo queda en el log.] → Se loguea
  con `error`. Un usuario que edita la config lo ve en `logs/`.
- [Quitar `sr_stats` y `rr_stats` deja sin uso el detalle crudo (`cumulative_lost`,
  `highest_seq`), que puede servir para depurar.] → Sigue en el log del motor RTCP. La spec
  pide que no aparezca en pantalla (R10).
- [Correr `cargo valgrind test --lib` con egui headless puede ser lento.] → Los tests de render
  son pocos, de dos frames cada uno.

## Migration Plan

No hay migración de datos. `config/client.config` gana las 8 claves con los valores de
producción. Un `client.config` viejo sin esas claves funciona igual, porque cada clave toma el
valor por defecto.
