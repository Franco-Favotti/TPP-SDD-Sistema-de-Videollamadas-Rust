# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Qué es

RoomRTC: videollamadas 1 a 1 en Rust 2021 con WebRTC implementado a mano (SDP, ICE/STUN,
DTLS, SRTP, RTP/RTCP, SCTP) y un servidor de señalización TCP+TLS. Feature en curso:
indicador de calidad de la llamada, en la rama `feat/indicador_calidad`.

- `src/server/`: servidor de señalización (binario `servidor`, `src/main_servidor.rs`).
  Protocolo binario en `protocol.rs`; usuarios en CSV (`storage.rs`).
- `src/client/`: cliente (binario `cliente`, `src/main.rs`). `call/` tiene `CallSession` y
  `RtcEngine`, que arman el pipeline de threads (`thread.rs`, `threads/`); además están
  `ice/`, `crypto/` (DTLS/SRTP), `packets/` (RTP) y `sctp_*` (data channels).
- RTCP: paquetes SR/RR/PLI/BYE en `src/client/rtcp/`. Se envían en `rtcp_sender_thread` y
  se procesan en `rtcp_handler_thread` (`src/client/thread.rs`), que avisa a la UI con
  `EngineEvent`.
- UI (eframe/egui): `src/client/interfaz.rs` (máquina de pantallas) y `src/client/ui/`
  (pantallas; la de llamada es `video_screen.rs`).

## Comandos

Se corren desde la raíz del repo. La toolchain la fija `rust-toolchain.toml` (1.97.0).
En un checkout limpio, hacé `mkdir -p logs` antes de testear: `Logger::new` tiene una
carrera al crear `logs/`.

```bash
cargo build
cargo test
cargo test calidad_
cargo fmt --all -- --check
cargo clippy --all-targets
cargo valgrind test --lib
cargo llvm-cov --lib --summary-only
```

La línea base es la de `docs/experimento/bitacora.md`: 107 tests y 2 avisos de clippy ya
existentes. Ningún cambio puede empeorarla.

## Reglas

Cada regla dice cómo se verifica.

1. **Sin `unwrap()` ni `expect()` fuera de tests.** Los errores se propagan con `Result`, y
   el error es un `enum` propio (el de `src/errors.rs` o uno del módulo, como
   `QualityError`), no `String` ni `Box<dyn Error>`.
   Verificación: `cargo clippy --lib --bins -- -D clippy::unwrap_used -D clippy::expect_used`
   termina con exit 0 (hoy pasa). Para lo tipado, en el diff no aparece ninguna
   `fn ... -> Result<_, String>` ni `Box<dyn Error>` nuevos.
2. **Todo dato que llega de la red o del otro peer se valida antes de usarse.** Eso
   incluye bytes de socket, campos de RTCP/RTP/STUN/SDP y valores informados por el par.
   El parser comprueba la longitud antes de indexar y devuelve `Err` (o descarta) ante
   datos truncados o fuera de rango, sin panic. Esos rangos son los de R5 de la spec: RTT
   negativo o mayor a 60 s, jitter mayor a 10 s, `report_count` mayor a los bloques
   presentes.
   Verificación: cada parser o validador nuevo tiene un test con entrada truncada y otro
   con valores fuera de rango que esperan `Err` o "sin evento" (ver 1.8 y 2.7).
3. **No se modifican `src/server/` (incluido `src/server/protocol.rs`) ni el formato de
   RTCP en el cable.**
   Verificación: `git diff --stat v0.1.0-baseline -- src/server/` sale vacío, los tests
   existentes de `src/client/rtcp/` pasan sin editarse y `calidad_2_8_*` (bytes idénticos
   a la línea base) pasa.
4. **Tests de la feature:** se llaman `calidad_<hito>_<n>_<descripcion>` (en minúsculas,
   con `_`, uno por criterio N.M de los tests de aceptación) y no usan red, cámara, tiempo
   real ni archivos de configuración. El reloj y los umbrales se pasan como parámetro.
   Verificación: `cargo test calidad_ -- --list` muestra solo nombres que coinciden con
   `calidad_[0-9]+_[0-9]+_[a-z0-9_]+`, uno por cada criterio. En el código de esos tests
   no aparece `UdpSocket`, `TcpStream`, `CameraController`, `nokhwa`, `thread::sleep`,
   `Instant::now`, `SystemTime::now` ni `Config::load`.
5. **Todo cambio de comportamiento pasa por OpenSpec** (`openspec/`, reglas en
   `openspec/config.yaml`). Antes de tocar `src/` tiene que existir un change en
   `openspec/changes/<change>/` con proposal, specs y tasks (`/opsx:propose`). La
   implementación sigue sus tasks (`/opsx:apply`) y se cierra con `/opsx:archive`. Lo que
   no está en el change no se implementa.
   Verificación: `openspec validate <change> --strict` pasa, y cada archivo de `src/`
   modificado en el diff corresponde a una task del change.

## Referencias

- @docs/feature/spec_indicador_calidad.md
- @docs/feature/test_aceptacion_calidad.md
