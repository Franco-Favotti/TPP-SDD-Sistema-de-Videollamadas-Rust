# Tasks

## 1. Tests de aceptación del Hito 1 (fase roja)

- [x] 1.1 Crear `.claude/fase-roja` para que el hook `Stop` saltee los tests `calidad_` mientras fallan; verificar con `git check-ignore -v .claude/fase-roja` que está ignorado
- [x] 1.2 Crear `src/client/call/quality.rs` con los tipos, constantes y firmas de design.md D1 (cuerpos provisorios que devuelven valores por defecto, para que los 14 tests fallen por aserción; las constantes de producción y `QualityThresholds::default()` quedan en 0 hasta la task 2.5; sin `unwrap`/`expect`) y registrarlo con `pub mod quality;` en `src/client/call/mod.rs`; verificar que `cargo build` termina con exit 0
- [x] 1.3 Agregar a `quality.rs` los tests `calidad_1_1` a `calidad_1_12`, con los nombres exactos de los escenarios de `specs/call-quality/spec.md`, umbrales explícitos y reloj `Duration`; verificar que compilan y que `cargo test calidad_1_` los muestra fallando
- [x] 1.4 Agregar en `src/client/rtcp/packet.rs` la firma de `interval_fraction_lost` con un cuerpo que devuelve 0 (valor por defecto, para que falle por aserción) y un `#[cfg(test)] mod` con `calidad_1_13_perdida_por_intervalo` y `calidad_1_14_duplicados_no_dan_overflow`, sin tocar `calc_fraction_lost` ni los tests comentados; verificar que los dos fallan
- [x] 1.5 Registrar la fase roja: `cargo test calidad_` lista 14 tests y los 14 fallan, y `cargo test -- --skip calidad_` da 107 pasan; guardar la salida en `docs/experimento/salidas/`

## 2. Implementación

- [x] 2.1 Implementar `loss_percent`, `jitter_ms` (con `ClockRateInvalido`) y `compact_rtt_ms` (D3); verificar que pasan `calidad_1_1`, `calidad_1_2` y `calidad_1_4`
- [x] 2.2 Implementar `QualitySample::new` con los rangos de R5 y `Display`/`std::error::Error` para `QualityError` (D3); verificar que pasa `calidad_1_8`
- [x] 2.3 Implementar `classify` y `QualityLevel::peor` (D4, D5); verificar que pasan `calidad_1_3`, `calidad_1_5`, `calidad_1_6` y `calidad_1_7`
- [x] 2.4 Implementar `QualityTracker` (`new`, `on_sample`, `level`, `reset`) según D6; verificar que pasan `calidad_1_9`, `calidad_1_10` y `calidad_1_11`
- [x] 2.5 Implementar `QualityThresholds::default()` con las constantes de producción; verificar que pasa `calidad_1_12`
- [x] 2.6 Implementar `interval_fraction_lost` en `u64` según D8; verificar que pasan `calidad_1_13` y `calidad_1_14`

## 3. Verificación del hito

- [x] 3.1 Borrar `.claude/fase-roja` y verificar que `cargo test` da 121 pasan (107 de la línea base + 14) y 0 fallan
- [x] 3.2 Verificar las reglas de `CLAUDE.md`: `cargo fmt --all -- --check` exit 0; `cargo clippy --all-targets` con los mismos 2 avisos de la línea base; `cargo clippy --lib --bins -- -D clippy::unwrap_used -D clippy::expect_used` exit 0; `cargo test calidad_ -- --list` con 14 nombres que coinciden con `calidad_[0-9]+_[0-9]+_[a-z0-9_]+`; en los tests nuevos no aparecen `UdpSocket`, `TcpStream`, `CameraController`, `nokhwa`, `thread::sleep`, `Instant::now`, `SystemTime::now` ni `Config::load`
- [x] 3.3 Verificar el alcance: `git diff --stat v0.1.0-baseline -- src/server/` vacío; los archivos de `src/` modificados son solo `src/client/call/quality.rs`, `src/client/call/mod.rs` y `src/client/rtcp/packet.rs`; los tests existentes de `src/client/rtcp/` pasan sin editarse
- [x] 3.4 Verificar que `cargo valgrind test --lib` termina sin errores ni fugas y que `openspec validate call-quality-model --strict` pasa

## 4. Correcciones del code review

- [x] 4.1 Crear `.claude/fase-roja`; agregar a `calidad_1_4`, `calidad_1_8` y `calidad_1_11` los casos nuevos de `specs/call-quality/spec.md`; verificar que `cargo test calidad_1_` muestra fallando 1.4, 1.8 y 1.11 y guardar la salida en `docs/experimento/salidas/`
- [x] 4.2 Corregir `compact_rtt_ms` según D3 (tolerancia de 1 ms y criterio entre negativo y enorme); verificar que pasan `calidad_1_4` y `calidad_1_8`
- [x] 4.3 Corregir `QualityTracker::on_sample` con `max(last_report, now)` según D6; verificar que pasa `calidad_1_11`
- [x] 4.4 En `interval_fraction_lost`, mantener `min(255)` y comentar por qué (D8); mover el `#[derive]` de `QualityTracker` debajo de su comentario de documentación
- [x] 4.5 Borrar `.claude/fase-roja`; verificar que `cargo test` da 121 pasan y 0 fallan, y repetir las verificaciones de 3.2 a 3.4

## Workflow follow-up

- Correr la skill `roomrtc-verify` y `/opsx:verify` (sin CRITICAL) antes del PR.
- Abrir el PR del Hito 1 hacia `feat/indicador_calidad` y revisar el análisis de SonarQube Cloud
  (sin bugs ni vulnerabilidades nuevas).
- Registrar el hito en la bitácora (incluida la fila del Hito 1 en "Costo por hito").
- Archivar el change con `/opsx:archive` cuando el hito esté aprobado.
