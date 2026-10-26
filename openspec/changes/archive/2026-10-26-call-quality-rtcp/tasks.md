# Tasks

## 1. Tests de aceptación del Hito 2 (fase roja)

- [x] 1.1 Crear `.claude/fase-roja` para que el hook `Stop` saltee los tests `calidad_` mientras fallan; verificar con `git check-ignore -v .claude/fase-roja` que está ignorado
- [x] 1.2 Andamiaje sin cambio de comportamiento, para que los tests compilen: `RemoteRtcpStats::new` (con `expected_prior`, `received_prior` y `last_sr_at: Duration`) y `PeerInfo::new` según design.md D3, reemplazando los literales de `video_threads.rs`, `audio_threads.rs`, `set_peer_ssrc`, `add_peer` e `insert_dummy_peer`; `compute_dlsr(stats, now: Duration)` y `build_reception_reports(&mut PeerInfo, now: Duration)`, todavía con `calc_fraction_lost`; `LocalSsrcs`, `RtcpContext`, `RtcpOutcome` y `process_rtcp` (D1) con la lógica actual de `rtcp_handler_thread` movida tal cual, salvo `last_seen` (lo hace el hilo vía `bye_peer`) y el reloj (`ctx.now`); `reception_report` (D6) que devuelve los bloques y ningún evento; `QualityDirection`, `CallQualityEvent` y `EngineEvent::CallQuality` (D6), sin emitirlo, con la rama vacía en `VideoScreen::process_engine_events`. Sin `unwrap`/`expect`. Verificar que `cargo test` da 121 pasan y 0 fallan
- [x] 1.3 Agregar en el módulo de tests de `src/client/thread.rs` el fixture de D7 (bob con `PeerInfo::new`, SSRC locales 1111 y 1112, sin `Instant::now` ni sockets) y los tests `calidad_2_1`, `calidad_2_2`, `calidad_2_3`, `calidad_2_5`, `calidad_2_6`, `calidad_2_7` y `calidad_2_9`, con los nombres exactos de los escenarios de `specs/`
- [x] 1.4 Agregar `calidad_2_4` en el módulo de tests de `src/client/rtcp/packet.rs`, y `calidad_2_8` con los bytes literales de los RR y SR de los tests existentes de `rr.rs` y `sr.rs`, obtenidos serializándolos en un `git worktree` temporal sobre `v0.1.0-baseline` (sin editar esos tests ni el árbol de trabajo; borrar el worktree al terminar y verificar con `git worktree list` que solo queda el principal)
- [x] 1.5 Registrar la fase roja: `cargo test calidad_2_` lista 9 tests; fallan 2.1, 2.2, 2.3, 2.4, 2.5, 2.7 y 2.9, y pasan 2.6 y 2.8 por ser regresiones; `cargo test -- --skip calidad_` da 107 pasan y `cargo test calidad_1_` da 14 pasan (121 en total sin los `calidad_2_`). Guardar la salida en `docs/experimento/salidas/`

## 2. Implementación

- [x] 2.1 Rama Sr de `process_rtcp` según D5: solo actualiza `last_sr_ntp` y `last_sr_at` si la entrada existe y no crea entradas; jitter con `quality::jitter_ms`. Rama Rr: no toca `remote_stats`, descarta el RR si `report_count != reports.len()`, ignora los bloques que no son sobre `ctx.local` y convierte el jitter con el reloj del SSRC local. Verificar que pasan `calidad_2_3` y `calidad_2_7`
- [x] 2.2 Emitir `EngineEvent::CallQuality` de sentido envío por cada bloque válido de la rama Rr, con `QualitySample::new(loss_percent, jitter_ms, compact_rtt_ms)` y sin evento si da `Err` (D6). Verificar que pasan `calidad_2_1`, `calidad_2_2` y `calidad_2_9`
- [x] 2.3 Calcular `fraction_lost` por intervalo en `build_reception_reports` con `interval_fraction_lost`, guardando `expected_prior` y `received_prior`, y eliminar `calc_fraction_lost` (D4). Verificar que pasa `calidad_2_4`
- [x] 2.4 Emitir en `reception_report` un `CallQuality` de sentido recepción por bloque, con el `clock_rate` de la entrada y RTT `None` (D6). Verificar que pasa `calidad_2_5`
- [x] 2.5 Conectar los hilos (D1, D2, D4): `RtcEngine` crea `call_start` y se lo pasa a los dos hilos RTCP, junto con `LocalSsrcs` al handler y `event_tx` al sender; `rtcp_handler_thread` arma `RtcpContext` (`call_start.elapsed()`, `(now_ntp() >> 16) as u32`), llama a `process_rtcp` dentro del lock, actualiza `last_seen` del `bye_peer`, envía los eventos fuera del lock y hace el `store` del PLI; `rtcp_sender_thread` llama a `reception_report` dentro del lock sobre los peers activos y envía RR, SR y eventos fuera del lock. Borrar `rtp_handler_thread` (`thread.rs`). Verificar que `cargo build` termina con exit 0 y que `cargo test calidad_2_` da 9 pasan

