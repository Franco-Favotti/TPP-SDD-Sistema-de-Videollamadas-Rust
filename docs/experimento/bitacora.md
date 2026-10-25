# Bitácora del experimento SDD: RoomRTC

## Entradas

(una entrada por paso, con este formato)
### AAAA-MM-DD · Paso N · Título
- Pedido: qué se quería lograr, en una o dos frases.
- Prompt o spec: el prompt exacto, en un bloque de código. Si es una spec de
  OpenSpec, la ruta (openspec/changes/<change>/) y un resumen de sus requisitos.
- Resultado: qué hizo Claude y qué quedó (archivos, tests, salida resumida).
- Intervenciones: correcciones, frenos, permisos negados, bloqueos de hooks.
- Commit / PR: hash corto y link.

### 2026-10-20 · Paso 1 · Copia del repo sin fork
- Pedido: copiar el repo original de la cátedra a un repo propio que no sea fork,
  manteniendo el original como `upstream` de solo lectura y marcando el punto de partida.
- Prompt o spec: paso hecho a mano, sin prompt. Comandos que corrió el usuario
  (copiados tal como los pasó; las URL y el dueño del repo están reemplazados):
  ```
  gh repo create <oculto>/TPP-SDD-Sistema-de-Videollamadas-Rust --private
  git clone --bare https://github.com/taller-1-fiuba-rust/25C2-bogosoft.git roomrtc-bare
  git push --all  <url del repo nuevo>
  git push --tags <url del repo nuevo>
  git clone <url del repo nuevo>
  git remote add upstream https://github.com/taller-1-fiuba-rust/25C2-bogosoft.git
  git remote set-url --push upstream NO_PUSH
  git tag v0-original && git push origin v0-original
  ```
- Resultado: estado confirmado con git y la API de GitHub el 2026-10-25:
  - `gh api repos/Franco-Favotti/TPP-SDD-Sistema-de-Videollamadas-Rust`:
    `"fork":false`, `"parent":null`, `"visibility":"private"`,
    `"created_at":"2026-10-20T23:37:05Z"`.
  - `git remote -v`:
    ```
    origin	git@github.com:Franco-Favotti/TPP-SDD-Sistema-de-Videollamadas-Rust.git (fetch)
    origin	git@github.com:Franco-Favotti/TPP-SDD-Sistema-de-Videollamadas-Rust.git (push)
    upstream	https://github.com/taller-1-fiuba-rust/25C2-bogosoft.git (fetch)
    upstream	NO_PUSH (push)
    ```
  - `git tag`: `Release` (d829599, vino del original con `push --tags`) y
    `v0-original` (9526e6f). Los dos están en `origin` (`git ls-remote --tags origin`).
  - `git log --oneline -3`:
    ```
    9526e6f Merge pull request #17 from taller-1-fiuba-rust/SCTP-handshake
    ed1d431 Merge branch 'main' into SCTP-handshake
    f4fa48f fix: audio que volio, y target and feautre del clippy
    ```
  - Reflog: `clone: from github.com:Franco-Favotti/TPP-SDD-Sistema-de-Videollamadas-Rust.git`
    el 2026-10-24 12:56:54 -0300. El tag `v0-original` se creó localmente el
    2026-10-24 a las 15:41:22.
- Intervenciones: ninguna (paso manual).
- Commit / PR: 9526e6f (tag `v0-original`), sin PR.

### 2026-10-24 · Paso 2.1 · Rama feat/indicador_calidad y docs/setup/entorno.md
- Pedido: crear la rama de trabajo del experimento y el documento con los
  requisitos y la verificación del entorno de desarrollo.
