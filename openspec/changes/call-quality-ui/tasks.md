# Tasks

## 1. Tests de aceptación del Hito 3 (fase roja)

- [x] 1.1 Crear `.claude/fase-roja` para que el hook `Stop` saltee los tests `calidad_` mientras fallan, y verificar con `git check-ignore -v .claude/fase-roja` que está ignorado.
- [x] 1.2 Andamiaje sin cambio de comportamiento, para que los tests compilen:
  - Módulo `src/client/ui/quality_panel.rs`, registrado en `src/client/ui/mod.rs`, con los tipos y firmas de design.md D1 a D4: `QualityPanel` con `Default`, `QualityView`, `DetailRow`, `show_header`, `show_detail` y `drain_engine_events` con `on_bye`. Los cuerpos son mínimos: `level` y `view` devuelven "Sin datos", `on_event` no hace nada, las funciones de dibujo no dibujan nada y `drain_engine_events` no vacía el canal.
  - En `video_screen.rs`, `ControlsState`, `ControlAction` y un `draw_controls` (D8) que todavía no dibuja nada.
  - En `quality.rs`, `QualityError::UmbralInvalido` con su `Display`, y `validate`, `from_config` y `from_config_or_default` (D6), que devuelven `Ok`, `Ok(Default)` y `(Default, None)` sin leer ni validar.
  - `Config::parse` (D6), con el cuerpo de `load` movido tal cual y `load` delegando en él, y `Config::get_value`.
  - `VideoScreen` no cambia todavía. Nada de `unwrap` ni `expect`.
  - Verificar que `cargo test` da 138 pasan y 0 fallan.
- [x] 1.3 Agregar en el módulo de tests de `quality_panel.rs`:
  - Los helpers de D7: `render` headless con dos pasadas (`show_header`, `draw_controls` y `show_detail`) y `textos`. También fábricas de `CallQualityEvent` con `QualitySample::new`, sin `Instant::now`, sockets, cámara, `Config::load` ni `config/client.config`.
  - Los tests `calidad_3_1` a `calidad_3_9`, con los nombres exactos de los escenarios de `specs/call-quality/spec.md`.
  - El test de soporte `drain_aplica_cada_bye_en_orden` (D4).
- [x] 1.4 Agregar `calidad_3_10_umbrales_desde_config_con_valores_de_produccion_por_defecto` y `calidad_3_11_umbrales_invalidos_se_rechazan_y_se_usan_los_de_produccion` en el módulo de tests de `quality.rs`, armados con `Config::parse` sobre texto. Agregar el test de soporte `config_parse_lee_enteros_booleanos_y_texto` en `config_loader.rs` (D6).
- [x] 1.5 Registrar la fase roja:
  - `cargo test calidad_3_` lista 11 tests. Anotar cuáles fallan y explicar por qué pasa cada uno de los que pasan (por ejemplo, regresiones o "Sin datos" por defecto).
  - `config_parse_*` pasa, porque `parse` ya es el código de `load`. `drain_aplica_cada_bye_en_orden` falla.
  - `cargo test -- --skip calidad_3_ --skip config_parse_ --skip drain_aplica_` da 138 pasan.
  - Guardar la salida en `docs/experimento/salidas/`.

## 2. Implementación

- [x] 2.1 Hallazgo 6: implementar `QualityThresholds::validate` según D6 (pares finitos y ≥ 0 con buena ≤ mala, `hysteresis_reports` ≥ 1 y `stale_after` > 0, nombrando la clave que falla).
- [x] 2.2 Implementar `from_config` y `from_config_or_default` con `Config::get_value`: ausente toma `QUALITY_*`, `Number` toma su valor y cualquier otro tipo da `UmbralInvalido(clave)`. Usar `u32::try_from` / `u64::try_from` para los enteros sin signo y llamar a `validate` al final (D6). Verificar que pasan `calidad_3_10`, `calidad_3_11`, `config_parse_*` y `calidad_1_12`, este último sin editar.
- [x] 2.3 Implementar el estado de `QualityPanel`: `slot_index`, `on_event` (tracker y última muestra), `level` (combinado con `peor()`), `toggle_detail` y `detail_open` (D1). Verificar que pasan `calidad_3_2` y `calidad_3_5`.
- [x] 2.4 Implementar `view` con `level_label`, `level_color`, `format_loss` (coma decimal), `format_jitter` y `format_rtt` ("RTT —"), y filas con `values: None` en "Sin datos" (D2). Verificar con los asserts sobre `view` de `calidad_3_1`, `calidad_3_3` y `calidad_3_4`.
- [x] 2.5 Implementar el dibujo (D3):
  - `show_header`: el título y, a la derecha, el indicador con color y texto, que al pulsarlo llama a `toggle_detail`.
  - `show_detail`: `Window` "Calidad de la llamada" anclada en `LEFT_BOTTOM [10, -10]`, sin redimensionar ni colapsar, con `max_height(DETAIL_MAX_HEIGHT)` y una fila por `DetailRow`.
  - Verificar que pasan `calidad_3_1`, `calidad_3_3` y `calidad_3_4`.