## 3. Verificación del hito

- [x] 3.1 Borrar `.claude/fase-roja` y verificar que `cargo test` da 130 pasan (121 + 9) y 0 fallan. Nota: después del `/opsx:verify` se sumaron 6 tests comunes (sin prefijo `calidad_`) para los escenarios de la línea base de los MODIFIED; la cuenta final es 136 pasan y 0 fallan
- [x] 3.2 Verificar las reglas de `CLAUDE.md`: `cargo fmt --all -- --check` exit 0; `cargo clippy --all-targets` con los mismos 2 avisos de la línea base; `cargo clippy --lib --bins -- -D clippy::unwrap_used -D clippy::expect_used` exit 0; en el diff no hay `-> Result<_, String>` ni `Box<dyn Error>` nuevos; `cargo test calidad_ -- --list` con 23 nombres que coinciden con `calidad_[0-9]+_[0-9]+_[a-z0-9_]+`; en los tests nuevos no aparecen `UdpSocket`, `TcpStream`, `CameraController`, `nokhwa`, `thread::sleep`, `Instant::now`, `SystemTime::now` ni `Config::load`
- [x] 3.3 Verificar el alcance: `git diff --stat v0.1.0-baseline -- src/server/` vacío; los archivos de `src/` modificados son solo los de "Impact" en `proposal.md`; los tests existentes de `src/client/rtcp/` pasan sin editarse
- [x] 3.4 Verificar que `cargo valgrind test --lib` termina sin errores ni fugas y que `openspec validate call-quality-rtcp --strict` pasa
- [x] 3.5 Al archivar: en `openspec/specs/rtcp-statistics/spec.md`, marcar como "corregida en call-quality-rtcp" (sin borrar su texto) las Observaciones A, B y C y, en "Otras observaciones", la de `compute_dlsr` con DLSR distinto de 0 sin SR previo (la corrige la task 4.5); verificar con `grep -c "corregida en call-quality-rtcp"` que da 4 y que `openspec validate --specs --strict` pasa

## 4. Revisión del code review

- [x] 4.1 Tests que reproducen los hallazgos 1 y 2 (fase roja): en `calidad_2_5`, una segunda llamada a `reception_report` sin RTP nuevo de bob devuelve el bloque de 2222 y ningún `CallQuality`; en el módulo de tests de `packet.rs`, `dlsr_cero_sin_sr_previo` (escenario "DLSR 0 sin SR previo": `last_sr_ntp` 0, bloque armado a los 30 s, `lsr` y `dlsr` 0). Verificar que los dos fallan
- [x] 4.2 Test del hallazgo 4 (riesgo documentado): `sdes_tipico_no_emite_calidad` en `thread.rs`, con los bytes de un SDES (tipo 202) de un chunk con un CNAME parseados con `RrPacket::from_bytes` y procesados con `process_rtcp`; no emite eventos. Pasa desde el principio y así se registra
- [x] 4.3 Registrar la fase roja de 4.1 y 4.2 en `docs/experimento/salidas/`
- [x] 4.4 Hallazgo 1: `reception_report` emite `CallQuality` solo para las entradas con `packets_received != received_prior` antes de armar los bloques (D6). Verificar que pasa `calidad_2_5`
- [x] 4.5 Hallazgo 2: `compute_dlsr` devuelve 0 si `last_sr_ntp` es 0 (D2). Verificar que pasa `dlsr_cero_sin_sr_previo` y siguen pasando `dlsr_de_1_5_s_desde_last_sr_at` y `calidad_2_8`
- [x] 4.6 Hallazgo 5: mover la búsqueda por dirección a `find_peer_by_addr_mut` en `peer.rs`, que usan `PeerState::get_peer_by_addr_mut` y `process_rtcp`; borrar `peer_by_addr_mut` de `thread.rs` (D1)
- [x] 4.7 Hallazgo 6: loguear "SR recibido" desde el paquete en el `match` previo al lock de `rtcp_handler_thread`, y sacar el log que se arma desde los eventos (D1)
- [x] 4.8 Verificar: `cargo test` da 138 pasan (136 + 2) y 0 fallan; `cargo fmt --all -- --check` exit 0; `cargo clippy --all-targets` con los 2 avisos de la línea base; `cargo clippy --lib --bins -- -D clippy::unwrap_used -D clippy::expect_used` exit 0; `openspec validate call-quality-rtcp --strict` pasa

## Workflow follow-up

- Correr la skill `roomrtc-verify` y `/opsx:verify` (sin CRITICAL) antes del PR.
- Abrir el PR del Hito 2 hacia `feat/indicador_calidad` y revisar el análisis de SonarQube Cloud
  (sin bugs ni vulnerabilidades nuevas, cobertura del código nuevo ≥ 80 %).
- Registrar el hito en la bitácora (incluida la fila del Hito 2 en "Costo por hito").
- Archivar el change con `/opsx:archive` cuando el hito esté aprobado.