- Prompt o spec: paso hecho a mano, sin prompt; los comandos usados quedan
  pendientes. Contenido original de `docs/setup/entorno.md`, tal como lo leyó
  Claude el 2026-10-24 a las 16:00:07 (sesión 4c49173b):
  ```
  # Entorno de desarrollo de RoomRTC

  ## Requisitos
  - R1: paquetes del sistema: build-essential pkg-config cmake libvpx-dev libasound2-dev
    libssl-dev libudev-dev libopus-dev valgrind iproute2 jq  (requiere sudo: lo instala una persona)
  - R2: Rust 1.97.0 con clippy, rustfmt y llvm-tools-preview
  - R3: cargo-llvm-cov, cargo-valgrind y cargo-sonar-scanner
  - R4: Node.js 20.19 o superior (instalado con nvm)
  - R5: OpenSpec (@fission-ai/openspec)

  ## Verificación (todas deben mostrar versión o pasar)
  - cargo --version ; rustup component list --installed --toolchain 1.97.0
  - cargo llvm-cov --version ; cargo valgrind --version ; cargo sonar-scanner --version
  - node --version (>= 20.19) ; openspec --version
  - cargo build en el repo termina sin errores
  ```
- Resultado:
  - Rama: `.git/logs/refs/heads/feat/indicador_calidad` →
    `branch: Created from HEAD` el 2026-10-24 a las 15:47:30, desde `main`
    (9526e6f); el reflog de HEAD registra `checkout: moving from main to
    feat/indicador_calidad`. La rama no tiene commits propios y no está en
    `origin` (`git ls-remote --heads origin feat/indicador_calidad` vacío).
  - `entorno.md`: ninguna sesión de Claude Code lo creó (solo lo leen o editan),
    así que se creó a mano. La carpeta `docs/setup/` se creó el 2026-10-24 a
    las 15:48:35, y el archivo ya existía a las 16:00:07. No hay fecha exacta
    de creación del archivo, porque las ediciones posteriores lo reemplazaron.
- Intervenciones: ninguna (paso manual).
- Commit / PR: pendiente (`docs/setup/` sin seguimiento, rama sin publicar).

### 2026-10-24 · Paso 2.2 · Verificación del entorno en Modo Plan
- Pedido: revisar qué requisitos de `docs/setup/entorno.md` ya estaban cumplidos,
  solo con comandos de verificación y sin instalar nada.
- Prompt o spec: el mismo prompt, enviado 4 veces en la sesión 4c49173b
  (15:59 a 16:59) y una vez más en la sesión 0f122745 (17:12):
  ```
  Leé docs/setup/entorno.md y revisá qué requisitos ya están cumplidos en esta
  máquina, usando solo comandos de verificación, sin instalar nada. Mostrame una
  tabla requisito / estado / evidencia.
  ```
- Resultado (sesión 0f122745): R1 con 8 de 11 paquetes `ii`; `valgrind` en estado
  `un`, y `libudev-dev` y `libopus-dev` no encontrados. R2 solo con `stable`
  (cargo/rustc 1.89.0) y sin `llvm-tools-preview`. R3: los tres subcomandos
  daban `error: no such command`. R4 ✅ (`node --version` → v22.23.2, default
  de nvm). R5 ❌ (OpenSpec no instalado). `cargo build` no se corrió, porque
  genera archivos en `target/` y puede descargar crates. Claude propuso los
  pasos de instalación (apt con sudo, rustup, cargo install, npm).
- Intervenciones: en la sesión 4c49173b el usuario interrumpió dos veces y
  rechazó una llamada a `rustup` (`ls -a; cat rust-toolchain*; ...; rustup
  toolchain list`). La sesión terminó sin respuesta final y el pedido se
  rehízo en la sesión 0f122745. Las dos sesiones trabajaron en Modo Plan.
- Commit / PR: pendiente (sin commit).

### 2026-10-24 · Paso 2.3 · Instalación de lo faltante
- Pedido: instalar lo que faltaba sin sudo (Rust 1.97.0, plugins de cargo y
  OpenSpec), después de que el usuario instalara a mano los paquetes de apt,
  y volver a correr toda la verificación.
- Prompt o spec:
  ```
  Ya corrí yo el apt-get de valgrind, libudev-dev y libopus-dev.
  Sí, hacé los pasos 2 a 4, de a uno:
  - Antes de cada comando cargá el entorno: source "$HOME/.cargo/env" y
    source "$HOME/.nvm/nvm.sh".
  - Instalá OpenSpec con la versión de Node que está por defecto en nvm.
  - Al final corré toda la sección Verificación de docs/setup/entorno.md,
    incluido cargo build, y mostrame una tabla requisito / estado / evidencia
    con la salida real de cada comando. Si algo falla, mostrame el error y no
    sigas con el siguiente paso.
  ```