- [x] 2.6 Implementar `drain_engine_events`: vacía el canal y trata cada evento en el momento: `Bye` llama a `on_bye(ssrc)`, `CallQuality` llama a `on_event` y `RtcpStats` se descarta (D4). Verificar que pasan `calidad_3_6`, `calidad_3_7`, `calidad_3_8` y `drain_aplica_cada_bye_en_orden`.
- [x] 2.7 Implementar `draw_controls` copiando tal cual los textos, el `add_enabled_ui(sctp_ready)` y el tooltip de `show_controls`. `VideoScreen::show_controls` queda como envoltorio que ejecuta, por cada `ControlAction`, el mismo código de hoy (D8).
  - Verificar que pasa `calidad_3_9`.
  - Verificar con `git diff` que los literales de los botones, el tooltip, los mensajes de estado y las llamadas (`start_camera`, `stop_camera`, `set_audio_mute`, `rfd::FileDialog`, `send_file`, `close_requested`) son los mismos que en la línea base.
- [x] 2.8 Integrar en `VideoScreen` (D3, D4, D5):
  - Campos `quality` y `call_start`, y `VideoScreen::new` recibe `QualityThresholds`.
  - `process_engine_events` llama a `drain_engine_events` con un `on_bye` que tiene el log, el estado, `close_requested`, `stop_camera` y `request_repaint` de hoy.
  - `update` usa `show_header` en lugar del heading y `show_detail` en lugar de `show_stats`.
  - Se borran `sr_stats`, `rr_stats` y `show_stats`.
  - Verificar que `cargo build` termina con exit 0, que en `video_screen.rs` no queda ningún `fraction_lost`, `highest_seq` ni "Estadísticas de Red", y que el texto del log y el estado del BYE no cambian respecto de la línea base.
- [x] 2.9 Integrar los umbrales en `GuiApp` (`src/client/interfaz.rs`):
  - `GuiApp::new` llama a `QualityThresholds::from_config_or_default(&config)` y, si hay error, lo loguea con `logger.error`.
  - `transition_to_video` se los pasa a `VideoScreen::new`.
  - Agregar a `config/client.config` las 8 claves con los valores de producción.
  - Verificar que `cargo build` termina con exit 0 y que `cargo clippy --lib --bins -- -D clippy::unwrap_used -D clippy::expect_used` termina con exit 0.

## 3. Verificación del hito

- [x] 3.1 Borrar `.claude/fase-roja` y verificar que `cargo test` da 151 pasan y 0 fallan: los 138 de antes, 11 `calidad_3_` y 2 de soporte (`config_parse_lee_enteros_booleanos_y_texto` y `drain_aplica_cada_bye_en_orden`).
- [x] 3.2 Verificar las reglas de `CLAUDE.md`:
  - `cargo fmt --all -- --check` termina con exit 0.
  - `cargo clippy --all-targets` muestra solo los 2 avisos de la línea base.
  - En el diff no hay `-> Result<_, String>` ni `Box<dyn Error>` nuevos.
  - `cargo test calidad_ -- --list` da 34 nombres (14 + 9 + 11) que coinciden con `calidad_[0-9]+_[0-9]+_[a-z0-9_]+`.
  - En los tests nuevos no aparecen `UdpSocket`, `TcpStream`, `CameraController`, `nokhwa`, `thread::sleep`, `Instant::now`, `SystemTime::now`, `Config::load` ni `client.config`.
- [x] 3.3 Verificar el alcance:
  - `git diff --stat v0.1.0-baseline -- src/server/` sale vacío.
  - Los archivos de `src/` modificados son solo los de "Impact" en `proposal.md`.
  - `src/client/rtcp/` y `src/client/thread.rs` no tienen cambios en el diff de la rama.
  - `calidad_1_12` no cambió (`git diff` sobre su cuerpo vacío).