- Resultado (sesión 0f122745):
  - `rustup toolchain install 1.97.0 -c clippy,rustfmt,llvm-tools-preview` →
    `1.97.0-x86_64-unknown-linux-gnu installed - rustc 1.97.0 (2d8144b78 2026-07-07)`.
  - `cargo +1.97.0 install cargo-llvm-cov cargo-valgrind cargo-sonar-scanner` →
    cargo-llvm-cov v0.9.1, cargo-valgrind v2.4.1, cargo-sonar-scanner v1.0.0.
  - `npm i -g @fission-ai/openspec`, con Node v22.23.2 (default de nvm) →
    `openspec --version` 1.15.0.
  - R1: `valgrind ii 1:3.22.0-0ubuntu3`, `libudev-dev ii 255.4-1ubuntu8.18`,
    `libopus-dev ii 1.4-1build1`.
  - `cargo build`: `Finished 'dev' profile [unoptimized + debuginfo] target(s) in 2m 35s`,
    exit 0, pero compilado con 1.89: el toolchain por defecto seguía siendo `stable`.
  - Problema encontrado: `cargo valgrind --version` imprime la versión de cargo
    y no la del plugin.
- Intervenciones: el usuario instaló a mano con sudo valgrind, libudev-dev y
  libopus-dev. El primer `rustup toolchain install` falló por un error de
  sintaxis de Claude (`-c clippy rustfmt ...`): no instaló nada, y Claude lo
  corrigió y lo reintentó. `cargo valgrind --help` se quedó colgado y Claude
  detuvo la tarea.
- Commit / PR: pendiente (sin commit).

### 2026-10-25 · Paso 2.4 · Toolchain fijado con rust-toolchain.toml
- Pedido: volver a verificar el entorno, fijar Rust 1.97.0 en el repo con
  `rust-toolchain.toml` y corregir la verificación de cargo-valgrind en el doc.
- Prompt o spec: tres prompts, en orden. El primero en la sesión be3d4eb7
  (10:02) y los otros dos en la sesión 8c551de5 (10:46 y 11:01):
  ```
  repasa y mostrá nuevamente la tabla de registro/estado/evidencia
  ```
  ```
  Leé docs/setup/entorno.md y revisá qué requisitos ya están cumplidos en esta
  máquina, usando solo comandos de verificación, sin instalar nada. Mostrame una
  tabla requisito / estado / evidencia.
  ```
  ```
  Agregá un rust-toolchain.toml en la raíz con:
  [toolchain]
  channel = "1.97.0"
  components = ["clippy", "rustfmt", "llvm-tools-preview"]

  Después:
  1. Verificá con cargo --version y rustc --version que use 1.97.0.
  2. Corré cargo build de nuevo y mostrame el final de la salida.
  3. En docs/setup/entorno.md dejá la verificación de cargo-valgrind como
     "cargo install --list | grep cargo-valgrind" y aclará que la versión de Rust
     la fija rust-toolchain.toml.
  4. Mostrame git status.
  ```
- Resultado:
  - Las dos verificaciones dieron R1 a R5 instalados, con R2 ⚠️ porque el
    default era 1.89.0. En be3d4eb7, `cargo +1.97.0 build` tardó 5 min 05 s.
  - Se creó `rust-toolchain.toml`. Con él, `cargo --version` →
    `cargo 1.97.0 (c980f4866 2026-06-30)`, `rustc --version` →
    `rustc 1.97.0 (2d8144b78 2026-07-07)` y `rustup show active-toolchain` →
    `1.97.0-x86_64-unknown-linux-gnu (overridden by '.../rust-toolchain.toml')`.
  - `cargo build`: `Finished 'dev' profile [unoptimized + debuginfo] target(s) in 4.81s`.
  - En `docs/setup/entorno.md`: R2 aclara que la versión la fija
    `rust-toolchain.toml`, y la verificación de cargo-valgrind pasó a
    `cargo install --list | grep cargo-valgrind`.
- Intervenciones: el usuario eligió `rust-toolchain.toml` entre las opciones
  propuestas y dictó su contenido.
- Commit / PR: pendiente (sin commit).

### 2026-10-25 · Paso 2.5 · Skill roomrtc-env-check
- Pedido: crear una skill de proyecto que verifique el entorno leyendo los
  comandos de `docs/setup/entorno.md`, sin instalar nada.
- Prompt o spec:
  ```
  Creá la skill de proyecto .claude/skills/roomrtc-env-check/SKILL.md para
  verificar el entorno de desarrollo de RoomRTC. Requisitos:
  - Frontmatter YAML con name: roomrtc-env-check y una description que diga qué
    hace y cuándo usarla (antes de empezar a trabajar, al cambiar de máquina o
    cuando falle la compilación por herramientas faltantes).
  - Los comandos NO se copian en la skill: se leen de la sección "Verificación"
    de docs/setup/entorno.md, que es la fuente única.
  - Antes de cada comando cargar el entorno (source "$HOME/.cargo/env" y
    source "$HOME/.nvm/nvm.sh") y usar RUSTUP_AUTO_INSTALL=0.
  - Reportar una tabla requisito / estado / evidencia con la salida real.
  - Nunca instalar nada: si falta algo, decir el comando para instalarlo y
    preguntar. Lo que necesite sudo, pedírselo al usuario.
  Mostrame el archivo terminado.
  ```
- Resultado: se creó `.claude/skills/roomrtc-env-check/SKILL.md`. Claude agregó
  por su cuenta tres reglas: los requisitos sin comando en "Verificación" se
  marcan ⚠️; `cargo build` va en una fila propia; y hay una lista de comandos
  que la skill nunca debe correr (apt, rustup install/default, cargo install,
  nvm install, npm -g). Además avisó que R1 no tenía comando de verificación
  en el doc.
- Intervenciones: ninguna.
- Commit / PR: pendiente (sin commit).

### 2026-10-25 · Paso 2.6 · Skill roomrtc-bitacora, esqueleto de la bitácora y prueba de las skills
- Pedido: crear la skill de bitácora y el archivo `docs/experimento/bitacora.md`,
  y probar las dos skills: roomrtc-env-check (completando la verificación de R1
  y R4 en el doc) y roomrtc-bitacora (registrando los pasos 1 y 2).