- [x] 3.4 Verificar que `cargo valgrind test --lib` termina sin errores ni fugas y que `openspec validate call-quality-ui --strict` pasa.

## 4. Cobertura del código nuevo (warning 1 del `/opsx:verify`)

- [ ] 4.1 Agregar tests de soporte, sin el prefijo `calidad_`, para las líneas nuevas que se pueden testear.
  - En `quality_panel.rs`:
    - `panel_combina_los_cuatro_slots_y_ubica_cada_fila`: un evento en cada slot (salvo recepción de audio), con niveles "Buena", "Regular" y "Mala". Verifica el nivel combinado y el título, nivel, color y valores de cada fila (R1, D6).
    - `drain_descarta_rtcp_stats`.
    - `draw_controls_con_sctp_listo_y_muteado`: muestra "Unmute" y "📎 Enviar archivo".
    - `draw_controls_devuelve_el_boton_pulsado` y `clic_en_el_indicador_abre_y_cierra_el_detalle`, con clics simulados por eventos de puntero en `RawInput`.
  - En `quality.rs`:
    - `validate_rechaza_umbral_mala_no_finito`.
    - `from_config_rechaza_histeresis_y_tiempo_sin_datos_negativos`.
  - En `config_loader.rs`:
    - `config_load_lee_el_archivo_y_tolera_que_falte`, sobre un archivo temporal en `std::env::temp_dir()`. Es un test de soporte, así que la regla 4 no le aplica.
  - Los envoltorios de `VideoScreen` y `GuiApp` siguen sin cubrir, porque no se pueden construir en un test.
  - Verificar que `cargo test` da 159 pasan (151 + 8) y que la cobertura de las líneas nuevas, cruzando el lcov de `cargo llvm-cov` con el diff desde `62a4f95`, supera el 80 %.

## 5. Hallazgos del code review

- [x] 5.1 Hallazgo 1: agrupar los canales de la llamada (`UiReceivers`, `event_rx` y `sctp_event_rx`) en un struct `CallChannels` de `video_screen.rs`, que recibe `VideoScreen::new` (D10), para que `clippy::too_many_arguments` deje de avisar. Sin `#[allow]`. Verificar que `cargo clippy --all-targets` muestra solo los 2 avisos de la línea base.
- [x] 5.2 Hallazgo 2: `panel_combina_los_cuatro_slots_y_ubica_cada_fila` deja vacío el slot de recepción de audio, como dice la task 4.1, y verifica que ese slot no cuenta para el nivel combinado y que su fila está en "Sin datos" y sin valores.
- [x] 5.3 Hallazgo 3: separar `from_config_rechaza_histeresis_y_tiempo_sin_datos_negativos` en ese test (solo los negativos) y `from_config_rechaza_umbral_no_numerico` (el booleano en `quality_rtt_good_ms`).
- [x] 5.4 Hallazgo 4: `show_header` usa `panel.level(now)` con `level_label` y `level_color` en lugar de armar la vista completa.
- [x] 5.5 Hallazgo 5: el helper `frame` de los tests dibuja en el mismo orden que `VideoScreen::update`: primero `show_detail` y después la cabecera y los controles (D10). Si eso rompe `clic_en_el_indicador_abre_y_cierra_el_detalle`, consultar antes de cambiar el test.
- [x] 5.6 Hallazgo 7: helper `controles(muted, sctp)` en los tests de `quality_panel.rs` en lugar de armar `ControlsState` a mano.
- [x] 5.7 Hallazgo 6, sin cambio de código: anotar en design.md D4 por qué `RtcpStats` sigue en el canal.
- [x] 5.8 Verificar con la skill `roomrtc-verify`: `cargo test` da 160 pasan (159 + el test separado en 5.3) y clippy muestra exactamente los 2 avisos de la línea base.

## Workflow follow-up

- Correr la skill `roomrtc-verify` y `/opsx:verify` (sin CRITICAL) antes del PR.
- Prueba manual del Hito 4 (lista de `docs/feature/test_aceptacion_calidad.md`):
  - Al terminar la llamada por "Finalizar llamada" o por BYE, la app vuelve a la lista de usuarios.
  - El detalle, anclado abajo a la izquierda, sin redimensionar y con altura máxima, no llega a la fila de controles, ni siquiera al achicar la ventana del cliente.
  - Los controles funcionan como antes.
- `/opsx:archive call-quality-ui`. El requisito "Ventana de estadísticas de red" sale de `openspec/specs/rtcp-statistics/spec.md`.