- Prompt o spec: once prompts, en orden (sesión 8c551de5).

  Creación de la skill y del esqueleto:
  ```
  Creá la skill de proyecto .claude/skills/roomrtc-bitacora/SKILL.md para
  registrar el experimento en docs/experimento/bitacora.md. Requisitos:
  - name: roomrtc-bitacora; description: qué hace y cuándo usarla (al terminar un
    paso del plan o una etapa de un hito, o cuando el usuario pida "registrá en la
    bitácora").
  - Agrega una entrada al final de la sección Entradas con el formato del archivo:
    fecha, paso, título, Pedido, Prompt o spec, Resultado, Intervenciones,
    Commit / PR.
  - Copia los prompts del usuario textuales, en bloque de código, sin resumirlos
    ni corregirlos. Si un prompt no está en la conversación, se lo pide al usuario.
  - Para una spec de OpenSpec pone la ruta del change y un resumen de sus requisitos.
  - Los números van en la tabla que corresponda de la sección Mediciones, tomados
    de la salida real; las salidas largas se guardan en docs/experimento/salidas/.
  - No inventa datos: lo que no sepa lo marca como "pendiente" y lo avisa.
  - Nunca borra ni reescribe entradas anteriores.
  Mostrame el archivo terminado.
  ```
  ```
  Sí, creá docs/experimento/bitacora.md con este esqueleto exacto (no cambies la
  skill, ya está bien):

  # Bitácora del experimento SDD: RoomRTC

  ## Entradas

  (una entrada por paso, con este formato)
  ### AAAA-MM-DD · Paso N · Título
  - Pedido: qué se quería lograr, en una o dos frases.
  - Prompt o spec: el prompt exacto, en un bloque de código. Si es una spec de
    OpenSpec, la ruta (openspec/changes/<change>/) y un resumen de sus requisitos.
  - Resultado: qué hizo Claude y qué quedó (archivos, tests, salida resumida).
  - Intervenciones: correcciones, frenos, permisos negados, bloqueos de hooks.
  - Commit / PR: hash corto y link.

  ## Mediciones

  ### Línea base local (paso 2)
  | Control | Valor | Salida completa |
  |---|---|---|

  ### SonarQube Cloud (pasos 3, 6 a 9 y 10)
  | Métrica | 0.1.0-baseline | Hito 1 | Hito 2 | Hito 3 | Hito 4 | 0.2.0 final |
  |---|---|---|---|---|---|---|

  ### Prueba manual (paso 9)
  | Perfil de red | Cliente A | Cliente B | Observaciones |
  |---|---|---|---|

  ### Comparación final (paso 10)
  (se completa al cierre)

  Creá también la carpeta docs/experimento/salidas/ con un .gitkeep.
  Mostrame el archivo.
  ```

  Prueba de roomrtc-env-check:
  ```
  ¿qué skills tenés disponibles?
  ```
  ```
  Usá la skill roomrtc-env-check para verificar el entorno
  ```
  ```
  Sí, agregá esos dos comandos a la sección Verificación de docs/setup/entorno.md
  (dpkg-query para R1 y command -v node para R4, que tiene que dar una ruta bajo
  ~/.nvm/versions/node/). Después volvé a correr la skill roomrtc-env-check y
  mostrame la tabla.
  ```
  ```
  Sí, cambialo en el doc por la versión que muestra ii. Revisá también la sección
  Verificación: si quedó duplicada la línea de node --version, dejá solo la que
  incluye command -v node. Mostrame la sección Verificación final.
  ```

  Prueba de roomrtc-bitacora:
  ```
  Usá la skill roomrtc-bitacora para registrar lo hecho hasta ahora, una entrada
  por paso: 1 (copia del repo sin fork) y 2.1 a 2.6. Copiá textuales los prompts
  de esta conversación. Para el paso 1 estos son los comandos que usé: <pegar>.
  ```
  ```
  Usá la skill roomrtc-bitacora para registrar lo hecho hasta ahora, una entrada
  por paso: 1 (copia del repo sin fork) y 2.1 a 2.6.
  - Prompts: sacalos textuales de las sesiones anteriores de Claude Code de este
    proyecto (~/.claude/projects/, archivos .jsonl) y de esta conversación.
  - Paso 1: reconstruí los comandos desde ~/.bash_history y confirmalos con
    git remote -v, git tag y git log --oneline -3.
  - No copies tokens, contraseñas ni nada que parezca una credencial: reemplazalo
    por <oculto>.
  - Lo que no puedas confirmar, marcalo "pendiente" y decime qué falta.
  ```
  ```
  Antes de seguir, dos correcciones (es una excepción a la regla de no reescribir,
  porque estas entradas se acaban de crear):

  1. Renumerá las entradas para que coincidan con el plan:
     2.1 = rama feat/indicador_calidad + docs/setup/entorno.md (agregá esta
     entrada; buscá en las sesiones anteriores cuándo y cómo se creó entorno.md),
     2.2 = verificación en Modo Plan, 2.3 = instalación, 2.4 = rust-toolchain.toml,
     2.5 = skill roomrtc-env-check, 2.6 = skill roomrtc-bitacora + esqueleto +
     prueba de las skills (uní las actuales 2.5 y 2.6).

  2. Paso 1: completá los comandos con estos (los corrí a mano):
     gh repo create <oculto>/TPP-SDD-Sistema-de-Videollamadas-Rust --private
     git clone --bare https://github.com/taller-1-fiuba-rust/25C2-bogosoft.git roomrtc-bare
     git push --all  <url del repo nuevo>
     git push --tags <url del repo nuevo>
     git clone <url del repo nuevo>
     git remote add upstream https://github.com/taller-1-fiuba-rust/25C2-bogosoft.git
     git remote set-url --push upstream NO_PUSH
     git tag v0-original && git push origin v0-original
  ```
- Resultado:
  - Se crearon `.claude/skills/roomrtc-bitacora/SKILL.md`,
    `docs/experimento/bitacora.md` con el esqueleto exacto y
    `docs/experimento/salidas/.gitkeep`. Al crear la skill,
    `docs/experimento/` no existía, así que la skill quedó escrita para leer el
    formato del archivo en cada uso y detenerse si falta.
  - roomrtc-env-check, primera ejecución: todo ✅ salvo R1 y "R4 con nvm", que
    quedaron ⚠️ porque el doc no los verificaba. Apareció el componente
    `rust-src` en 1.97.0, que no estaba antes y no pide `rust-toolchain.toml`.
  - Se agregaron a "Verificación" `dpkg-query` para R1 y `command -v node` para
    R4. La segunda ejecución dio todo ✅: `command -v node` →
    `/home/franco/.nvm/versions/node/v22.23.2/bin/node`; `cargo build` →
    `Finished 'dev' profile [unoptimized + debuginfo] target(s) in 0.73s`.
  - R1 pasó a `dpkg-query -W -f='${db:Status-Abbrev} ${Package} ${Version}\n' ...`,
    con la condición "cada línea debe empezar con ii". Los 11 paquetes dan `ii`.
    La línea de `node --version` no estaba duplicada.
    Salida completa: `docs/experimento/salidas/paso-2.6-roomrtc-env-check.txt`.
  - roomrtc-bitacora, primer intento: no escribió nada. El prompt traía el
    marcador `<pegar>` en lugar de los comandos del paso 1, y no estaba claro
    qué prompts iban en cada paso, así que la skill pidió los datos. Esa es la
    conducta esperada.
  - roomrtc-bitacora, segundo intento: registró 7 entradas a partir de los
    `.jsonl` de las 4 sesiones del proyecto, git y la API de GitHub. Los
    comandos del paso 1 quedaron "pendiente": `~/.bash_history` no los tenía
    (es de otros proyectos y termina en bytes nulos).
  - roomrtc-bitacora, tercer intento: se renumeraron las entradas según el
    plan, se agregó la 2.1 y se completaron los comandos del paso 1.
- Intervenciones: el usuario dictó el esqueleto exacto y pidió no cambiar la
  skill. En el registro, corrigió la numeración de los pasos (Claude había
  usado orden cronológico sin confirmación), pasó a mano los comandos del
  paso 1 y autorizó, como excepción, reescribir entradas recién creadas.
- Commit / PR: pendiente (sin commit).

### 2026-10-25 · Paso 2.7 · Línea base local
- Pedido: correr los controles de calidad del proyecto sin modificar `src/`,
  guardar cada salida completa y cargar los números en la tabla "Línea base local".
- Prompt o spec:
  ```
  Corré la línea base del proyecto sin modificar src/ y guardá cada salida completa
  en docs/experimento/salidas/linea_base/: cargo build, cargo test,
  cargo fmt --all -- --check, cargo clippy --all-targets,
  cargo clippy --all-targets -- -D warnings,
  cargo clippy --all-targets -- -W clippy::pedantic, cargo valgrind test --lib y
  cargo llvm-cov --lib --summary-only.
  Después completá en la bitácora la tabla "Línea base local" con: tests
  (pasan / fallan / ignorados), si fmt pasa, avisos de clippy, errores con
  -D warnings, avisos pedantic, errores y fugas de valgrind y cobertura de líneas.
  Usá la salida real y agregá la entrada del paso 2.7.
  ```
- Resultado:
  - Los 8 comandos corrieron el 2026-10-25 entre las 13:26:57 y las 13:35,
    con cargo 1.97.0 sobre el commit 9526e6f. Cada salida está en
    `docs/experimento/salidas/linea_base/01..08-*.txt`, con encabezado de
    fecha y versión y una línea final con el exit y la duración. `src/` no se
    modificó: `git status --short src/` quedó vacío.
  - Exit codes: build 0, test 101, fmt 0, clippy 0, clippy `-D warnings` 101,
    pedantic 0, valgrind 0, llvm-cov 0 (360 s). Los números están en
    Mediciones → "Línea base local".
  - Los 2 tests que fallan (`client::crypto::srtp::srtp_tests::test_srtp_protect_unprotect`
    y `client::ice::agent::ice_agent_tests::test_ice_agent_creation_controlling`)
    dan `Os { code: 17, kind: AlreadyExists, message: "File exists" }`. El
    código de `Logger::new` (`src/logger.rs:29-30`) hace
    `if !Path::new(log_dir).exists() { fs::create_dir(log_dir)?; }`: si dos tests
    paralelos crean `logs/` a la vez, uno falla. Esto coincide con que `logs/`
    se creó durante esa misma corrida (13:27:10). Claude agregó un reintento
    no pedido (`02b-cargo-test-reintento.txt`) con `logs/` ya existente: 107
    pasan. Valgrind y llvm-cov, que corrieron después, también dan 107 pasan.
    La causa es una inferencia a partir del código y los tiempos, no una
    reproducción aislada.
  - Los avisos de clippy (`for_kv_map` en `src/client/call/video_jitter_buffer.rs:268`
    y `unnecessary_sort_by` en `src/client/ice/agent.rs:103`) son los mismos 2
    que fallan con `-D warnings`.
  - Pedantic: los lints más frecuentes son `uninlined_format_args` (247),
    `needless_pass_by_value` (66), `must_use_candidate` (60) y
    `missing_errors_doc` (48).
  - Valgrind: cargo-valgrind no informó errores ni fugas; la salida no tiene
    ningún resumen de problemas.
- Intervenciones: ninguna.
- Commit / PR: pendiente (sin commit).

## Mediciones

### Línea base local (paso 2)
| Control | Valor | Salida completa |
|---|---|---|
| `cargo build` | ✅ exit 0 (`Finished ... in 9.81s`) | `salidas/linea_base/01-cargo-build.txt` |
| Tests (`cargo test`) | 105 pasan / 2 fallan / 0 ignorados (de 107, en la lib; exit 101) | `salidas/linea_base/02-cargo-test.txt` |
| Tests, reintento con `logs/` ya creado | 107 pasan / 0 fallan / 0 ignorados (exit 0) | `salidas/linea_base/02b-cargo-test-reintento.txt` |
| `cargo fmt --all -- --check` | ✅ pasa (exit 0, sin diferencias) | `salidas/linea_base/03-cargo-fmt-check.txt` |
| Avisos de `cargo clippy --all-targets` | 2 (`for_kv_map`, `unnecessary_sort_by`; en lib test, los 2 duplicados) | `salidas/linea_base/04-cargo-clippy.txt` |
| Errores con `-D warnings` | 2 (los mismos 2 avisos; no compilan lib ni lib test; exit 101) | `salidas/linea_base/05-cargo-clippy-D-warnings.txt` |
| Avisos con `-W clippy::pedantic` | lib 697 (1 duplicado) · lib test 723 (696 duplicados) · bin servidor 4 · bin cliente 2 | `salidas/linea_base/06-cargo-clippy-pedantic.txt` |
| `cargo valgrind test --lib` | 0 errores / 0 fugas reportados; 107 pasan / 0 fallan / 0 ignorados (exit 0) | `salidas/linea_base/07-cargo-valgrind-test-lib.txt` |
| Cobertura de líneas (`cargo llvm-cov --lib`) | 34.99% (8686 líneas, 5647 sin cubrir); regiones 38.00%, funciones 45.57% | `salidas/linea_base/08-cargo-llvm-cov-lib.txt` |

### SonarQube Cloud (pasos 3, 6 a 9 y 10)
| Métrica | 0.1.0-baseline | Hito 1 | Hito 2 | Hito 3 | Hito 4 | 0.2.0 final |
|---|---|---|---|---|---|---|

### Prueba manual (paso 9)
| Perfil de red | Cliente A | Cliente B | Observaciones |
|---|---|---|---|

### Comparación final (paso 10)
(se completa al cierre)
