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

### 2026-10-25 · Paso 3 · Análisis en SonarQube Cloud (0.1.0-baseline)
- Pedido: configurar el análisis de SonarQube Cloud con un workflow de GitHub
  Actions, verificar que corra en `feat/indicador_calidad` y registrar las
  métricas del primer análisis como línea base 0.1.0-baseline.
- Prompt o spec: seis prompts, en orden (sesión 8c551de5). El primero llegó
  cortado, sin el contenido del archivo:
  ```
  Creá sonar-project.properties en la raíz del repo con este contenido exacto:
  ```
  ```
  Creá sonar-project.properties en la raíz del repo con este contenido exacto:
  sonar.host.url=https://sonarcloud.io/
  sonar.organization=franco-favotti
  sonar.projectKey=Franco-Favotti_TPP-SDD-Sistema-de-Videollamadas-Rust
  sonar.projectName=RoomRTC
  sonar.projectVersion=0.1.0-baseline
  sonar.sources=src
  sonar.sourceEncoding=UTF-8
  sonar.exclusions=certs/,docs/,openspec/**
  sonar.rust.clippyReport.reportPaths=clippy-report.json
  sonar.rust.lcov.reportPaths=lcov.info

  Después verificá que lcov.info, clippy-report.json y .sonar/ estén en el
  .gitignore (si no, agregalos) y mostrame el archivo y git status.
  ```
  ```
  Usá la skill roomrtc-bitacora para registrar el paso 3. Completá la columna
  0.1.0-baseline de la tabla de SonarQube Cloud con estos valores del tablero:
  <bugs, vulnerabilidades, security hotspots, code smells, deuda técnica,
  cobertura, duplicación, complejidad cognitiva y líneas de código>.
  Indicá también si el Quality Gate pasó y el link al análisis.
  ```
  ```
  Mostrame git status y si existe .github/workflows/calidad.yml.
  ```
  ```
  Verificá el paso 3.4 sin modificar nada:
  1. Mostrame el bloque "on:" de .github/workflows/calidad.yml. Tiene que tener
     push y pull_request con branches: [feat/indicador_calidad] y workflow_dispatch.
  2. Con gh, mostrame las corridas del workflow calidad en la rama
     feat/indicador_calidad (gh run list --workflow calidad.yml --branch feat/indicador_calidad)
     y el estado de los jobs check y sonarcloud de la última.
  3. Si algún job falló, mostrame las líneas del error (gh run view <id> --log-failed).
  ```
  ```
  Usá la skill roomrtc-bitacora para registrar el paso 3. Valores del tablero de
  SonarQube Cloud (Overall code, 0.1.0-baseline, rama feat/indicador_calidad):
  bugs 0, vulnerabilidades 0, security hotspots 0, code smells 4,
  deuda técnica 20 min, cobertura 35.4 %, duplicación 2.7 %,
  complejidad cognitiva 2429, líneas de código 11213.
  Nota: SonarQube muestra bugs, vulnerabilidades y code smells como Reliability,
  Security y Maintainability issues; anotá la equivalencia.
  Quality Gate (Sonar way): Not computed (primer análisis, sin código nuevo).
  Link: https://sonarcloud.io/project/overview?id=Franco-Favotti_TPP-SDD-Sistema-de-Videollamadas-Rust
  Corrida de Actions: 40228057494 (check y sonarcloud en success).
  Tarea de SonarQube: AaF0pkSIJ8I9a074Rc8H, Success, 25/10/2026 17:00.
  ```
- Resultado:
  - Claude creó `sonar-project.properties` con el contenido exacto y agregó
    `lcov.info`, `clippy-report.json` y `.sonar/` al `.gitignore`. Los tres
    patrones no estaban, y `git check-ignore -v` confirmó el cambio. Claude
    señaló que `sonar.exclusions=certs/,docs/` no coincide con ningún archivo
    (Sonar espera patrones como `certs/**`), pero que eso no afecta el
    análisis porque `sonar.sources=src`. El archivo quedó como se pidió.
  - `.github/workflows/calidad.yml` (51 líneas) no lo escribió ninguna sesión
    de Claude Code. Define dos jobs en `ubuntu-24.04` con Rust 1.97.0:
    - `check`: fmt `--check`, clippy, `mkdir -p logs && cargo test` (con el
      comentario "logs/ evita la carrera de Logger::new" del paso 2.7) y
      `cargo valgrind test --lib`.
    - `sonarcloud`: `cargo llvm-cov --lib --lcov`, clippy con
      `--message-format=json` y `SonarSource/sonarqube-scan-action@v8` con
      `secrets.SONAR_TOKEN`.
  - Paso 3.4: el bloque `on:` tiene `push` y `pull_request` con
    `branches: [feat/indicador_calidad]` (más
    `types: [opened, synchronize, reopened]`) y `workflow_dispatch`.
    `gh run list -R Franco-Favotti/TPP-SDD-Sistema-de-Videollamadas-Rust --workflow calidad.yml --branch feat/indicador_calidad`
    muestra una corrida: 40228057494, `push` sobre 847ceab, `completed success`,
    8m42s, iniciada el 2026-10-25T19:52:04Z. Los jobs `check` y `sonarcloud`
    terminaron en `success`, sin pasos fallidos, así que no hizo falta `--log-failed`.
    Corrida: https://github.com/Franco-Favotti/TPP-SDD-Sistema-de-Videollamadas-Rust/actions/runs/40228057494
  - Tablero de SonarQube Cloud (valores informados por el usuario; Overall
    code, rama `feat/indicador_calidad`): ver Mediciones → "SonarQube Cloud",
    columna 0.1.0-baseline. Sonar muestra bugs, vulnerabilidades y code smells
    como Reliability, Security y Maintainability issues. Quality Gate
    (Sonar way): Not computed (primer análisis, sin código nuevo). Tarea de
    SonarQube AaF0pkSIJ8I9a074Rc8H: Success, 25/10/2026 17:00.
    Análisis: https://sonarcloud.io/project/overview?id=Franco-Favotti_TPP-SDD-Sistema-de-Videollamadas-Rust
  - Diferencias con la línea base local (paso 2.7), sin explicación verificada:
    la cobertura da 35.4 % en Sonar y 34.99 % en `cargo llvm-cov` local; Sonar
    cuenta 11213 líneas de código y llvm-cov 8686 líneas instrumentadas. No son
    la misma métrica, y la corrida de CI usó otro entorno.
  - Claude no pudo confirmar los valores por su cuenta: la API pública de
    SonarCloud respondió `HTTP 404 · "Project doesn't exist"` sin token, que es
    lo esperable para un proyecto privado.
  - Pendiente: cómo se escribió `calidad.yml` (a mano o con otra
    herramienta), el alta del proyecto y la organización en SonarQube Cloud,
    la carga del secreto `SONAR_TOKEN` en GitHub, y qué corresponde a los
    subpasos 3.1 a 3.3 del plan.
- Intervenciones:
  - El primer prompt llegó cortado y el tercero traía un marcador en lugar de
    los valores. En los dos casos Claude no escribió nada y pidió los datos.
  - El usuario escribió `calidad.yml` y commiteó y publicó 847ceab fuera de
    esta conversación.
  - El primer `gh run list` falló con `HTTP 404`, porque `gh` usaba `upstream`
    como repo por defecto. Claude lo repitió con `-R` apuntando a `origin`.
  - Claude advirtió dos cosas:
    - El job `sonarcloud` en `success` no implica que el Quality Gate haya
      pasado, porque la acción no lo espera sin `sonar.qualitygate.wait=true`.
    - `pull_request` con `branches: [feat/indicador_calidad]` solo corre en
      los PRs que apuntan a esa rama.
- Commit / PR: 847ceab (`ci: análisis con SonarQube Cloud y controles de calidad`:
  `calidad.yml`, `.gitignore`, `sonar-project.properties`),
  https://github.com/Franco-Favotti/TPP-SDD-Sistema-de-Videollamadas-Rust/commit/847ceab6d028f15ceb38d3c59c2a20f15c167fef.
  Sin PR.

### 2026-10-25 · Paso 3 (aclaración) · Subpasos 3.1 a 3.4 y trabajo manual
- Pedido: completar los pendientes de la entrada "Paso 3 · Análisis en SonarQube
  Cloud (0.1.0-baseline)" con lo que el usuario hizo a mano.
- Prompt o spec:
  ```
  Completá los pendientes del paso 3 con esta información (es lo que hice a mano):
  - Subpasos del plan: 3.1 vincular GitHub con SonarQube Cloud, 3.2 crear
    sonar-project.properties, 3.3 crear .github/workflows/calidad.yml, 3.4 commit,
    push a feat/indicador_calidad, primer análisis y tag v0.1.0-baseline.
  - 3.1, en sonarcloud.io: importé la organización franco-favotti desde GitHub
    (plan gratuito), creé el proyecto, desactivé Automatic Analysis y elegí
    GitHub Actions, New code = Previous version, Quality Gate = Sonar way.
    Cargué en GitHub el secret SONAR_TOKEN con el token que dio la guía de
    SonarQube. Renombré la rama principal del proyecto a feat/indicador_calidad
  - calidad.yml: lo creé copiando el YAML del paso 3.3 del plan a mano
  - Sí, agregá una entrada nueva que aclare que los pasos 2.1 a 2.7 quedaron en el commit c209124.
  ```
- Resultado: los pendientes de la entrada del paso 3 quedan resueltos así
  (lo marcado "informado por el usuario" no lo verificó Claude):
  - 3.1 · Vincular GitHub con SonarQube Cloud (manual, en sonarcloud.io):
    organización `franco-favotti` importada desde GitHub (plan gratuito);
    proyecto creado; Automatic Analysis desactivado y GitHub Actions elegido
    como método de análisis; New code = Previous version; Quality Gate = Sonar
    way; secret `SONAR_TOKEN` cargado en GitHub con el token de la guía de
    SonarQube (valor <oculto>, no registrado); rama principal del proyecto en
    Sonar renombrada a `feat/indicador_calidad`. Informado por el usuario.
    Que la corrida 40228057494 del job `sonarcloud` terminara en `success` es
    consistente con el token y la vinculación.
  - 3.2 · `sonar-project.properties`: lo creó Claude (ver la entrada del paso 3).
  - 3.3 · `.github/workflows/calidad.yml`: el usuario lo creó a mano, copiando
    el YAML del paso 3.3 del plan. Informado por el usuario.
  - 3.4 · Commit, push, primer análisis y tag:
    - Commit 847ceab, del 2026-10-25 16:51:34 -0300.
    - Push: `git ls-remote --heads origin feat/indicador_calidad` → 847ceab.
    - Primer análisis: corrida 40228057494 y tarea de SonarQube AaF0pkSIJ8I9a074Rc8H.
    - Tag `v0.1.0-baseline`: liviano, apunta a 847ceab y está en `origin`
      (`git ls-remote --tags origin 'v0.1.0*'` →
      `847ceab6d028f15ceb38d3c59c2a20f15c167fef refs/tags/v0.1.0-baseline`).
- Intervenciones: los subpasos 3.1, 3.3 y el commit, push y tag de 3.4 los hizo
  el usuario a mano.
- Commit / PR: 847ceab (tag `v0.1.0-baseline`), sin PR.

### 2026-10-25 · Pasos 2.1 a 2.7 (aclaración) · Commit de la preparación
- Pedido: registrar el commit de los pasos 2.1 a 2.7, que en sus entradas
  figura como "pendiente".
- Prompt o spec: el mismo prompt de la entrada anterior (último ítem: "Sí,
  agregá una entrada nueva que aclare que los pasos 2.1 a 2.7 quedaron en el
  commit c209124.").
- Resultado: los archivos de los pasos 2.1 a 2.7 quedaron en el commit
  `c209124 chore: preparacion` (2026-10-25 13:53:41 -0300). `git show --stat c209124`
  muestra 16 archivos y 10850 inserciones:
  - `docs/setup/entorno.md` y `rust-toolchain.toml`.
  - `.claude/skills/roomrtc-env-check/SKILL.md` y `.claude/skills/roomrtc-bitacora/SKILL.md`.
  - `docs/experimento/bitacora.md` y `docs/experimento/salidas/` (`.gitkeep`,
    `paso-2.6-roomrtc-env-check.txt` y los 9 archivos de `linea_base/`).

  El campo "Commit / PR" de las entradas 2.1 a 2.7 debe leerse como:
  c209124,
  https://github.com/Franco-Favotti/TPP-SDD-Sistema-de-Videollamadas-Rust/commit/c209124,
  sin PR. Esas entradas no se modificaron.
- Intervenciones: el commit y el push los hizo el usuario a mano.
- Commit / PR: c209124, sin PR.

### 2026-10-25 · Paso 4.1 · Inicialización de OpenSpec
- Pedido: inicializar OpenSpec en el repo para Claude Code y elegir los
  workflows que se van a usar en la feature.
- Prompt o spec: paso hecho a mano en la terminal, sin prompt. Lo que informó el
  usuario (en el prompt de registro, ver la entrada 4.5): `openspec init`
  (eligiendo solo Claude Code), `openspec config profile` (Workflows only: los 6
  del perfil core + verify) y `openspec update`.
- Resultado (verificado el 2026-10-25 a las 19:30):
  - `openspec --version` → 1.15.0. `openspec list` → `No active changes found.`
  - Archivos creados, todos con fecha 2026-10-25 18:37 y sin seguimiento en git:
    `openspec/specs/.gitkeep`, `openspec/changes/archive/.gitkeep`, 6 comandos en
    `.claude/commands/opsx/` (`apply`, `archive`, `explore`, `propose`, `sync`,
    `update`) y 6 skills en `.claude/skills/` (`openspec-apply-change`,
    `openspec-archive-change`, `openspec-explore`, `openspec-propose`,
    `openspec-sync-specs`, `openspec-update-change`).
  - `openspec config list` → `profile: custom (explicit)`, `delivery: both
    (explicit)`, `workflows: propose, explore, apply, update, sync, archive
    (explicit)`.
  - Diferencia con lo informado: **`verify` no está** entre los workflows
    configurados, y no hay `.claude/commands/opsx/verify.md` ni una skill
    `openspec-verify`. Los criterios para avanzar de hito
    (`docs/feature/test_aceptacion_calidad.md`) piden `/opsx:verify` sin CRITICAL.
- Intervenciones: paso manual del usuario.
- Commit / PR: pendiente (sin commit).

### 2026-10-25 · Paso 4.2 · openspec/config.yaml y documentos de la feature
- Pedido: completar la configuración de OpenSpec con el contexto y las reglas
  del proyecto, y dejar la spec y los tests de aceptación de la feature en
  `docs/feature/`.
- Prompt o spec: paso hecho a mano, sin prompt (informado por el usuario en el
  prompt de registro, ver la entrada 4.5). Contenido de `openspec/config.yaml`
  (845 bytes, 2026-10-25 18:44), leído del archivo:
  - `schema: spec-driven`.
  - `context`: qué es RoomRTC, el stack (eframe/egui, nokhwa, vpx-rs, opus,
    cpal, dimpl, sctp-proto, native-tls), la feature en curso y la restricción
    de no modificar `src/server/`, el protocolo de señalización ni el formato
    de RTCP en el cable.
  - `rules.specs`: cada requirement usa SHALL y tiene al menos un scenario
    Given/When/Then, y cada scenario corresponde a un test
    `calidad_<hito>_<n>_<descripcion>`.
  - `rules.tasks`: primero las tareas de tests de aceptación del hito y después
    las de implementación.
  - `rules.design`: toda función que dependa del tiempo o de umbrales los
    recibe como parámetro.
- Resultado: `docs/feature/spec_indicador_calidad.md` (8255 bytes, 18:49) y
  `docs/feature/test_aceptacion_calidad.md` (9411 bytes, 18:50), sin
  seguimiento en git. El origen de la copia no se verificó: pendiente.
- Intervenciones: paso manual del usuario.
- Commit / PR: pendiente (sin commit).

### 2026-10-25 · Paso 4.3 · CLAUDE.md como constitución del proyecto
- Pedido: generar `CLAUDE.md` con `/init` y después ajustarlo para que funcione
  como constitución del proyecto: corto, con reglas concretas y verificables.
- Prompt o spec: dos prompts, en orden (sesión 8c551de5). El primero fue el
  comando `/init` (21:51 UTC), sin texto propio:
  ```
  /init
  ```
  ```
  Ajustá CLAUDE.md para que funcione como constitución del proyecto. Mantenelo corto.
  - Qué es RoomRTC y cómo está organizado src/ (servidor, cliente, rtcp, ui).
  - Comandos: cargo build, cargo test, cargo test calidad_, cargo fmt --all -- --check,
    cargo clippy --all-targets, cargo valgrind test --lib, cargo llvm-cov --lib --summary-only.
  - Reglas:
    * sin unwrap() ni expect() fuera de tests; errores con Result y tipos propios;
    * todo dato que llega de la red o del otro peer se valida antes de usarse;
    * no modificar src/server/, src/server/protocol.rs ni el formato de RTCP en el cable;
    * los tests de la feature se llaman calidad_<hito>_<n>_<descripcion> y no usan red,
      cámara, tiempo real ni archivos de configuración;
    * todo cambio de comportamiento pasa por OpenSpec (openspec/).
  - Referencias: @docs/feature/spec_indicador_calidad.md y @docs/feature/test_aceptacion_calidad.md.
  Cada regla tiene que ser concreta y verificable.
  ```
- Resultado:
  - `/init`: Claude creó una primera versión larga de `CLAUDE.md` (entorno,
    comandos, arquitectura del pipeline de threads y flujo SDD). Probó el
    comando para correr un solo test con `--exact`: corrió 1 test y filtró 106.
  - Ajuste: Claude reescribió el archivo (82 líneas según `wc -l` de esa
    sesión; 4319 bytes, 19:02) con cuatro secciones: qué es, comandos, cinco
    reglas con su forma de verificarse, y referencias.
  - Verificaciones corridas contra la línea base:
    - Regla 1: `cargo clippy --lib --bins -- -D clippy::unwrap_used -D clippy::expect_used`
      termina con exit 0 (no hay `unwrap()` ni `expect()` fuera de tests).
    - Regla 3: `git diff --stat v0.1.0-baseline -- src/server/` sale vacío.
  - Claude quitó de la versión de `/init` el detalle de arquitectura y la nota
    de que `gh` toma `upstream` por defecto (hay que pasar `-R`), y ofreció
    volver a agregar esa nota. No hubo respuesta: queda pendiente.
- Intervenciones: el usuario dictó el contenido y las reglas del ajuste.
- Commit / PR: pendiente (`CLAUDE.md` sin seguimiento).

### 2026-10-25 · Paso 4.4 · Hooks y permisos de Claude Code
- Pedido: configurar permisos y hooks de proyecto para que Claude formatee
  después de cada edición y no termine un turno con tests rotos o errores de
  clippy.
- Prompt o spec: paso hecho a mano, sin prompt. Ninguna sesión de Claude Code
  de este proyecto escribió `.claude/settings.json` ni `.claude/hooks/check.sh`
  (no hay `Write`/`Edit` sobre esos archivos en los `.jsonl`), así que se
  crearon fuera de Claude; quién y cómo, pendiente. El usuario informó que hizo
  `chmod +x .claude/hooks/check.sh` y agregó `.claude/fase-roja` al `.gitignore`.
- Resultado (leído de los archivos):
  - `.claude/settings.json` (659 bytes, 19:07):
    - `allow`: `cargo build`, `cargo test`, `cargo fmt`, `cargo clippy`,
      `cargo llvm-cov`, `cargo valgrind`, `openspec`, `git status`, `git diff`.
    - `deny`: `Bash(git push:*)` y `Edit(src/server/**)`.
    - Hook `PostToolUse` (`Edit|MultiEdit|Write`): `cargo fmt --all 2>/dev/null || true`.
    - Hook `Stop`: `"$CLAUDE_PROJECT_DIR"/.claude/hooks/check.sh`.
  - `.claude/hooks/check.sh` (822 bytes, 19:06, permisos 775): si
    `stop_hook_active` es `true` sale con 0 para evitar bucles; hace
    `mkdir -p logs`; corre `cargo test --quiet` y `cargo clippy --all-targets --quiet`,
    y si alguno falla sale con 2 mostrando las últimas 40 líneas. Si existe
    `.claude/fase-roja`, saltea los tests `calidad_` (fase roja de un hito).
    `bash -n` no da errores de sintaxis y `jq` está en `/usr/bin/jq`.
  - `.gitignore`: `git diff` muestra una sola línea nueva, `+.claude/fase-roja`.
    `git check-ignore -v .claude/fase-roja` → `.gitignore:27:.claude/fase-roja`.
    El archivo `.claude/fase-roja` no existe todavía.
  - No se probó el hook en funcionamiento (que bloquee un turno con un test
    roto): pendiente. En la sesión 9f4d6841 ningún turno fue bloqueado.
- Intervenciones: paso manual del usuario.
- Commit / PR: pendiente (sin commit).

### 2026-10-25 · Paso 4.5 · Skill roomrtc-verify
- Pedido: crear una skill de proyecto que verifique un cambio antes de darlo
  por terminado, revisarla contra los requisitos, corregirla y probarla sobre el
  estado actual.
- Prompt o spec: cinco prompts, en orden. El primero en la sesión 8c551de5
  (22:09 UTC) y los demás en la sesión 9f4d6841 (22:15 a 22:27 UTC):
  ```
  Creá una skill de proyecto en .claude/skills/roomrtc-verify/SKILL.md. Descripción:
  "Verifica un cambio de RoomRTC antes de darlo por terminado. Usar al terminar
  una tarea o un hito". Pasos: correr cargo test, cargo clippy --all-targets y
  cargo fmt --all -- --check; leer el diff; comprobar que ningún test existente se
  debilitó, se salteó (#[ignore]) o se borró; listar los tests calidad_ del hito y
  si pasan; reportar con la salida real de los comandos como evidencia.
  ```
  ```
  indicar si la siguiente skill esta creada en la ruta especificada y con los requisitos detallados: 

  skill de proyecto en .claude/skills/roomrtc-verify/SKILL.md. Descripción:
  "Verifica un cambio de RoomRTC antes de darlo por terminado. Usar al terminar
  una tarea o un hito". Pasos: correr cargo test, cargo clippy --all-targets y
  cargo fmt --all -- --check; leer el diff; comprobar que ningún test existente se
  debilitó, se salteó (#[ignore]) o se borró; listar los tests calidad_ del hito y
  si pasan; reportar con la salida real de los comandos como evidencia.
  ```
  ```
  Sí, aplicá las dos correcciones:
  1. Filtrá solo las líneas de tests al armar la lista de la línea base
     (grep -E '^test .* \.\.\. ok$' ... | cut -d' ' -f2 | sort), y verificá que
     quede con 107 nombres.
  2. Para los temporales usá un directorio creado con mktemp -d (por ejemplo
     tmp=$(mktemp -d) y después $tmp/base.txt y $tmp/actual.txt), y sacá la
     instrucción que se contradice.
  Después probá la skill una vez sobre el estado actual (sin cambios en src/):
  tiene que dar todo ✅, con 107 tests y 0 borrados. Mostrame el resultado.
  ```
  ```
  ¿qué skills tenés disponibles?
  ```
  ```
  Usá la skill roomrtc-bitacora para registrar el paso 4 (4.1 a 4.5).
  - Prompts: sacalos textuales de esta conversación y de las sesiones anteriores
    de este proyecto (~/.claude/projects/).
  - Archivos: confirmá qué se creó o cambió con git status y git diff --stat.
  - Lo que hice yo en la terminal, fuera de Claude:
    4.1 openspec init (elegí solo Claude Code), openspec config profile
        (Workflows only: los 6 del perfil core + verify), openspec update.
    4.2 completé openspec/config.yaml y copié spec_indicador_calidad.md y
        test_aceptacion_calidad.md a docs/feature/.
    4.4 chmod +x .claude/hooks/check.sh y agregué .claude/fase-roja al .gitignore.
  - Lo que no puedas confirmar, marcalo "pendiente".
  ```
- Resultado:
  - Sesión 8c551de5: Claude creó `.claude/skills/roomrtc-verify/SKILL.md` con
    la descripción pedida y 6 secciones (preparar, comandos, diff, tests
    existentes, tests `calidad_`, reporte). Empezó a probar el control de tests
    borrados, pero la sesión terminó antes de mostrar el resultado.
  - Revisión (sesión 9f4d6841): la skill cumplía los 7 requisitos, con dos
    problemas:
    - `grep -oE '^test [^ ]+'` también toma las 4 líneas `test result:` de
      `02b-cargo-test-reintento.txt` (111 líneas en lugar de 107), así que
      `comm -23` siempre informaba `result:` como faltante.
    - Los comandos usaban `/tmp/base.txt` y `/tmp/actual.txt`, pero la línea
      siguiente pedía usar el directorio temporal de la sesión.
  - Corrección: §3.1 pasó a `tmp=$(mktemp -d)`, a
    `grep -E '^test .* \.\.\. ok$' ... | cut -d' ' -f2 | sort > "$tmp/base.txt"`
    y a `wc -l < "$tmp/base.txt"` (debe dar 107). Se borró la instrucción
    contradictoria.
  - Prueba sobre el estado actual (base `v0.1.0-baseline`;
    `git diff --stat v0.1.0-baseline -- src` vacío):
    - `cargo test`: exit 0, `test result: ok. 107 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.52s`.
      Salida completa: `docs/experimento/salidas/paso-4.5-roomrtc-verify-cargo-test.txt`.
    - `cargo clippy --all-targets`: exit 0, 2 avisos, los de la línea base
      (`video_jitter_buffer.rs:268:24` y `ice/agent.rs:103:9`).
      Salida completa: `docs/experimento/salidas/paso-4.5-roomrtc-verify-cargo-clippy.txt`.
    - `cargo fmt --all -- --check`: exit 0, sin diferencias.
    - Tests existentes: base 107, actual 107, `comm -23` vacío; sin `#[ignore]`
      nuevos, `--list --ignored` vacío y ningún `assert` quitado en el diff.
    - Tests `calidad_`: `cargo test calidad_ -- --list` no lista ninguno. Esa
      fila quedó "no aplica" y no ✅, porque todavía no hay hito abierto.
- Intervenciones: el usuario pidió revisar la skill contra los requisitos,
  aprobó las dos correcciones y dictó cómo hacerlas (`grep` filtrado y
  `mktemp -d`).
- Commit / PR: pendiente (sin commit).

### 2026-10-25 · Paso 4 (aclaración) · Workflow verify y pendientes de 4.1 a 4.5
- Pedido: registrar que se agregó el workflow `verify` de OpenSpec y completar
  los pendientes de las entradas 4.1 a 4.5, sin modificarlas.
- Prompt o spec:
  ```
  Respuestas a los pendientes del paso 4:
  1. verify: volví a correr openspec config profile (Workflows only, marqué verify)
     y openspec update. Confirmalo con openspec config list y
     ls .claude/commands/opsx/, y agregá una entrada nueva que lo registre
     (sin modificar la 4.1).
  2. La numeración 4.3 = CLAUDE.md y 4.5 = skill roomrtc-verify es la del plan.
  3. Los dos archivos de docs/feature/ los descargué del chat donde se armó la
     propuesta (versión final).
  4. No hace falta la nota de -R en CLAUDE.md: ya corrí
     gh repo set-default Franco-Favotti/TPP-SDD-Sistema-de-Videollamadas-Rust.
  5. settings.json y check.sh: los creé <a mano copiando / pidiéndoselos a Claude>
     desde el plan, con la versión del hook que tiene .claude/fase-roja y mkdir -p logs.
  6. Probé el hook a mano: <exit 0 con todo en verde / exit 2 con un test roto>.
  7. Mediciones: no hace falta agregar filas.
  ```
- Resultado:
  - Workflow `verify` (corrige la diferencia anotada en la entrada 4.1),
    verificado el 2026-10-25 a las 19:52:
    - `openspec config list` → `workflows: propose, explore, apply, update, sync, archive, verify (explicit)`.
    - `ls .claude/commands/opsx/` → 7 archivos (`apply`, `archive`, `explore`,
      `propose`, `sync`, `update`, `verify`), todos reescritos el 2026-10-25 a
      las 19:35:26. `verify.md` tiene 20294 bytes.
    - Se creó la skill `.claude/skills/openspec-verify-change/` (19:35:26). Las
      otras 6 skills de OpenSpec conservan la fecha de las 18:37:44.
  - 4.2: los dos archivos de `docs/feature/` se descargaron del chat donde se
    armó la propuesta, en su versión final. Informado por el usuario.
  - 4.3 y 4.5: el usuario confirmó que la numeración es la del plan
    (4.3 = `CLAUDE.md`, 4.5 = skill `roomrtc-verify`).
  - 4.3: no se agrega la nota de `-R` a `CLAUDE.md`, porque `gh` ya tiene el
    repo por defecto. `gh repo set-default --view` →
    `Franco-Favotti/TPP-SDD-Sistema-de-Videollamadas-Rust`, y `git config` tiene
    `remote.origin.gh-resolved base`.
  - 4.4: cómo se crearon `settings.json` y `check.sh` sigue pendiente. El
    prompt traía las dos opciones sin elegir (`<a mano copiando / pidiéndoselos a Claude>`).
    Sí se confirma, por la entrada 4.4, que `check.sh` es la versión con
    `.claude/fase-roja` y `mkdir -p logs`.
  - 4.4: el resultado de la prueba manual del hook sigue pendiente. El prompt
    traía las dos opciones sin elegir (`<exit 0 con todo en verde / exit 2 con un test roto>`).
  - Mediciones: no se agregan filas, por decisión del usuario.
- Intervenciones: el usuario volvió a configurar el perfil de OpenSpec a mano
  y corrió `gh repo set-default` fuera de Claude.
- Commit / PR: pendiente (sin commit).

### 2026-10-25 · Paso 4.4 (aclaración) · Origen de los hooks y prueba manual de check.sh
- Pedido: completar los dos pendientes de la entrada 4.4 que quedaron abiertos
  en la aclaración anterior: cómo se crearon `settings.json` y `check.sh`, y el
  resultado de la prueba manual del hook.
- Prompt o spec:
  ```
  Respuestas:
  1. settings.json y check.sh: los copié a mano del documento paso a paso
     (paso 4.4), con la versión del hook que tiene .claude/fase-roja y mkdir -p logs.
     [o, si fue así: se los pedí a Claude en otra conversación, pasándole el
     contenido del paso 4.4 del documento]
  2. Prueba manual del hook, con estos comandos:
     - Test roto:
       printf '#[test]\nfn prueba_hook() { assert!(false); }\n' > tests/prueba_hook.rs
       echo '{}' | CLAUDE_PROJECT_DIR=$PWD .claude/hooks/check.sh; echo "exit: $?"
       Salida: "Hay tests en rojo. Corregilos antes de terminar:", 107 tests ok,
       prueba_hook FAILED, exit: 2.
     - Todo en verde, después de borrar tests/prueba_hook.rs:
       el mismo comando, salida: exit: 0.
     Guardá la salida del caso del test roto en docs/experimento/salidas/
     (te la pego abajo) y registralo como entrada nueva.
  3. El commit lo hago ahora, después de esta entrada.
  ```
  Además, el usuario pegó la salida del caso con el test roto. Está completa en
  `docs/experimento/salidas/paso-4.4-hook-check-test-roto.txt`.
- Resultado:
  - Origen de `settings.json` y `check.sh`: el usuario los copió a mano del
    paso 4.4 del documento paso a paso, en la versión del hook con
    `.claude/fase-roja` y `mkdir -p logs`. Informado por el usuario. El prompt
    también trae entre corchetes la alternativa "se los pedí a Claude en otra
    conversación"; se registra la opción principal, a confirmar. Cualquiera
    de las dos es consistente con que ningún `.jsonl` de este proyecto tenga
    escrituras sobre esos archivos.
  - Prueba manual del hook (corrida por el usuario fuera de Claude; Claude no
    la reprodujo):
    - Con un test roto (`tests/prueba_hook.rs` con `assert!(false)`):
      `Hay tests en rojo. Corregilos antes de terminar:`; la lib da
      `test result: ok. 107 passed; 0 failed; ...`; `prueba_hook --- FAILED`
      (`panicked at tests/prueba_hook.rs:2:20: assertion failed: false`);
      `test result: FAILED. 0 passed; 1 failed; ...`; `exit: 2`.
    - Todo en verde, después de borrar `tests/prueba_hook.rs`: `exit: 0`.
      Informado por el usuario, sin salida pegada.
    - La prueba se hizo con `echo '{}'` como entrada, o sea sin
      `stop_hook_active`. La rama que evita bucles (`stop_hook_active` = `true`)
      y la de `.claude/fase-roja` no se probaron.
  - Estado actual (verificado por Claude): `tests/prueba_hook.rs` no existe, y
    `git status --short tests/` sale vacío. Queda la carpeta `tests/` vacía,
    que git no registra.
- Intervenciones: el usuario hizo la prueba del hook a mano y pegó la salida.
- Commit / PR: pendiente (el usuario hace el commit después de esta entrada).

### 2026-10-25 · Paso 5.1 · Relevamiento del flujo RTCP actual
- Pedido: estudiar cómo funciona hoy RTCP en RoomRTC con el subagente Explore,
  sin modificar nada, y después confirmar o descartar con evidencia del código
  los cinco supuestos del checklist previo de la spec (§7: flujo de RTCP,
  unidades y ciclo de vida).
- Prompt o spec: dos prompts, en orden (rama `chore/spec-base-rtcp`, commit
  34471d3). El primero se envió en Modo Plan:
  ```
  Usá el subagente Explore para estudiar cómo funciona hoy RTCP en RoomRTC.
  Devolveme, con archivo y función:
  1) quién arma los RR y SR y cada cuánto (rtcp_sender_thread),
  2) quién los procesa al llegar (rtcp_handler_thread) y qué eventos emite,
  3) qué guarda remote_stats, con qué SSRC como clave y quién lo actualiza,
  4) cómo se calculan fraction_lost, cumulative_lost, jitter, LSR y DLSR,
  5) cómo llegan las estadísticas a VideoScreen y cómo se muestran.
  No modifiques nada.
  ```
  ```
  Confirmá o descartá estos puntos con evidencia del código:
  a) al procesar un RR, thread.rs inserta en remote_stats el SSRC del reporte
     (que es el nuestro), mezclando envío y recepción;
  b) calc_fraction_lost calcula la pérdida desde el inicio de la llamada y no
     por intervalo;
  c) el RTT no se calcula en ningún lugar;
  d) cada CallSession crea su propio event_rx, y process_engine_events consume
     todos los eventos pendientes en cada frame;
  e) unidades: NTP compacto, LSR y DLSR en 1/65536 s, jitter en unidades del
     reloj RTP (90 kHz video, 48 kHz audio).
  ```
- Resultado:
  - Primer prompt: un subagente Explore (23 herramientas, unos 190 s) devolvió
    el informe de los cinco puntos. Claude comprobó dos puntos por su cuenta,
    leyendo el código: la rama `RtcpPacket::Rr` (`thread.rs:541-567`) y
    `advance_timestamp` (`packets/rtp.rs:222`). Informe completo:
    `docs/experimento/salidas/paso-5.1-explore-rtcp.txt`.
    - `rtcp_sender_thread` (`thread.rs:386`): `sleep` fijo de 1 s y SSRC de
      video como emisor. Manda un RR si hay bloques, y además un SR con los
      mismos bloques si `packets_sent > 0`. Los bloques salen de
      `build_reception_reports` (`rtcp/packet.rs:230`), sin filtrar. El RTCP
      viaja sin SRTCP.
    - `rtcp_handler_thread` (`thread.rs:447`): Bye → `EngineEvent::Bye`; Sr y
      Rr → `EngineEvent::RtcpStats`; Pli → `force_keyframe`. Los PT
      desconocidos se parsean como RR, y un paquete truncado da uno por
      defecto con `ssrc 0`.
    - `remote_stats`: `HashMap<u32, RemoteRtcpStats>` (`peer.rs:42`), con el
      SSRC como clave. Lo escriben los handlers RTP de video (90 kHz) y audio
      (48 kHz) y las ramas Sr y Rr del handler RTCP.
    - Problema encontrado fuera de RTCP: `advance_timestamp(duration_ms)`
      recibe ticks (`video_threads.rs:206`, `audio_threads.rs:222`). Los
      timestamps RTP avanzan unas 90 veces de más en video y unas 48 en audio,
      y el jitter calculado queda inflado.
    - UI: `VideoScreen::process_engine_events` (`ui/video_screen.rs:306`) y
      `show_stats` (`video_screen.rs:491`), que muestra `fraction_lost` crudo
      de 0 a 255.
    - Tests y helpers que ya existen: ida y vuelta a bytes en
      `rtcp/{rr,sr,pli,bye}.rs`, 3 tests comentados en `rtcp/packet.rs:248`, y
      `setup_peer_state()` e `insert_dummy_peer()` en `peer.rs:918,927`.
      `setup_peer_state()` abre sockets en 127.0.0.1, lo que choca con la
      regla 4 de `CLAUDE.md` en los tests del Hito 2.
  - Segundo prompt: los cinco puntos se **confirman**. Ninguno se descarta.
    Evidencia leída por Claude con `sed` y `grep`:
    - a) Confirmado. `thread.rs:548`:
      `peer.remote_stats.entry(report_ssrc).or_insert_with(...)`, con
      `base_seq: 0`, `packets_received: 0` y `clock_rate: 90_000`. Como
      `build_reception_reports` (`packet.rs:233`) recorre todo el mapa, se
      termina reportando nuestro propio SSRC con `fraction_lost` 255.
    - b) Confirmado. `calc_fraction_lost` (`packet.rs:220-228`) usa
      `stats.highest_seq - stats.base_seq + 1` y `packets_received` totales.
      `grep` de `expected_prior` y `received_prior` sin resultados. La resta,
      el `+ 1` y `lost * 256` no usan wrapping.
    - c) Confirmado. `grep` de `rtt`, `round trip`, `.lsr` y `.dlsr` en `src/`
      solo encuentra la serialización (`packet.rs:54,56`) y un test de RTP
      que no tiene que ver.
    - d) Confirmado. `mpsc::channel()` en `RtcEngine::new`
      (`rtc_engine.rs:157`), que llama `CallSession::new`
      (`call_session.rs:93,118`) una vez por llamada desde
      `transition_to_video` (`interfaz.rs:94`). `process_engine_events`
      (`video_screen.rs:306`) usa `while let Ok(event) = self.event_rx.try_recv()`.
      Está en `video_screen.rs`, no en `interfaz.rs`.
    - e) Confirmado, con matices. LSR = `(ntp_timestamp >> 16) as u32`
      (`thread.rs:508`), los 32 bits centrales del NTP 32.32 de `now_ntp()`.
      DLSR en 1/65536 s (`compute_dlsr`, `packet.rs:209`). El jitter está en
      ticks del reloj RTP y se pasa a ms con `jitter / clock_rate * 1000`
      (`thread.rs:519,570`). Los matices:
      - En la rama Rr, el jitter que informa el par sobre nuestro audio se
        divide por 90 kHz (`thread.rs:558`).
      - DLSR sale distinto de 0 si nunca llegó un SR.
      - Por el bug de `advance_timestamp`, las unidades están bien pero los
        valores no.
  - El repo no se modificó durante el relevamiento: `git status --short` sale
    vacío antes de registrar esta entrada.
- Intervenciones: el usuario pidió de forma explícita usar el subagente
  Explore. El primer prompt se trabajó en Modo Plan y el usuario aprobó el
  plan (que solo resumía los hallazgos, sin implementación) antes de la
  respuesta.
- Commit / PR: pendiente (sin commit).

### 2026-10-25 · Paso 5.2 · Spec base rtcp-statistics
- Pedido: documentar como spec de OpenSpec el comportamiento actual de las
  estadísticas RTCP, sin cambiar código. Lo que parece un bug (los puntos a, b
  y c del paso 5.1) queda fuera de los requisitos, en una sección
  "Observaciones".
- Prompt o spec: dos prompts, en orden (rama `chore/spec-base-rtcp`, commit
  34471d3). El primero fue el comando `/opsx:explore` con este argumento:
  ```
  /opsx:explore Quiero documentar el comportamiento ACTUAL de las estadísticas
  RTCP como spec de OpenSpec, sin cambiar código. Capacidad: rtcp-statistics.
  ```
  ```
  Escribí openspec/specs/rtcp-statistics/spec.md con el comportamiento actual:
  envío de RR/SR cada segundo, procesamiento de SR, RR, BYE y PLI, cálculo de
  pérdida y jitter, y qué ve el usuario. Cada requisito con SHALL y al menos un
  escenario Given/When/Then, citando el archivo donde está implementado.
  Lo que parezca un bug (puntos a, b y c) no va como requisito: anotalo en una
  sección "Observaciones" aparte.
  ```
- Resultado:
  - Explore: `openspec list --json` devolvió `"changes": []` y un root válido;
    `openspec list --specs` → `No specs found.` Claude no escribió nada en
    esta etapa. Planteó tres cuestiones abiertas:
    - si la spec base documenta los defectos como comportamiento (fiel) o
      solo lo correcto (intencional). Recomendó la fiel;
    - que la regla de `config.yaml` (un test `calidad_` por escenario) no
      aplica a una spec base;
    - que lo canónico sería un change de solo documentación que después se
      archive, en lugar de escribir directo en `openspec/specs/`.

    El segundo prompt resolvió la primera cuestión en sentido intencional y
    eligió escribir directo en `openspec/specs/`.
  - Se creó `openspec/specs/rtcp-statistics/spec.md` (305 líneas): Purpose,
    12 requisitos con SHALL y 25 escenarios GIVEN/WHEN/THEN, cada requisito con
    una línea "Implementación" que cita archivo y función. Antes de escribir,
    Claude releyó `rtcp_sender_thread` y `rtcp_handler_thread`
    (`src/client/thread.rs`), `show_stats` y los campos de `VideoScreen`
    (`src/client/ui/video_screen.rs`), `RtcpPacket::from_bytes`
    (`src/client/rtcp/packet.rs`) y los handlers RTP de video y audio. Los
    requisitos:
    - Cálculo: estadísticas por SSRC remoto (90 k / 48 k), secuencia
      extendida, pérdida acumulada y jitter (RFC 3550 A.8 y su paso a ms).
    - Envío cada 1 s: RR si hay bloques y SR si `packets_sent > 0`; LSR y
      DLSR en NTP compacto.
    - Procesamiento: SR, RR, BYE (por SSRC o por dirección) y PLI.
    - Lo que ve el usuario: un canal de eventos por llamada con `while let`
      en cada frame, y la ventana "Estadísticas de Red (RTCP)".
  - "Observaciones": A (el RR mezcla estadísticas de envío y recepción, lo
    corrige R9), B (`fraction_lost` acumulado, lo corrige R8) y C (no hay RTT,
    lo agrega R4). Claude agregó por su cuenta "Otras observaciones":
    - el SR emite `fraction_lost` fijo en 0;
    - el DLSR sale distinto de 0 sin SR previo;
    - el jitter arranca con un pico en el primer paquete;
    - el bug de `advance_timestamp`, que es de RTP;
    - el parser convierte PT desconocidos en RR;
    - el RTCP viaja sin SRTCP.
  - El Purpose aclara que los escenarios de la línea base no tienen tests
    `calidad_` asociados.
  - Validación: el primer
    `openspec validate rtcp-statistics --type spec --strict` dio exit 1, con
    6 `[WARNING] ... Requirement text is very long (>500 characters)` (en
    `requirements[0]`, `[4]`, `[5]`, `[6]`, `[10]` y `[11]`). Claude acortó
    esos seis textos y pasó detalle a los escenarios. Segunda corrida:
    `Specification 'rtcp-statistics' is valid`, exit 0.
    `openspec list --specs` → `rtcp-statistics     requirements 12`.
  - `git status --short src/` vacío: no se modificó código.
  - Sin verificar: si la sección "Observaciones" sobrevive cuando un
    `/opsx:archive` aplique MODIFIED sobre esta spec. Pendiente para el
    primer archive de la feature.
- Intervenciones: el usuario decidió que los bugs no fueran requisitos (spec
  intencional, contra la recomendación de Claude de una spec fiel) y pidió
  escribir la spec directo en `openspec/specs/`, sin pasar por un change.
  Queda pendiente su respuesta sobre las "Otras observaciones": Claude ofreció
  sacarlas y dejar solo A, B y C.
- Commit / PR: pendiente (sin commit).

### 2026-10-25 · Paso 5.2 (aclaración) · Decisiones del explore y ajustes a docs/feature/
- Pedido: cerrar las cuestiones abiertas de la entrada "Paso 5.2 · Spec base
  rtcp-statistics", marcar las observaciones que quedan fuera del alcance de la
  feature y llevar a `docs/feature/` dos hallazgos del paso 5.1 (el PeerState
  de test sin sockets y el jitter de audio a 48 kHz).
- Prompt o spec: dos prompts, en orden:
  ```
  Decisiones sobre la spec de rtcp-statistics:
  1. Queda la versión intencional (defectos en Observaciones), escrita directo en
     openspec/specs/ como pedía el plan. No hace falta un change.
  2. Dejá las seis observaciones extra, marcando cuáles quedan fuera del alcance
     de la feature (advance_timestamp, SRTCP, parser de tipos desconocidos).
  3. Ajustá docs/feature/ por los hallazgos del 5.1:
     - test_aceptacion_calidad.md, Background del Hito 2: el PeerState de prueba
       no puede abrir sockets (setup_peer_state abre); hace falta un constructor
       de test sin red.
     - spec_indicador_calidad.md: el jitter de audio se convierte con 48 kHz,
       no con 90 kHz (hoy el RR lo divide por 90 kHz), y agregalo como regla.
     Mostrame el diff de esos dos archivos antes de guardar.
  4. Después usá la skill roomrtc-bitacora para registrar el paso 5.2: los dos
     prompts, las tres decisiones que planteó el explore y cómo se resolvieron,
     el resultado de openspec validate --strict y los cambios a docs/feature/.
  ```
  Con la indicación: "En caso de que haya cosas que ya estan registradas en
  bitacora, no agregarlas".
  ```
  Sí, guardá los dos cambios de docs/feature/ tal como están, y agregá el criterio
  2.9 en test_aceptacion_calidad.md (Hito 2): "Dado un RR de bob sobre nuestro SSRC
  de audio con jitter 2160 (reloj de 48 kHz), cuando se procesa, entonces el
  EngineEvent::CallQuality de sentido envío tiene jitter 45 ms". Actualizá donde
  corresponda la cantidad total de tests de aceptación (de 31 a 32: 14 + 9 + 9).
  La decisión de cómo construir el PeerState de test sin sockets queda para el
  design.md del Hito 2. Después registrá la aclaración del 5.2 en la bitácora como
  propusiste, incluyendo el 2.9 y la R14.
  ```
  Los dos prompts del 5.2 y los resultados de `--strict` ya están en la
  entrada original y no se repiten acá.
- Resultado:
  - Cómo se resolvieron las tres cuestiones del explore:
    1. Fiel o intencional: **intencional**, con los defectos en
       "Observaciones" (decisión del usuario).
    2. La regla de `config.yaml` (un test `calidad_` por escenario): no aplica
       a la spec base. Queda aclarado en el Purpose de la spec, y
       `config.yaml` no se modificó.
    3. Change o escritura directa: **directa** en `openspec/specs/`, como
       pedía el plan, sin un change.
  - Seis observaciones extra: se mantienen. En
    `openspec/specs/rtcp-statistics/spec.md` se marcaron como **(fuera del
    alcance de la feature)** `advance_timestamp`, el parser de tipos
    desconocidos y la falta de SRTCP. En la del parser Claude agregó que la
    feature solo exige no emitir eventos de calidad con datos truncados (R5).
    `openspec validate rtcp-statistics --type spec --strict` después del
    cambio: `Specification 'rtcp-statistics' is valid`, exit 0.
  - `docs/feature/` (`git diff --stat`: 2 archivos, 5 inserciones y 1 borrado):
    - `test_aceptacion_calidad.md`, Background del Hito 2: el `estado` pasa a
      "creado con un constructor de test que no abre sockets", con la nota de
      que `setup_peer_state` hace `UdpSocket::bind("127.0.0.1:0")` y
      `PeerState::new` exige los sockets.
    - `test_aceptacion_calidad.md`, Hito 2: se agregó el criterio **2.9**
      (RR de bob sobre nuestro SSRC de audio, jitter 2160 a 48 kHz →
      `EngineEvent::CallQuality` de sentido envío con jitter 45 ms). Conteo de
      filas de criterios: 32 (Hito 1: 14, Hito 2: 9, Hito 3: 9).
    - `spec_indicador_calidad.md`, §3: se agregó la regla **R14** (el jitter
      se convierte a ms con el reloj del medio, 90 kHz para video y 48 kHz
      para audio, incluido el jitter que el par informa en su RR sobre
      nuestros SSRC, que hoy se divide siempre por 90 kHz).
  - Total de tests de aceptación: el número 31 no figura escrito en ningún
    archivo del repo (`grep` sobre los `.md`, `.yaml` y `.sh`), así que no
    hubo dónde actualizarlo a 32. Si el total está en el documento del plan,
    que no está en el repo, queda pendiente actualizarlo ahí.
  - El Background del Hito 2 no define un SSRC local de audio (solo
    `ssrc_local: 1111`). El 2.9 dice "nuestro SSRC de audio" sin un valor.
- Intervenciones: el usuario resolvió las tres cuestiones del explore, pidió
  ver el diff de `docs/feature/` antes de guardarlo, lo aprobó, agregó el
  criterio 2.9 y dejó para el `design.md` del Hito 2 cómo construir el
  PeerState de test sin sockets.
- Commit / PR: pendiente (sin commit).

### 2026-10-25 · Paso 5.2 (aclaración) · SSRC local de audio en el Hito 2
- A pedido del usuario, el Background del Hito 2 de `docs/feature/test_aceptacion_calidad.md` agrega `ssrc_local_audio: 1112`, aclara que `ssrc_local: 1111` es el de video, y el criterio 2.9 pasa a decir "nuestro SSRC de audio 1112" (resuelve el último punto de la entrada anterior; commit pendiente).

### 2026-10-25 · Paso 5 (aclaración) · Commit y PR de 5.1 y 5.2
- Pedido: registrar el commit y el PR del paso 5, que en las entradas 5.1, 5.2
  y sus aclaraciones figuran como "pendiente", sin modificarlas.
- Prompt o spec:
  ```
  Usá la skill roomrtc-bitacora para registrar el commit y el PR del paso 5
  (git log --oneline -5 y gh pr list --state merged --limit 2) y abrí el Hito 1
  ```
- Resultado:
  - `git log --oneline -5`:
    ```
    45cd850 Merge pull request #2 from Franco-Favotti/chore/spec-base-rtcp
    05354aa docs: spec de línea de base de rtcp-statistics
    34471d3 Merge pull request #1 from Franco-Favotti/chore/sdd-setup
    b749eac chore: configura OpenSpec, CLAUDE.md, hooks y skill de verificación
    847ceab ci: análisis con SonarQube Cloud y controles de calidad
    ```
  - `gh pr list --state merged --limit 2`:
    ```
    2	docs: spec de línea de base de rtcp-statistics	chore/spec-base-rtcp	MERGED	2026-10-26T01:05:41Z
    1	chore: configura OpenSpec, CLAUDE.md, hooks y skill de verificación	chore/sdd-setup	MERGED	2026-10-25T23:04:37Z
    ```
  - Paso 5: commit `05354aa` (2026-10-25 22:05:07 -0300), único commit del
    PR #2 (`chore/spec-base-rtcp` → `feat/indicador_calidad`), mergeado el
    2026-10-26T01:47:36Z con el merge commit `45cd850` (`gh pr view 2`).
    `git show --stat 05354aa`: 5 archivos, 650 inserciones y 2 borrados
    (`bitacora.md`, `salidas/paso-5.1-explore-rtcp.txt`, los dos archivos de
    `docs/feature/` y `openspec/specs/rtcp-statistics/spec.md`). El commit ya
    incluye la aclaración del SSRC de audio 1112 (`grep` sobre
    `05354aa:docs/feature/test_aceptacion_calidad.md` encuentra 2 apariciones).
  - El campo "Commit / PR" de las entradas 5.1, 5.2 y sus dos aclaraciones
    debe leerse como: 05354aa, PR #2
    (https://github.com/Franco-Favotti/TPP-SDD-Sistema-de-Videollamadas-Rust/pull/2),
    merge 45cd850. Esas entradas no se modificaron.
  - Observación: el PR #1 (`b749eac`, merge `34471d3`) contiene los archivos
    del paso 4 (`.claude/commands/opsx/`, skills de OpenSpec y roomrtc-verify,
    `settings.json`, `check.sh`, `CLAUDE.md`, `openspec/config.yaml`,
    `docs/feature/`), cuyas entradas 4.1 a 4.5 también dicen "pendiente". No
    se registra como aclaración del paso 4 porque no se pidió.
- Intervenciones: el commit, el PR y el merge los hizo el usuario fuera de
  Claude. El usuario había decidido registrar este dato al empezar el Hito 1.
- Commit / PR: 05354aa, PR #2 (merge 45cd850).

### 2026-10-25 · Paso 6 · Apertura del Hito 1 (cálculo y reglas de calidad)
- Pedido: abrir el Hito 1 de `docs/feature/test_aceptacion_calidad.md`
  (cálculo y reglas de calidad, sin red ni UI; criterios 1.1 a 1.14).
- Prompt o spec: el mismo prompt de la entrada anterior ("... y abrí el Hito 1").
  Todavía no hay change de OpenSpec: `openspec/changes/` solo tiene `archive/`.
- Resultado:
  - Rama `feat/calidad-h1-modelo`, creada desde `45cd850` (reflog:
    `branch: Created from HEAD` el 2026-10-25 23:10:37 -0300), sin commits
    propios y sin publicar (`git ls-remote --heads origin feat/calidad-h1-modelo`
    vacío). La creó el usuario fuera de esta conversación.
  - Punto de partida: `git status` limpio; línea base de 107 tests y 2 avisos
    de clippy (paso 2.7).
  - Siguiente paso según `CLAUDE.md` (regla 5): crear el change con
    `/opsx:propose` antes de tocar `src/`. Pendiente.
- Intervenciones: ninguna.
- Commit / PR: pendiente.

### 2026-10-25 · Paso 6 (aclaración) · Tabla de costo por hito y hora de inicio del Hito 1
- Pedido: agregar en Mediciones la tabla "Costo por hito (pasos 6 a 9)" y anotar
  la hora de inicio del Hito 1.
- Prompt o spec:
  ```
  Usá la skill roomrtc-bitacora para registrar el commit y el PR del paso 5
     (git log --oneline -5 y gh pr list --state merged --limit 2) y abrí el Hito 1.
     Además, agregá en Mediciones, después de la tabla de SonarQube Cloud, una
     tabla nueva "Costo por hito (pasos 6 a 9)" con las columnas: Hito | Sesiones |
     Tiempo de sesión | Tiempo total | Costo (USD) | Tokens | Modelo | Líneas +/-.
     Hora de inicio del Hito 1: <hh:mm>.
  ```
- Resultado:
  - El registro del commit y el PR del paso 5 y la apertura del Hito 1 ya
    estaban en las dos entradas anteriores, así que no se repiten.
    `git log --oneline -5` y `gh pr list --state merged --limit 2` dan la
    misma salida que figura en "Paso 5 (aclaración) · Commit y PR de 5.1 y 5.2".
  - Se agregó la tabla "Costo por hito (pasos 6 a 9)" en Mediciones, con una
    fila por hito y todas las celdas en "pendiente".
  - Hora de inicio del Hito 1: pendiente. El prompt trae el marcador `<hh:mm>`
    en lugar de la hora.
- Intervenciones: ninguna.
- Commit / PR: pendiente.

### 2026-10-25 · Paso 6 (aclaración) · Hora de inicio del Hito 1
- A pedido del usuario: el Hito 1 empezó el 2026-10-25 a las 23:25 (informado por el usuario; resuelve el pendiente de la entrada anterior). Los costos de la tabla "Costo por hito" se cargan al cerrar cada hito, con `/usage` y las líneas del PR.

### 2026-10-25 · Paso 6 · Explore del Hito 1 (tipos y firmas del módulo de calidad)
- Pedido: con `/opsx:explore`, proponer los tipos y las firmas del módulo de
  calidad del Hito 1 (sin red ni UI), con el reloj y los umbrales como
  parámetros, y decidir dónde va la función de pérdida por intervalo que se
  usa en el Hito 2.
- Prompt o spec: dos prompts, en orden. El primero fue el comando
  `/opsx:explore` con este argumento:
  ```
  /opsx:explore Hito 1 de docs/feature/test_aceptacion_calidad.md: módulo de
  calidad sin red ni UI. Mirá src/client/call/ y src/client/rtcp/ y proponé los
  tipos (QualitySample, QualityLevel, QualityThresholds, QualityTracker, error
  tipado) y las firmas, con el reloj y los umbrales como parámetros. Incluí
  dónde va la función de pérdida por intervalo para usarla en el Hito 2.
  ```
  ```
  1. Histéresis: opción (a). Cada nivel mejor necesita 3 muestras seguidas de ese
     mismo nivel; una muestra de otro nivel mejor arranca su propia racha, y una
     igual o peor la reinicia.
  2. Dejá explícito que on_sample también aplica el "sin datos": si pasaron
     stale_after desde el último reporte, la muestra nueva fija el nivel directo
     (1.9), sin histéresis.
  3. PerdidaFueraDeRango y ClockRateInvalido quedan, pero cubiertos en el
     escenario y el test del 1.8 como casos adicionales.
  4. De acuerdo con interval_fraction_lost en rtcp/packet.rs, con sus tests
     calidad_1_13 y calidad_1_14 en el módulo de tests de packet.rs.
  Registrá el explore del Hito 1 en la bitácora, con estas decisiones.
  ```
- Resultado:
  - Contexto relevado: `openspec list --json` → `"changes": []`;
    `openspec list --specs` → `rtcp-statistics requirements 12`. Claude leyó
    `src/client/call/mod.rs`, `src/client/rtcp/packet.rs` (`calc_fraction_lost`,
    `compute_dlsr`, `build_reception_reports`), `src/client/rtcp/rr.rs`
    (`RemoteRtcpStats`), `src/errors.rs` y `EngineEvent` (`rtc_engine.rs:64`).
  - Propuesta de Claude:
    - `src/client/call/quality.rs` (nuevo), sin dependencias de `rtcp/` ni
      de la UI, con:
      - `QualityError`: `RttNegativo`, `RttFueraDeRango`, `JitterFueraDeRango`,
        `PerdidaFueraDeRango` y `ClockRateInvalido`, con `Display` y
        `std::error::Error` como en `src/errors.rs`.
      - `QualityLevel`, ordenado `SinDatos < Buena < Regular < Mala`, con
        `peor()` (máximo, con `SinDatos` como neutro).
      - `QualityThresholds`, cuyo `Default` usa las constantes
        `QUALITY_LOSS_PCT`, `QUALITY_JITTER_MS`, `QUALITY_RTT_MS`,
        `QUALITY_HYSTERESIS_REPORTS` y `QUALITY_STALE_SECS`.
      - `QualitySample::new(loss_pct, jitter_ms, rtt_ms: Option<f64>) -> Result<_, QualityError>`,
        que valida los rangos de R5.
      - `loss_percent(u8) -> f64`, `jitter_ms(ticks, clock_rate) -> Result<f64, QualityError>`
        y `compact_rtt_ms(arrival, lsr, dlsr) -> Option<f64>`, que da `None`
        con LSR 0 y puede dar un valor negativo, que después se rechaza al
        validar.
      - `classify(&QualitySample, &QualityThresholds) -> QualityLevel`.
      - `QualityTracker` con `new(thresholds)`, `on_sample(&s, now)`,
        `level(now)` y `reset()`.
    - `interval_fraction_lost(expected_interval, received_interval) -> u8`
      (RFC 3550 A.3) en `src/client/rtcp/packet.rs`, al lado de
      `calc_fraction_lost`, que no cambia en el Hito 1. En el Hito 2,
      `build_reception_reports` la llama con los deltas de `expected_prior` y
      `received_prior`.
    - El reloj es `Duration` (tiempo desde un origen arbitrario) y no
      `Instant`, porque la regla 4 de `CLAUDE.md` prohíbe `Instant::now` en
      los tests y un `Instant` no se puede construir de otra manera.
    - Un tracker por sentido. La llamada muestra
      `envio.level(now).peor(recepcion.level(now))`, que arma el
      `QualityPanel` en el Hito 3.
  - Decisiones del usuario:
    1. Histéresis, opción (a): cada nivel mejor necesita 3 muestras seguidas
       de ese mismo nivel. Una muestra de otro nivel mejor arranca su propia
       racha, y una igual o peor la reinicia. Se descartó la (b), en la que
       una Regular solo reiniciaba la racha de Buena.
    2. `on_sample` también aplica el "sin datos": si pasó `stale_after` desde
       el último reporte, la muestra nueva fija el nivel directo (1.9), sin
       histéresis.
    3. `PerdidaFueraDeRango` y `ClockRateInvalido` se mantienen, cubiertos
       como casos adicionales en el escenario y el test del 1.8.
    4. `interval_fraction_lost` va en `rtcp/packet.rs`, y sus tests
       `calidad_1_13` y `calidad_1_14` van en el módulo de tests de `packet.rs`.
  - Para el Hito 2, Claude anotó dos cosas:
    - `RemoteRtcpStats` se construye con un literal de struct en 6 lugares
      (`thread.rs:492,549,678`, `peer.rs:815`, `video_threads.rs:252`,
      `audio_threads.rs:266`), y agregar `expected_prior` y `received_prior`
      los toca todos.
    - Como las métricas son `f64`, los tests tienen que comparar con
      tolerancia para no disparar `clippy::float_cmp`.
  - No se escribió código ni ningún artefacto de OpenSpec:
    `git status --short` solo muestra `docs/experimento/bitacora.md`, y
    `openspec list --json` sigue dando `"changes": []`. El change se arma
    con `/opsx:propose` (pendiente).
- Intervenciones: el usuario eligió la opción de histéresis y agregó tres
  decisiones (el "sin datos" en `on_sample`, la cobertura de los dos errores
  extra en el 1.8 y la ubicación de los tests 1.13 y 1.14).
- Commit / PR: pendiente.

### 2026-10-25 · Paso 6 · Hito 1, proponer: change call-quality-model
- Pedido: crear con `/opsx:propose` el change del Hito 1 (módulo de calidad sin
  red ni UI y pérdida por intervalo), usando las firmas y decisiones del explore.
- Prompt o spec: `/opsx:propose` con este argumento:
  ```
  /opsx:propose call-quality-model
  Módulo src/client/call/quality.rs con: conversión de fraction_lost a %, jitter
  a ms según el reloj RTP, RTT desde LSR/DLSR (Option si LSR es 0), validación de
  la muestra con QualityError, clasificación con los umbrales de
  spec_indicador_calidad.md (R1 a R8), histéresis de 3 reportes (cada nivel mejor
  necesita 3 muestras seguidas), "Sin datos" a los 5 s con reloj Duration, un
  tracker por sentido combinado con peor(), y constantes públicas de producción.
  En src/client/rtcp/packet.rs: interval_fraction_lost (RFC 3550 A.3), sin tocar
  calc_fraction_lost. Nada de red, hilos ni UI. Usá las firmas y decisiones del
  explore. Los scenarios son los criterios 1.1 a 1.14.
  ```
  Spec: `openspec/changes/call-quality-model/`, schema `spec-driven`. Contenido
  leído de los archivos del change:
  - Capability nueva `call-quality`. `rtcp-statistics` no se modifica.
  - 10 requisitos con SHALL:
    - pérdida en porcentaje (R3);
    - jitter en ms según el reloj del medio (R14);
    - RTT desde LSR y DLSR (R4);
    - validación de la muestra (R5);
    - clasificación por la peor métrica (R1, R2);
    - peor de los dos sentidos (R1);
    - cambio de nivel con histéresis (R6);
    - "Sin datos" por falta de reportes (R7);
    - umbrales de producción;
    - pérdida por intervalo (R8).
  - 14 escenarios GIVEN/WHEN/THEN, uno por criterio de 1.1 a 1.14. Cada uno
    lleva el nombre de su test (por ejemplo, `calidad_1_4_calcula_rtt_desde_lsr_y_dlsr`).
  - `design.md`, con 9 decisiones:
    - D1, firmas;
    - D2, reloj `Duration`;
    - D3, validación en `QualitySample::new`;
    - D4, orden de `QualityLevel`;
    - D5, clasificación;
    - D6, pseudocódigo del tracker;
    - D7, un tracker por sentido;
    - D8, `interval_fraction_lost` en `rtcp/packet.rs`;
    - D9, tests con tolerancia para `f64`.
  - `tasks.md`, con 16 tasks en 3 grupos: fase roja (1.1 a 1.5),
    implementación (2.1 a 2.7) y verificación (3.1 a 3.4), más un "Workflow
    follow-up" (roomrtc-verify, `/opsx:verify`, PR, SonarQube, bitácora y
    archive).
- Resultado:
  - `openspec new change "call-quality-model"` creó el change. Claude escribió
    `proposal.md`, `specs/call-quality/spec.md`, `design.md` y `tasks.md`, en
    ese orden.
  - `openspec validate call-quality-model --strict` → `Change 'call-quality-model' is valid`,
    exit 0. `openspec status` → `Progress: 4/4 artifacts complete`.
  - Claude agregó por su cuenta varias cosas y las señaló al presentar el change:
    - casos borde en 1.7 ("Sin datos" con "Regular" da "Regular") y en 1.14
      (0 esperados → 0; `u32::MAX` esperados y 0 recibidos → 255);
    - que se aceptan los límites exactos de R5 (RTT de 60 s, jitter de 10 s);
    - la task 2.7 (documentación con `///` y `cargo doc`), que no se había
      pedido.
  - No se tocó código de `src/`.
- Intervenciones: el primer envío del prompt llegó cortado: empezaba en
  "producción." y no traía el comando. Claude no arrancó con la parte que
  faltaba supuesta y pidió el prompt completo, y el usuario lo reenvió como
  `/opsx:propose`.
- Commit / PR: pendiente.

### 2026-10-25 · Paso 6 · Hito 1, revisar: revisión del change y /opsx:update
- Pedido: revisar `call-quality-model` contra `CLAUDE.md`, `docs/feature/` y
  las specs actuales, listando los problemas sin corregir, y después aplicar
  las decisiones con `/opsx:update`.
- Prompt o spec: tres prompts, en orden.
  ```
  Revisá el change call-quality-model contra CLAUDE.md, docs/feature/ y las specs
  actuales. Listá sin corregir: criterios 1.1 a 1.14 de test_aceptacion_calidad.md
  que no tengan scenario, scenarios que no se puedan testear sin red ni tiempo
  real, contradicciones con rtcp-statistics y tareas que toquen src/server/,
  hilos, red o UI.
  ```
  ```
  /opsx:update call-quality-model
  1. Requisito "Pérdida por intervalo": redactalo como cálculo disponible (dados
     esperados y recibidos del intervalo, SHALL devolver la fracción), sin afirmar
     que el RR lo usa. En design.md anotá que el Hito 2 lo adopta con un MODIFIED
     de "Envío periódico de RR y SR" de rtcp-statistics.
  2. En proposal.md anotá que, hasta el Hito 2, el evento RtcpStats sigue
     convirtiendo el jitter de audio con 90 kHz (R14 lo corrige ahí).
  3. En design.md: una línea sobre duplicados (cumulative_lost puede ser negativo
     y la fracción del intervalo se lleva a 0, ambos según RFC 3550) y otra que
     diga que la regla 2 de CLAUDE.md (entrada truncada) no aplica a
     QualitySample::new porque recibe números; los paquetes truncados se cubren
     en el criterio 2.7.
  4. Task 1.2: los cuerpos provisorios usan todo!(), para que los 14 tests fallen.
  5. Sacá la task 2.7 (documentación con /// y cargo doc).
  6. Fuera del change: en docs/feature/spec_indicador_calidad.md §4, cambiá
     "Instant o NTP compacto" por "Duration desde el inicio de la llamada".
  Después corré openspec validate call-quality-model --strict.
  ```
  ```
  Sí, aplicá las 6 revisiones con el ajuste de la 1.4 y corré
  openspec validate call-quality-model --strict.
  ```
- Resultado:
  - Revisión (Claude no corrigió nada en esta etapa). En las cuatro
    categorías pedidas:
    - Criterios sin escenario: ninguno. Seis escenarios agregan casos a su
      criterio: 1.6, 1.7, 1.8, 1.9, 1.10 y 1.14.
    - Escenarios que necesitan red o tiempo real: ninguno.
    - Tareas que tocan `src/server/`, hilos, red o UI: ninguna.
    - Contradicciones con `rtcp-statistics`: tres puntos, en la tabla de
      abajo.

    Además, Claude encontró otras tres diferencias con `CLAUDE.md` y
    `docs/feature/`, y una advertencia sobre la task 2.7, también en la tabla.
  - Hallazgos y decisión del usuario sobre cada uno:

    | # | Hallazgo | Decisión (cambio del `/opsx:update`) |
    |---|---|---|
    | 1 | El requisito "Pérdida por intervalo" dice que "el cliente" calcula la pérdida por intervalo, pero el RR sigue usando la acumulada; archivado así, contradice "Envío periódico de RR y SR" | Cambio 1: se redacta como cálculo disponible, y `design.md` (D8) anota que el Hito 2 lo adopta con un MODIFIED de ese requisito |
    | 2 | Jitter de audio: `rtcp-statistics` (Observación A) lo convierte con 90 kHz y `call-quality` exige 48 kHz; hasta el Hito 2 un mismo bloque daría dos valores en ms | Cambio 2: nota en `proposal.md` |
    | 3 | Duplicados: `cumulative_lost` puede ser negativo y la fracción del intervalo da 0; es coherente, pero no se explicaba | Cambio 3: una línea en `design.md` (D8) |
    | 4 | La regla 2 de `CLAUDE.md` pide un test con entrada truncada para cada validador nuevo, y `QualitySample::new` no lo tiene | Cambio 3: una línea en `design.md` (D3): no aplica, porque recibe números; los paquetes truncados se cubren en el 2.7 |
    | 5 | La task 1.2 no decía cómo fallan los cuerpos provisorios, y uno que devuelva 0 pasaría casos de 1.13 y 1.14 | Cambio 4: `todo!()` en la 1.2; Claude propuso, y el usuario aprobó, el mismo ajuste en la 1.4 |
    | 6 | La task 2.7 (`///` y `cargo doc`) es alcance que no se pidió | Cambio 5: se borra |
    | 7 | `spec_indicador_calidad.md` §4 dice "`Instant` o NTP compacto", y D2 eligió `Duration` | Cambio 6: §4 pasa a "`Duration` desde el inicio de la llamada" |

  - `/opsx:update`: Claude mostró el texto de cada revisión y escribió recién
    con la confirmación del usuario. Cambios aplicados:
    - `specs/call-quality/spec.md`: solo el texto del requisito "Pérdida por
      intervalo"; los escenarios 1.13 y 1.14 no cambian.
    - `design.md`: tres párrafos al final de D8 (adopción en el Hito 2 y
      duplicados) y de D3 (regla 2).
    - `proposal.md`: la nota del jitter de audio en What Changes.
    - `tasks.md`: `todo!()` en la 1.2 y la 1.4, y se borra la 2.7. Quedan 15
      tasks, sin renumerar, porque ninguna referenciaba a la 2.7.
    - `docs/feature/spec_indicador_calidad.md:55`: `git diff --stat` da 1
      inserción y 1 borrado.
  - `openspec validate call-quality-model --strict` → `Change 'call-quality-model' is valid`,
    exit 0. Se volvió a correr al registrar esta entrada, con el mismo resultado.
  - Estado del change: 10 requisitos, 14 escenarios (`grep -c` sobre la spec)
    y 15 tasks, ninguna marcada. Líneas por archivo (`wc -l`): `proposal.md` 47,
    `spec.md` 152, `design.md` 156, `tasks.md` 33.
- Intervenciones: el usuario decidió qué hacer con cada hallazgo, dictó los 6
  cambios y aprobó el ajuste extra de la task 1.4.
- Commit / PR: pendiente (`openspec/changes/call-quality-model/` sin
  seguimiento; `docs/feature/spec_indicador_calidad.md` modificado).

### 2026-10-26 · Paso 6 · Hito 1, tests en rojo (tasks 1.1 a 1.5)
- Pedido: con `/opsx:apply`, hacer solo el grupo de tests del change
  `call-quality-model`: un test por criterio de 1.1 a 1.14, con tipos y firmas
  que compilen pero sin lógica, y mostrar que los 14 fallan por aserción.
- Prompt o spec: tres prompts, en orden. El primero fue el comando
  `/opsx:apply` con este argumento:
  ```
  /opsx:apply call-quality-model
  Hacé solo el grupo de tareas de tests: un test por criterio 1.1 a 1.14, con el
  nombre calidad_1_M_<descripcion>, en el módulo de tests de
  src/client/call/quality.rs. Para que compile, creá solo los tipos y las firmas
  de la propuesta con cuerpos mínimos que devuelvan valores por defecto, sin
  lógica. Corré cargo test calidad_1_ y mostrame que fallan por aserciones (no
  por errores de compilación). Después pará.
  ```
  ```
  1a y 2a. Actualizá las tasks 1.2 y 1.4 como propusiste (valores por defecto,
  constantes en 0 hasta la task 2.5) y ejecutá las tasks 1.1 a 1.5. Mostrame la
  salida de cargo test calidad_1_ con los 14 fallando por aserción y pará.
  ```
  ```
  Usá la skill roomrtc-bitacora para registrar la etapa tests en rojo del Hito 1:
  la salida de cargo test calidad_1_ (14 fallan por aserción), los 107 que siguen
  pasando, las tasks 1.1 a 1.5, y los hashes de la propuesta (<hash>) y de los
  tests en rojo (<hash>). Incluí como intervención que el primer /opsx:apply se
  frenó porque mi prompt no coincidía con el change, y que elegí 1a y 2a.
  ```
  Spec: `openspec/changes/call-quality-model/`, tasks 1.1 a 1.5 de `tasks.md`.
- Resultado:
  - Primer `/opsx:apply`: `openspec instructions apply` → `state: ready`,
    0/15 tasks. Claude no escribió código y se detuvo por dos diferencias
    entre el prompt y el change:
    1. El prompt ponía los 14 tests en `quality.rs`, pero la task 1.4 y D8
       ponen `interval_fraction_lost`, `calidad_1_13` y `calidad_1_14` en
       `rtcp/packet.rs`. Opciones: (a) respetar el change o (b) mover todo a
       `quality.rs` con un `/opsx:update`.
    2. El prompt pedía cuerpos con valores por defecto (fallan por aserción),
       pero las tasks 1.2 y 1.4 decían `todo!()` (fallan por panic). Opciones:
       (a) valores por defecto, actualizando las tasks, o (b) `todo!()`.
       Claude comprobó antes que, con valores por defecto, cada uno de los 14
       tests tiene al menos una aserción que falla, siempre que las constantes
       de producción queden en 0. Si no, `calidad_1_12` pasaría desde el
       principio.
  - `tasks.md`: la 1.2 pasó a "cuerpos provisorios que devuelven valores por
    defecto, para que los 14 tests fallen por aserción; las constantes de
    producción y `QualityThresholds::default()` quedan en 0 hasta la task
    2.5". La 1.4 pasó a "un cuerpo que devuelve 0 (valor por defecto, para
    que falle por aserción)".
  - Tasks 1.1 a 1.5:
    - 1.1: `.claude/fase-roja` ya existía (creado el 2026-10-26 a las 00:16,
      no por Claude). `git check-ignore -v` → `.gitignore:27:.claude/fase-roja`.
    - 1.2: `src/client/call/quality.rs` con los tipos, constantes y firmas de
      D1, todas las constantes en 0 y `QualityThresholds` con
      `derive(Default)`. Se registró con `pub mod quality;` en
      `src/client/call/mod.rs`. `cargo build` →
      `Finished 'dev' profile [unoptimized + debuginfo] target(s) in 1m 16s`, exit 0.
      `QualityTracker` tiene por ahora solo `thresholds` y `level`; `racha` y
      `last_report` se agregan en la 2.4, para no generar avisos de `dead_code`.
    - 1.3: los 12 tests `calidad_1_1` a `calidad_1_12` en el módulo `tests`
      de `quality.rs`, con los umbrales del Background explícitos, reloj
      `Duration` y comparación de `f64` con tolerancia.
    - 1.4: `interval_fraction_lost` (devuelve 0) y el módulo `packet_tests`
      con `calidad_1_13` y `calidad_1_14` en `src/client/rtcp/packet.rs`.
      `git diff --stat`: 25 inserciones y 0 borrados, así que
      `calc_fraction_lost` y los tests comentados no se tocaron.
    - 1.5: ver los tres resultados que siguen.
  - `cargo test calidad_1_` (exit 101). Salida completa:
    `docs/experimento/salidas/paso-6-hito1-fase-roja-cargo-test-calidad.txt`.
    ```
    test result: FAILED. 0 passed; 14 failed; 0 ignored; 0 measured; 107 filtered out; finished in 0.01s
    ```
    Los 14 fallan por aserción:
    - 11 dan `assertion \`left == right\` failed` o `assertion failed: matches!(...)`.
    - `calidad_1_1`, `calidad_1_2` y `calidad_1_4` son `assert!` con mensaje
      propio, que muestra el valor obtenido (`0`, `video: 0` y `None`).

    La salida no tiene `not yet implemented`, `expect`, `error[` ni warnings.
  - `cargo test -- --skip calidad_` (exit 0). Salida completa:
    `docs/experimento/salidas/paso-6-hito1-fase-roja-cargo-test-skip-calidad.txt`.
    ```
    test result: ok. 107 passed; 0 failed; 0 ignored; 0 measured; 14 filtered out; finished in 0.70s
    ```
  - `cargo test calidad_ -- --list` → 14 tests. `cargo clippy --all-targets`
    → solo los 2 avisos de la línea base (`for_kv_map` y `sort_by_key` /
    `unnecessary_sort_by`).
  - `openspec instructions apply` después de marcar las tasks → 5/15.
- Intervenciones:
  - El primer `/opsx:apply` se frenó antes de escribir código, porque el
    prompt no coincidía con el change en dos puntos (ubicación de los tests
    1.13 y 1.14, y `todo!()` contra valores por defecto). El usuario eligió
    1a (respetar el change: 1.13 y 1.14 en `packet.rs`) y 2a (valores por
    defecto, con las tasks 1.2 y 1.4 actualizadas).
  - El prompt de registro traía `<hash>` en lugar de los hashes. Claude los
    tomó de `git log`: los dos commits los hizo el usuario fuera de Claude,
    con los mensajes de la propuesta y de los tests en rojo.
- Commit / PR:
  - Propuesta: `3fe926a docs: propuesta call-quality-model` (2026-10-25
    23:58:14 -0300). Incluye el change, la línea de `spec_indicador_calidad.md`
    y la bitácora hasta la entrada de revisar. Está publicado:
    `git ls-remote --heads origin feat/calidad-h1-modelo` → 3fe926a.
  - Tests en rojo: `bc7b250 test: tests de aceptación del hito 1 (en rojo)`
    (2026-10-26 00:44:26 -0300), con `tasks.md`, `call/mod.rs`, `quality.rs`
    y `packet.rs`. Todavía no está en `origin`.
  - Sin PR. Las dos salidas de `docs/experimento/salidas/paso-6-hito1-*` y
    esta entrada quedan sin commitear.
  - El campo "Commit / PR" de las entradas "Hito 1, proponer" y "Hito 1,
    revisar" debe leerse como 3fe926a. Esas entradas no se modificaron.

### 2026-10-26 · Paso 6 · Hito 1, correcciones del code review
- Pedido: correr `/code-review` sobre la rama del Hito 1, clasificar los 8
  hallazgos y corregir en este change los que corresponden (1, 2, 3, 7 y 8),
  pasando primero por OpenSpec y por una fase roja. Los demás quedan como
  pendientes del Hito 2 (4 y 5) y del Hito 3 (6).
- Prompt o spec: tres prompts, en orden. El primero fue el comando, sin
  argumentos (corrió en segundo plano):
  ```
  /code-review
  ```
  ```
  Clasificación del code review:
  - Arreglar ahora: 1, 2, 3, 7 y 8.
  - Dejar para el Hito 2: 4 y 5 (anotalos en la bitácora como pendientes del Hito 2).
  - Dejar para el Hito 3: 6 (validar los umbrales al leerlos de config/client.config).

  Para el 1 elegí la tolerancia: los RTT negativos de menos de 1 ms se toman como 0;
  los negativos reales siguen rechazándose con RttNegativo (el 1.8 no cambia).
  1. /opsx:update call-quality-model: agregá esto al requisito de RTT con un caso
     en el escenario de 1.4 (RTT de -0,5 ms → 0 ms), y al de validación que un RTT
     muy grande da RttFueraDeRango y no RttNegativo (caso extra en 1.8). Anotá en
     design.md la tolerancia y el criterio para distinguir negativo de enorme.
  2. En los tests calidad_1_4, calidad_1_8 y calidad_1_11 agregá primero los casos
     que reproducen 1, 2 y 3 (para el 3: un now anterior al último reporte no
     achica la ventana de 5 s). Corré cargo test calidad_1_ y mostrame que fallan.
  3. Después corregí 1, 2, 3, 7 y 8, y mostrame cargo test (121 en verde).
  4. En docs/feature/spec_indicador_calidad.md, R5: aclará la tolerancia de
     menos de 1 ms.
  ```
  ```
  Sí, aplicá las revisiones. Acepto el 7 como comentario: el min(255) se queda,
  explicando que con 0 recibidos el resultado da 256. Después seguí con el resto:
  tasks 4.1 a 4.5 (tests en rojo, correcciones, verificaciones), la aclaración de
  R5 en docs/feature/spec_indicador_calidad.md y los pendientes del Hito 2 y del
  Hito 3 en la bitácora. En la bitácora anotá también que el hallazgo 7 del code
  review fue un falso positivo y cómo se detectó.
  ```
  Spec: `openspec/changes/call-quality-model/`, revisado con `/opsx:update`:
  - `specs/call-quality/spec.md`:
    - RTT desde LSR y DLSR: un negativo de menos de 1 ms vale 0 ms.
    - Validación de la muestra: una diferencia de más de 60 s da
      `RttFueraDeRango`, aunque leída con signo parezca negativa.
    - Sin datos: un reloj anterior no achica la ventana.
    - Casos nuevos en los escenarios 1.4, 1.8 y 1.11.
  - `design.md`:
    - D3: criterio para distinguir negativo de enorme y tolerancia de 1 ms.
    - D6: `last_report = max(last_report, now)`.
    - D8: por qué hace falta el `min(255)`.
    - Riesgos: los pendientes de los hallazgos 4, 5 y 6.
  - `tasks.md`: sección nueva "4. Correcciones del code review" (4.1 a 4.5).
  - `proposal.md`: tolerancia de 1 ms en la línea del RTT.
- Resultado:
  - `/code-review` informó 8 hallazgos sobre `quality.rs` y `packet.rs`:

    | # | Hallazgo | Decisión |
    |---|---|---|
    | 1 | Un RTT apenas negativo (redondeo de DLSR en loopback o LAN) hace rechazar la muestra entera | Corregido: tolerancia de 1 ms |
    | 2 | Con el paso a `i32`, una diferencia de 0x8000_0000 o más da `RttNegativo` en vez de `RttFueraDeRango` | Corregido: criterio de 60 s en módulo |
    | 3 | `on_sample` guarda `last_report = now` aunque `now` sea anterior al último | Corregido: `max(last_report, now)` |
    | 4 | `calc_fraction_lost`, todavía en uso, puede desbordar si `highest_seq < base_seq` | Pendiente del Hito 2 |
    | 5 | Conversión de jitter a ms duplicada en `thread.rs` (líneas 514, 519 y 571), sin guarda de `clock_rate` 0 | Pendiente del Hito 2 |
    | 6 | `QualityThresholds` no valida buena ≤ mala ni rechaza NaN | Pendiente del Hito 3 |
    | 7 | El `.min(255)` de `interval_fraction_lost` sería código muerto | Falso positivo: se deja y se comenta |
    | 8 | El comentario de documentación de `QualityTracker` queda partido por el `#[derive]` | Corregido |

  - `/opsx:update`: Claude mostró las revisiones y escribió recién con la
    confirmación del usuario. La primera corrida de
    `openspec validate call-quality-model --strict` dio exit 1 con
    `[WARNING] ... "RTT desde LSR y DLSR": Requirement text is very long (>500 characters)`.
    Claude acortó el requisito, llevando el detalle del criterio a D3, y la
    segunda corrida dio `Change 'call-quality-model' is valid`.
  - Task 4.1, fase roja (con `.claude/fase-roja`): `cargo test calidad_1_` →
    `test result: FAILED. 11 passed; 3 failed`. Salida completa:
    `docs/experimento/salidas/paso-6-hito1-review-fase-roja.txt`.
    - `calidad_1_4`: `left: Some(-0.48828125)` / `right: Some(0.0)` (hallazgo 1).
    - `calidad_1_8`: `RttNegativo(-32768000.0)` donde se esperaba `RttFueraDeRango` (hallazgo 2).
    - `calidad_1_11`: `left: SinDatos` / `right: Buena` (hallazgo 3).
  - Tasks 4.2 a 4.4, en `src/client/call/quality.rs` y `src/client/rtcp/packet.rs`:
    - `compact_rtt_ms`: con las constantes `MAX_RTT_COMPACT` y
      `RTT_NEGATIVE_TOLERANCE_MS`, aplica el criterio de D3 y la tolerancia.
    - `on_sample`: guarda el máximo entre el último reporte y `now`.
    - `#[derive]` movido debajo del comentario de `QualityTracker`.
    - Comentario del `min(255)`.
  - Task 4.5 (sin `.claude/fase-roja`):
    - `cargo test`: `test result: ok. 121 passed; 0 failed`. Salida:
      `docs/experimento/salidas/paso-6-hito1-review-cargo-test.txt`.
    - `cargo fmt --all -- --check`: exit 0.
    - `cargo clippy --all-targets`: los 2 avisos de la línea base
      (`sort_by_key` y "iterate on a map's values").
    - `cargo clippy --lib --bins -- -D clippy::unwrap_used -D clippy::expect_used`:
      exit 0.
    - `cargo test calidad_ -- --list`: 14 nombres válidos.
    - Sin palabras prohibidas en `quality.rs`.
    - `git diff --stat v0.1.0-baseline -- src/server/`: vacío.
    - Archivos de `src/` modificados desde la línea base: `call/mod.rs`,
      `call/quality.rs` y `rtcp/packet.rs`.
    - `cargo valgrind test --lib`: `121 passed; 0 failed`, sin errores ni
      fugas informados. Salida:
      `docs/experimento/salidas/paso-6-hito1-review-cargo-valgrind.txt`.
    - `openspec validate call-quality-model --strict`: válido.
  - `docs/feature/spec_indicador_calidad.md`, R5: se agrega que un RTT negativo
    de menos de 1 ms se toma como 0 ms y que uno de 1 ms o más se descarta.
  - Efecto lateral: después de `cargo test`, `git status` mostraba
    `D test_credentials.csv`. El archivo lo usan los tests de
    `src/server/storage.rs` (`CREDENTIALS_FILE`), y Claude lo restauró con
    `git checkout -- test_credentials.csv`. Que esos tests lo borren al
    terminar es una inferencia que no se verificó en el código.
  - Pendientes para el Hito 2:
    - Hallazgo 4: `calc_fraction_lost` (`src/client/rtcp/packet.rs`) calcula
      `highest_seq - base_seq + 1` y `lost * 256` en `u32` sin protección. Puede
      entrar en panic en debug si `highest_seq < base_seq`. Hay que
      reemplazarlo por `interval_fraction_lost` con `expected_prior` y
      `received_prior`.
    - Hallazgo 5: `thread.rs` convierte el jitter a ms por su cuenta (líneas
      514, 519 y 571, según el code review), sin guarda de `clock_rate` 0 y
      con 90 kHz fijo como respaldo. Hay que usar `quality::jitter_ms`.
  - Pendiente para el Hito 3: hallazgo 6. Validar `QualityThresholds` al leerlo
    de `config/client.config`: buena ≤ mala y sin NaN.
- Intervenciones:
  - El usuario clasificó los 8 hallazgos y eligió la tolerancia de 1 ms.
  - **El hallazgo 7 del code review fue un falso positivo.** El reviewer
    sostuvo que la salida temprana garantizaba `lost < expected`, así que
    `(lost << 8) / expected` nunca pasaría de 255. Claude lo detectó al leer
    `interval_fraction_lost` durante `/opsx:update`, antes de proponer las
    revisiones. La salida temprana es `received >= expected`, así que con 0
    recibidos queda `lost == expected` y el cociente da 256, que como `u8`
    sería 0. Además, el escenario 1.14 (`u32::MAX` esperados y 0 recibidos →
    255) depende de ese `min`, así que quitarlo habría roto `calidad_1_14`.
    El usuario aceptó dejar el `min(255)` con un comentario.
  - La validación estricta obligó a acortar el requisito de RTT (ver Resultado).
- Commit / PR: pendiente (sin commit).

### 2026-10-26 · Paso 6 · Hito 1, verificar: implementación, /opsx:verify y roomrtc-verify
- Pedido: dejar registrada la implementación del Hito 1 (commits 1ef03c6 y
  f0ba3b4) y su verificación final con `/opsx:verify`, `/diff` y la skill
  `roomrtc-verify`, después de las correcciones del code review (e95d5fd),
  con la cobertura antes y después de `quality.rs`.
- Prompt o spec:
  - Prompts de la implementación (1ef03c6) y de los casos límite y la
    cobertura (f0ba3b4): pendiente. Fueron de otra sesión y no están en esta
    conversación.
  - Prompts de esta sesión, en orden. `/diff` es un comando local de Claude
    Code, sin texto propio.
  ```
     /opsx:verify call-quality-model
  ```
  ```
  /diff
  ```
  ```
     Verificá el hito 1 con la skill roomrtc-verify
  ```
  ```
  Usá la skill roomrtc-bitacora para registrar la etapa verificar del Hito 1:
     el /opsx:verify final, el resultado de /diff y de roomrtc-verify, los commits
     de implementación 1ef03c6 y f0ba3b4 y el de correcciones, las salidas
     grupo3-* y llvm-cov-* (con la cobertura antes y después de quality.rs), y como
     observación que los tests del servidor borran test_credentials.csv en cada
     corrida (preexistente, fuera de alcance).
  ```
  Spec: `openspec/changes/call-quality-model/`. Son 10 requisitos ADDED de la
  capability `call-quality`, con 14 escenarios (1.1 a 1.14), y 20 tasks en
  4 grupos:
  - fase roja (1.1 a 1.5);
  - implementación (2.1 a 2.6);
  - verificación (3.1 a 3.4);
  - correcciones del code review (4.1 a 4.5).
- Resultado:
  - Implementación, `1ef03c6 feat: modelo de calidad de la llamada (hito 1)`
    (2026-10-26 00:57:52 -0300). `git show --stat`: 9 archivos, 845
    inserciones y 31 borrados.
    - Código: `quality.rs` (+158/−) y `packet.rs` (+14/−).
    - `tasks.md` y la bitácora.
    - Las salidas `paso-6-hito1-verde-cargo-test-calidad.txt`,
      `paso-6-hito1-verde-cargo-test.txt` y
      `paso-6-hito1-verify-cargo-valgrind.txt`.
  - Casos límite y cobertura, `f0ba3b4 test: casos límite de la validación y
    cobertura del hito 1` (2026-10-26 01:08:53 -0300). `git show --stat`: 3
    archivos, 45 inserciones y 25 borrados.
    - `quality.rs`: tests nuevos.
    - `spec.md`: se agregó al escenario 1.8 el caso "una muestra con RTT de
      60 s y otra con jitter de 10 s, con el resto de las métricas válidas,
      se aceptan".
    - `tasks.md`: las tasks 3.1 a 3.4 pasaron a `[x]`.
  - Salidas de la verificación del grupo 3:
    - `docs/experimento/salidas/paso-6-hito1-grupo3-cargo-test.txt`
      (2026-10-26 01:03:26):
      `test result: ok. 121 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.70s`,
      `# exit: 0`.
    - `docs/experimento/salidas/paso-6-hito1-grupo3-cargo-valgrind.txt`
      (01:03:37):
      `test result: ok. 121 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 10.76s`,
      `# exit: 0 · 13 s`.
  - Cobertura con `cargo llvm-cov --lib --summary-only`. La corrida "antes"
    es de 2026-10-26 00:59:49 (`# exit: 0 · 24 s`) y la "después" de 01:04:12
    (`# exit: 0 · 36 s`). Por la hora, "antes" corresponde a 1ef03c6 y
    "después" a los tests que entraron en f0ba3b4, aunque esta asociación es
    una inferencia. Salidas:
    `docs/experimento/salidas/paso-6-hito1-llvm-cov-antes.txt` y
    `docs/experimento/salidas/paso-6-hito1-llvm-cov-despues.txt`.

    | Archivo | Regiones (antes → después) | Funciones | Líneas |
    |---|---|---|---|
    | `client/call/quality.rs` | 91.46% (38 sin cubrir de 445) → 98.43% (8 de 510) | 85.71% (5 de 35) → 100.00% (0 de 36) | 91.12% (23 de 259) → 99.64% (1 de 278) |
    | `client/rtcp/packet.rs` | 30.26% → 30.26% | 30.77% → 30.77% | 22.37% → 22.37% |
    | TOTAL (lib) | 39.87% → 40.36% | 48.12% → 49.02% | 36.77% → 37.15% |

    Contra la línea base (34.99 % de líneas, paso 2.7), la cobertura de
    líneas de la lib sube a 37.15 %. La de `packet.rs` no cambia, porque el
    archivo tiene mucho código previo sin tests.
  - Correcciones del code review, `e95d5fd fix: hallazgos del code review del
    hito 1` (2026-10-26 01:25:45 -0300): 15 archivos, 1196 inserciones y 17
    borrados. Detalle en la entrada "Hito 1, correcciones del code review".
  - `/opsx:verify call-quality-model`:
    - `openspec instructions apply` → `state: all_done`, 20/20 tasks y 0
      pendientes.
    - Los 10 requisitos tienen implementación y los 14 escenarios tienen su
      test con el nombre exacto.
    - D1, D3, D6, D8 y D9 coinciden con el código. La condición de
      `compact_rtt_ms` equivale a la de D3.
    - Resultado: 0 CRITICAL, 0 WARNING, 0 SUGGESTION. "All checks passed.
      Ready for archive."
  - `/diff`: no mostró el diff. Salida: `Resize your terminal to at least 110
    columns to show the diff panel`.
  - `roomrtc-verify`, sobre e95d5fd con el árbol limpio y base `v0.1.0-baseline`:
    veredicto **listo para cerrar**.
    - `cargo test`: exit 0,
      `test result: ok. 121 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.61s`.
    - `cargo clippy --all-targets`: exit 0, con los 2 avisos de la línea base
      (`video_jitter_buffer.rs:268:24` y `ice/agent.rs:103:9`).
    - `cargo fmt --all -- --check`: exit 0.
    - Tests existentes: base 107, actual 107, `comm -23` vacío.
    - `#[ignore]`: ninguno en el diff de `src/`. Las 5 coincidencias del grep
      son texto de skills y de la bitácora, y `--ignored` no lista nada.
    - Tests debilitados: ninguno. `git diff v0.1.0-baseline -- src` tiene 549
      inserciones y 0 borrados, en `call/mod.rs`, `call/quality.rs` y
      `rtcp/packet.rs`.
    - `calidad_1_`: `test result: ok. 14 passed; 0 failed`. Hay un test por
      criterio de 1.1 a 1.14 y todos los nombres son válidos.
  - Observación, preexistente y fuera de alcance: los tests de
    `src/server/storage.rs` usan `test_credentials.csv`, que está versionado
    (`CREDENTIALS_FILE`, línea 10), y su limpieza lo borra con
    `fs::remove_file` (línea 118). Como los tests corren en paralelo, el
    archivo puede quedar borrado al terminar `cargo test`:
    - En esta sesión pasó una vez: `git status` mostró
      `D test_credentials.csv` y Claude lo restauró con `git checkout`.
    - En la corrida de `roomrtc-verify`, `git status` quedó limpio.

    No se verificó que ocurra en cada corrida. Depende del orden de los
    tests. No se toca porque `src/server/` está fuera de alcance (regla 3 de
    `CLAUDE.md`).
- Intervenciones: el usuario hizo los commits 1ef03c6, f0ba3b4 y e95d5fd
  fuera de Claude y pidió `/diff`, que no se pudo mostrar por el ancho de la
  terminal.
- Commit / PR: 1ef03c6, f0ba3b4 y e95d5fd, sin publicar
  (`git ls-remote --heads origin feat/calidad-h1-modelo` → 3fe926a). PR
  pendiente. Esta entrada queda sin commitear.

### 2026-10-26 · Paso 6 (aclaración) · Prompts de 1ef03c6 y f0ba3b4, y cobertura
- Pedido: completar dos pendientes de la entrada "Hito 1, verificar". Uno son
  los prompts de 1ef03c6 y f0ba3b4, a buscar en las sesiones anteriores. El
  otro es la confirmación de qué código mide cada salida de llvm-cov.
- Prompt o spec:
  ```
  1. Los prompts de 1ef03c6 y f0ba3b4 buscalos vos en las sesiones anteriores de
     este proyecto (~/.claude/projects/, .jsonl) y agregalos en una aclaración.
  2. 

  Confirmo: "antes" (00:59) mide 1ef03c6 y "después" (01:04) mide el código que
  quedó en f0ba3b4 (commiteado a las 01:08). Cobertura de quality.rs: líneas
  91,12 % → 99,64 %, funciones 85,71 % → 100 % (35 → 36, 5 → 0 sin ejecutar).
  Los archivos pesan igual por casualidad: el diff muestra la diferencia y el
  resto es el orden de los tests. Registralo, y buscá los prompts de 1ef03c6 y
  f0ba3b4 en las sesiones anteriores (~/.claude/projects/).

  .
  3. El push, el PR, SonarQube, el costo y el archive vienen ahora, en ese orden;
     el commit de esta entrada va con el del archive.
  ```
- Resultado:
  - Prompts encontrados en la sesión `949db29a-1756-499a-b238-fcfdf3a597fe`,
    extraídos de su `.jsonl` con `jq`. Las horas están en hora local
    (−0300); el `.jsonl` las guarda en UTC.
  - **1ef03c6 (implementación, commit a las 00:57:52)**, tres prompts en orden:
    - 00:49:00
      ```
      Sí, volvé a crear .claude/fase-roja. Queda hasta que pasen los 14 tests
      calidad_1_ (fin de la implementación); ahí lo borro yo.
      ```
    - 00:49:55
      ```
      Seguí con los grupos de tareas de implementación de call-quality-model, de a
      uno. Después de cada grupo corré cargo test calidad_1_ y cargo test, y tildá
      las tareas hechas en tasks.md
      ```
    - 00:54:11, sin argumentos:
      ```
      /opsx:verify
      ```
      Ese verify dio:
      - 4 CRITICAL: las tasks 3.1 a 3.4 sin tildar, aunque ya cumplían su
        verificación.
      - 1 WARNING: los límites de R5 (RTT de 60 s, jitter de 10 s) sin test.
      - 2 SUGGESTION: código público sin test (`Display` de
        `QualityError`, getters de `QualitySample` y `reset`), y las tildes
        de los mensajes de `QualityError`.
  - **f0ba3b4 (casos límite y cobertura, commit a las 01:08:53)**, tres
    prompts en orden:
    - 00:58:31
      ```
      1. WARNING: agregá al escenario de 1.8 (spec del change) y a su test
         calidad_1_8 los dos valores límite como casos aceptados: RTT de 60 s y
         jitter de 10 s. Usá /opsx:update para el escenario.
      2. SUGGESTION 1: medí la cobertura de quality.rs con cargo llvm-cov --lib.
         Cubrí lo que falte dentro de los tests existentes, sin crear tests nuevos:
         Display de QualityError en el test de 1.8, y reset en el de 1.11 (que vuelva
         a "Sin datos"). Mostrame la cobertura antes y después.
      3. Ejecutá el grupo 3 de tasks (3.1 a 3.4) y tildalas.
      Al final corré cargo test (tiene que dar 121 en verde) y
      openspec validate call-quality-model --strict.
      ```
    - 01:01:49
      ```
      Sí, aplicá la revisión 1 en la spec. Después, como continuación del apply:
      - En calidad_1_8: los dos casos límite aceptados, verificando con los getters
        de QualitySample que la muestra guarda esos valores (así quedan cubiertos),
        y el Display de QualityError en los casos rechazados.
      - En calidad_1_11: que reset vuelva a "Sin datos".
      - Ejecutá y tildá las tasks 3.1 a 3.4.
      Al final: cargo test (121 en verde), cargo llvm-cov --lib (cobertura de
      quality.rs después, comparada con el 91,12 % de antes) y
      openspec validate call-quality-model --strict.
      ```
    - 01:06:05
      ```
      /opsx:verify call-quality-model
      ```
      Ese verify dio 0 CRITICAL, 0 WARNING y 1 SUGGESTION: las tildes de los
      mensajes de `QualityError`, que no se pidieron.
  - Cobertura, confirmada por el usuario:
    - `paso-6-hito1-llvm-cov-antes.txt` (00:59:49) mide el código de 1ef03c6.
      La corrida es del primer paso del prompt de las 00:58:31.
    - `paso-6-hito1-llvm-cov-despues.txt` (01:04:12) mide el código que quedó
      en f0ba3b4, commiteado a las 01:08:53.
    - En `quality.rs`, las líneas pasan de 91,12 % a 99,64 % y las funciones
      de 85,71 % a 100 %: de 35 funciones con 5 sin ejecutar a 36 con 0 sin
      ejecutar.
    - Las dos salidas tienen 182 líneas cada una por casualidad. La
      diferencia está en el diff entre ellas, y el resto de las líneas cambia
      solo por el orden de los tests.
  - Plan que informó el usuario para los pasos siguientes, en orden: push, PR,
    SonarQube Cloud, costo del Hito 1 y archive. Esta entrada y la anterior se
    commitean junto con el archive.
- Intervenciones: el usuario confirmó a qué código corresponde cada medición
  de cobertura y fijó el orden de los pasos que siguen.
- Commit / PR: pendiente (va con el commit del archive).

### 2026-10-26 · Paso 6 · Hito 1, cierre: archive y resumen del hito
- Pedido: archivar `call-quality-model` sincronizando su spec y cerrar el
  Hito 1 en la bitácora. Hay que completar lo que falta de cada etapa:
  tiempos, `/opsx:update`, bloqueos del hook, issues de los `/opsx:verify`,
  code review, cierre de la VM, cobertura, archive y reglas nuevas de
  `CLAUDE.md`. También hay que ampliar la observación sobre
  `test_credentials.csv`.
- Prompt o spec: tres prompts, en orden. El primero se interrumpió y se volvió
  a enviar igual.
  ```
  /opsx:archive call-quality-model
  ```
  ```
  /opsx:archive call-quality-model
  ```
  ```
  Usá la skill roomrtc-bitacora para cerrar el Hito 1: completá lo que falte de
  cada etapa (tiempos, /opsx:update usados y por qué, bloqueos del hook, issues de
  los /opsx:verify, los 8 hallazgos del code review y su clasificación, el falso
  positivo, el cierre inesperado de la VM, la cobertura de quality.rs antes y
  después, el archive y su commit, reglas nuevas en CLAUDE.md si hubo). Sumá a la
  observación de test_credentials.csv que los tests también lo modifican.
  ```
  Spec: `openspec/changes/archive/2026-10-26-call-quality-model/`, con 10
  requisitos ADDED de `call-quality` y 14 escenarios. Ahora sincronizada en
  `openspec/specs/call-quality/spec.md`.
- Resultado:
  - **Archive.**
    - Primer `/opsx:archive` (01:41:01): se verificó que los 4 artefactos
      estuvieran en `done`, las tareas en 20/20 y no hubiera
      `operationGuidance`. El usuario eligió "Sincronizar ahora". La
      corrida se interrumpió a las 01:42:14, después de leer las reglas de
      specs y antes de escribir nada.
    - Segundo `/opsx:archive` (01:42:58): la rama todavía no estaba en
      `origin`, y Claude avisó que eso no seguía el orden pactado (push, PR,
      SonarQube y costo antes del archive). El usuario eligió "Sincronizar y
      archivar".
    - La sync creó `openspec/specs/call-quality/spec.md` a partir del delta,
      con el título `# call-quality Specification`. El `diff` con el delta
      solo muestra el título y `## ADDED Requirements` → `## Requirements`;
      quedaron 10 requisitos y 14 escenarios.
      `openspec validate --specs --strict` → `Totals: 2 passed, 0 failed`
      (`call-quality` y `rtcp-statistics`).
    - El change se movió a `openspec/changes/archive/2026-10-26-call-quality-model/`,
      con su `.openspec.yaml`. `openspec list --json` → `"changes": []`.
    - Commit `673916a docs: archiva call-quality-model` (2026-10-26
      01:49:58 -0300), del usuario. Tiene 7 archivos y 390 inserciones: la
      bitácora (+225, entradas "verificar" y "aclaración"), el movimiento del
      change al archivo y la spec principal nueva (+165).
  - **Tiempos por etapa**, en hora local, sacados de los `.jsonl` de las
    sesiones `949db29a` (23:25:08 a 01:06:45) y `8fe1408a` (01:09:07 a
    01:50) y de los commits:

    | Etapa | Desde | Hasta | Fin marcado por |
    |---|---|---|---|
    | Apertura del hito y registro del paso 5 | 23:25:08 | 23:29 | prompt de la hora de inicio |
    | Explore | 23:31:55 | 23:40 | registro del explore |
    | Proponer | 23:41:08 | 23:47 | primer prompt (cortado) hasta la revisión |
    | Revisar y `/opsx:update` | 23:47:52 | 23:58:14 | commit 3fe926a |
    | Tests en rojo | 00:18:35 | 00:44:26 | commit bc7b250 |
    | Implementación | 00:49:55 | 00:57:52 | commit 1ef03c6 |
    | Verify, casos límite y cobertura | 00:54:11 | 01:08:53 | commit f0ba3b4 |
    | Code review | 01:09:13 | 01:12:03 | resultado (169 951 ms; 3 herramientas; 69 819 tokens del subagente) |
    | Correcciones del code review | 01:14:51 | 01:25:45 | commit e95d5fd |
    | Verificar | 01:25:59 | 01:40:00 | último hook Stop antes del archive |
    | Archive | 01:41:01 | 01:49:58 | commit 673916a |

    El hito duró de 23:25:08 a 01:49:58, es decir 2 h 24 min 50 s.
    Entre 23:58 y 00:18 no hubo actividad en las sesiones. Las etapas
    "Implementación" y "Verify" se superponen, porque el primer verify
    (00:54) fue anterior al commit 1ef03c6.
  - **`/opsx:update` usados** (3; ninguno cambió el alcance del change):

    | Hora | Motivo | Cambios |
    |---|---|---|
    | 23:50:29 | Hallazgos de la revisión del change (entrada "Hito 1, revisar") | 6 cambios: pérdida por intervalo como cálculo disponible, nota del jitter de audio, duplicados y regla 2 en `design.md`, `todo!()` en la task 1.2, se borra la 2.7 y §4 de la spec de la feature |
    | 00:58:40 | WARNING del primer `/opsx:verify`: límites de R5 sin escenario | Escenario 1.8: el RTT de 60 s y el jitter de 10 s se aceptan |
    | 01:14:55 | Hallazgos 1, 2 y 3 del code review | Spec: tolerancia de 1 ms, negativo contra enorme y reloj rezagado. Design: D3, D6, D8 y riesgos. Tasks: sección 4. Proposal: una línea |

    Además, en la fase roja se editaron las tasks 1.2 y 1.4 sin
    `/opsx:update`, por pedido directo del usuario ("1a y 2a"; ver la entrada
    "Hito 1, tests en rojo").
  - **Bloqueos del hook Stop** (`check.sh`): 1 en todo el hito, de 30
    ejecuciones registradas (1 en `085d42eb`, 21 en `949db29a` y 8 en
    `8fe1408a`; `preventedContinuation` dio `false` en todas).
    - El bloqueo fue a las 00:46:39, en la sesión `949db29a`, con
      `Hay tests en rojo. Corregilos antes de terminar:`. Fallaban los
      `calidad_1_*`, por ejemplo `calidad_1_13` (`left: 0`, `right: 25`) y
      `calidad_1_14` (`left: 0`, `right: 255`).
    - La causa: después del commit de los tests en rojo, `.claude/fase-roja`
      ya no existía, así que el hook corrió los tests `calidad_`. El usuario
      pidió volver a crearlo (00:49:00), y se borró al terminar la
      implementación.
  - **Issues de los `/opsx:verify`:**

    | Hora | CRITICAL | WARNING | SUGGESTION |
    |---|---|---|---|
    | 00:54:11 | 4: tasks 3.1 a 3.4 sin tildar, aunque ya cumplidas | 1: límites de R5 (60 s, 10 s) sin test | 2: código público sin test (`Display`, getters, `reset`); tildes en los mensajes de `QualityError` |
    | 01:06:05 | 0 | 0 | 1: tildes en los mensajes de `QualityError` (no se pidió cambiarlas) |
    | 01:26:01 | 0 | 0 | 0 |

  - **Code review** (`/code-review`, 01:09:13): 8 hallazgos. Están
    clasificados en la entrada "Hito 1, correcciones del code review":
    - Corregidos en e95d5fd: 1 (RTT apenas negativo), 2 (RTT enorme
      informado como negativo), 3 (reloj rezagado) y 8 (comentario partido
      por el `#[derive]`).
    - Falso positivo: 7 (`.min(255)` "muerto"). Con 0 recibidos el cociente
      da 256, y `calidad_1_14` depende de ese `min`. Claude lo detectó al
      leer el código durante el `/opsx:update`; se dejó el `min` con un
      comentario.
    - Pendientes del Hito 2: 4 (`calc_fraction_lost` puede desbordar) y 5
      (conversión de jitter duplicada en `thread.rs`).
    - Pendiente del Hito 3: 6 (validar `QualityThresholds` al leerlo de
      `config/client.config`).
  - **Cobertura de `quality.rs`** (`cargo llvm-cov --lib --summary-only`):

    | Medida | Antes (1ef03c6) | Después (f0ba3b4) |
    |---|---|---|
    | Líneas | 91,12 % | 99,64 % |
    | Funciones | 85,71 % (35, 5 sin ejecutar) | 100 % (36, 0 sin ejecutar) |
    | Regiones | 91,46 % | 98,43 % |

    Las líneas de toda la lib pasaron de 36,77 % a 37,15 %, contra 34,99 %
    en la línea base.
  - **Cierre inesperado de la VM**, informado por el usuario:
    - El `.jsonl` de `8fe1408a` registra `[Request interrupted by user]` a
      las 01:42:14, durante el primer `/opsx:archive`. El siguiente mensaje
      llegó a las 01:42:58. Al retomar, Claude Code avisó que había vuelto a
      leer los archivos de instrucciones "when this session started", así
      que la sesión se reinició y se retomó.
    - No se perdió trabajo: el árbol de git no cambió (`git status` mostraba
      solo `M docs/experimento/bitacora.md`) y el archive se rehízo desde el
      principio.
    - El momento exacto y la causa del cierre de la VM no están en los
      registros: pendiente de confirmar por el usuario.
  - **Reglas nuevas en `CLAUDE.md`**: ninguna. El último commit que lo
    modificó es `b749eac` (2026-10-25 19:59:23), anterior al hito, y
    `git diff --stat 3fe926a -- CLAUDE.md .claude/` sale vacío.
  - **Totales del hito** (`git diff --shortstat 45cd850 673916a`): 23
    archivos, 3492 inserciones y 2 borrados. En `src/` hay 3 archivos, 549
    inserciones y 0 borrados.
  - **Observación ampliada sobre `test_credentials.csv`** (preexistente,
    fuera de alcance; complementa la de la entrada "Hito 1, verificar"):
    - Los tests de `src/server/storage.rs` no solo pueden borrarlo, también
      lo reescriben. `setup()` lo borra con `fs::remove_file` (línea 118) y
      `save_credentials` lo vuelve a crear en modo `append`, con encabezado
      y una línea por usuario.
    - Con 12 corridas de `cargo test --lib server::storage`, cada una
      seguida de `git status --short -- test_credentials.csv` y de una
      restauración:
      - 7 corridas sin cambios (el último test vuelve a escribir
        `valid_user`, idéntico a lo versionado);
      - 3 corridas con `D`;
      - 2 corridas con `M`:
        ```
        -valid_user,5bd2e6e6283fda1a15d33befdd4584fa0e33923b07c2cebd8f9fcd62944872a7
        +testuser,13d249f2cb4127b40cfa757866850278793f814ded3c587fe5889e889a7a9f6c
        ```
    - El resultado depende de qué test corre último. `TEST_MUTEX` evita que
      se pisen, pero no fija el orden. El archivo se restauró con
      `git checkout` y el árbol quedó limpio.
  - **Costo del hito**: la fila "Hito 1" de "Costo por hito" sigue en
    "pendiente", a la espera de los datos de `/usage` y de las líneas del PR,
    como acordó el usuario. Por los registros: 2 sesiones (`949db29a` y
    `8fe1408a`) y 2 h 24 min 50 s entre la apertura y el commit del
    archive.
- Intervenciones:
  - El usuario interrumpió el primer `/opsx:archive`, coincidiendo con el
    cierre de la VM que informó, y lo volvió a lanzar.
  - Eligió archivar antes del push y del PR, contra el orden pactado. Claude
    lo advirtió.
  - Hizo el commit 673916a fuera de Claude.
- Commit / PR: 673916a (archive y bitácora hasta la aclaración), sin
  publicar: `git ls-remote --heads origin feat/calidad-h1-modelo` →
  3fe926a. PR pendiente (`gh pr list --head feat/calidad-h1-modelo --state all`
  sale vacío). Esta entrada queda sin commitear.

### 2026-10-26 · Paso 6 (aclaración) · Costo del Hito 1 y sesión cortada por la VM
- Pedido: cargar el costo del Hito 1 en "Costo por hito" y, de paso,
  corregir qué sesión cortó la VM.
- Prompt o spec: dos prompts, en orden.
  ```
  Registrá en "Costo por hito", fila Hito 1: tiempo de implementación de 23:25 a
  01:00 (1 h 35 min); el tiempo total hasta el merge lo completo cuando haga el
  merge. El costo, los tokens, el modelo y las líneas los cargo después.
  ```
  ```
  Completá la fila Hito 1 de "Costo por hito":
  - Sesión 1 (949db29, cortada por la VM): $7,46 según npx ccusage session;
    tokens: <entrada> de entrada y <salida> de salida (según la cabecera de ccusage).
  - Sesión 2 (8fe1408a): $6,45 según /usage (51 min 59 s de reloj).
  - Costo total: $13,91. Modelo: claude-opus-5-5.
  - Fuente: /usage para la sesión 2 y ccusage para la 1 (ccusage para la sesión 2
    da <valor>, coincide con /usage).
  El tiempo total (23:25 hasta 01:15) y las líneas los paso
  después del PR.
  ```
- Resultado:
  - La fila "Hito 1" de "Costo por hito" quedó completa con los datos que
    informó el usuario: 2 sesiones, 1 h 35 min de implementación, 51 min
    59 s de reloj en la sesión 2, 13,91 USD (7,46 + 6,45) y el modelo
    `claude-opus-5-5`.
  - El usuario autorizó editar esa fila. Es una excepción a la regla de no
    tocar filas anteriores, porque la fila estaba creada con "pendiente"
    para completarse al cerrar cada hito.
  - Los tokens de entrada y salida de la sesión 1, y el valor de ccusage para
    la sesión 2, llegaron como marcadores (`<entrada>`, `<salida>`,
    `<valor>`). Claude intentó sacarlos con
    `npx --no-install ccusage session --json`, sin instalar nada, y npx
    respondió `npx canceled due to missing packages and no YES option: ["ccusage@20.0.44"]`.
    Quedan pendientes.
  - **Corrección a la entrada "Hito 1, cierre"**: según el usuario, la VM
    cortó la sesión `949db29a`, no la `8fe1408a`. Es coherente con los
    registros:
    - El último registro de `949db29a` es de las 01:06:45. Su `.jsonl`
      cambió por última vez a las 01:09:07, y a esa misma hora arranca
      `8fe1408a` con `/clear`, que la abre como una sesión nueva.
    - El reinicio de las 01:42:14 a 01:42:58, dentro de `8fe1408a`, que esa
      entrada atribuyó al cierre de la VM, fue otra cosa: una interrupción
      con la sesión retomada. Su causa no está registrada.
  - Tercer prompt, con correcciones a la fila:
    ```
    Correcciones a la fila Hito 1 de "Costo por hito":
    1. Sacá el "1 h 35 min (implementación)" de "Tiempo de sesión": no se registra.
       Esa columna lleva solo la duración de las sesiones: la de la sesión 1 según
       ccusage y 51 min 59 s de la sesión 2 según /usage.
    2. "Tiempo total" se mide desde las 23:25 hasta la creación del PR, el cual ya está creado y fue a las 01:15.
    3. Corré vos npx ccusage@latest session (podés descargarlo) y sacá los tokens de
       entrada y salida y la duración de 949db29a, y el valor de 8fe1408a para
       compararlo con los $6,45 de /usage.
    4. El corte de la VM fue el que muestran los registros (949db29a termina a las
       01:06:45). Corregí en la aclaración lo que te dije de 23:58 a 00:14.
       <Si sabés la causa del reinicio de las 01:42, agregala acá.>
    ```
  - Resultado de las correcciones:
    - Se quitó el "1 h 35 min (implementación)" de la fila.
    - `npx -y ccusage@latest session --json`, con exit 0. Salida de las dos
      sesiones del hito en
      `docs/experimento/salidas/paso-6-hito1-ccusage-session.txt`.

      | Sesión | Entrada | Salida | Escritura de caché | Lectura de caché | Total | Costo (USD) |
      |---|---|---|---|---|---|---|
      | `949db29a` | 200 | 103 522 | 229 824 | 17 772 721 | 18 106 267 | 7,4644 |
      | `8fe1408a` (hasta 02:08:05, sesión en curso) | 160 | 79 878 | 275 857 | 12 392 199 | 12 748 094 | 6,0857 |

    - `ccusage` no informa la duración de las sesiones. La de la sesión 1
      sale de su `.jsonl`: de 23:25:08 a 01:06:45, 1 h 41 min 37 s.
    - Sesión 2: `ccusage` da 6,09 USD y `/usage` 6,45 USD. **No coinciden**
      (diferencia de 0,36 USD). No se verificó la causa; una posibilidad es
      que `ccusage` no cuente el subagente de `/code-review` (69 819 tokens).
      En el total se mantuvieron los 6,45 de `/usage`, como pidió el usuario.
    - PR: `gh pr list` muestra el #3, "feat/calidad h1 modelo"
      (`feat/calidad-h1-modelo` → `feat/indicador_calidad`), `OPEN`,
      `createdAt` `2026-10-26T04:58:26Z` (**01:58:26** hora local), con +3669
      y −2. El usuario había informado 01:15; en la fila se usó la hora de
      `gh`: 2 h 33 min desde las 23:25. Las líneas se cargaron desde `gh`.
    - Causa del reinicio de las 01:42: Claude no la conoce, porque no está en
      los registros. Pendiente.
    - "Lo que te dije de 23:58 a 00:14": no se encontró en los `.jsonl` de
      las sesiones `085d42eb`, `949db29a` ni `8fe1408a` ningún mensaje del
      usuario sobre ese intervalo. La bitácora solo anota "entre 23:58 y
      00:18 no hubo actividad en las sesiones" (entrada "Hito 1, cierre").
      Queda pendiente de que el usuario aclare a qué se refiere.
  - Decisión final del usuario:
    ```
    no importa la causa del reinicio, solo se debe dejar registrado que el hito 1 duró desde las 23:25 hasta las 01:15, que se tardó 1h y 50min y el costo economico.
    ```
    - **Duración del Hito 1: de 23:25 a 01:15, 1 h 50 min.** Es lo que
      informó el usuario, y es el valor que figura en "Tiempo total" de la
      fila. Reemplaza los 2 h 33 min calculados hasta la creación del PR
      según `gh` (01:58:26), que quedan solo como referencia.
    - **Costo económico del Hito 1: 13,91 USD**: 7,46 de la sesión 1 según
      `ccusage` y 6,45 de la sesión 2 según `/usage`.
    - La causa del reinicio de las 01:42 y el intervalo de 23:58 a 00:14
      se dejan sin registrar, por decisión del usuario.
- Intervenciones: el usuario informó los costos, el modelo y qué sesión cortó
  la VM, y autorizó completar la fila "Hito 1". Después corrigió la fila:
  sacó el tiempo de implementación, definió el tiempo total hasta el PR y
  pidió correr `ccusage`.
- Commit / PR: pendiente (sin commit).

### 2026-10-26 · Paso 6 · Hito 1, SonarQube Cloud del PR #3
- Pedido: leer con la API de SonarCloud las métricas y el Quality Gate del PR
  #3, guardar las respuestas y cargar la columna Hito 1 de la tabla
  "SonarQube Cloud".
- Prompt o spec:
  ```
  Leé con la API de SonarCloud los datos del PR 3, usando la variable SONAR_TOKEN
  (nunca la muestres ni la escribas en archivos):

  1. Métricas del PR, código nuevo y overall en una sola llamada:
     curl -s -u "$SONAR_TOKEN:" "https://sonarcloud.io/api/measures/component?component=Franco-Favotti_TPP-SDD-Sistema-de-Videollamadas-Rust&pullRequest=3&metricKeys=new_violations,new_reliability_issues,new_security_issues,new_maintainability_issues,new_coverage,new_duplicated_lines_density,new_lines,new_technical_debt,new_security_hotspots,violations,reliability_issues,security_issues,maintainability_issues,coverage,duplicated_lines_density,sqale_index,cognitive_complexity,ncloc,security_hotspots,reliability_rating,security_rating,sqale_rating,security_review_rating"
  2. Quality Gate del PR, con cada condición:
     curl -s -u "$SONAR_TOKEN:" "https://sonarcloud.io/api/qualitygates/project_status?projectKey=Franco-Favotti_TPP-SDD-Sistema-de-Videollamadas-Rust&pullRequest=3"

  Guardá las dos respuestas en docs/experimento/salidas/paso-6-hito1-sonar-pr3.json
  (sin el token). Después usá la skill roomrtc-bitacora para cargar la columna
  Hito 1 de la tabla de SonarQube Cloud:
  - Código nuevo: issues nuevos (y por Reliability / Security / Maintainability),
    cobertura, duplicación, líneas nuevas, deuda nueva, hotspots nuevos.
  - Overall code: issues (y por tipo), cobertura, duplicación, deuda técnica,
    complejidad cognitiva, líneas de código, hotspots y los ratings.
  - Quality Gate: estado y valor de cada condición.
  Convertí sqale_index y new_technical_debt de minutos a una unidad legible.
  Si alguna métrica no viene en la respuesta, marcala "no disponible".
  Link al PR: https://sonarcloud.io/component_measures?id=Franco-Favotti_TPP-SDD-Sistema-de-Videollamadas-Rust&pullRequest=3
  ```
- Resultado:
  - Las dos llamadas respondieron `HTTP 200`. Claude comprobó antes que
    `SONAR_TOKEN` estuviera definida, sin mostrarla. Las respuestas se
    guardaron juntas, con la hora de la consulta, en
    `docs/experimento/salidas/paso-6-hito1-sonar-pr3.json`. Un
    `grep -c "$SONAR_TOKEN"` sobre ese archivo da 0.
  - Datos cargados en la columna Hito 1 de "SonarQube Cloud":
    - Código nuevo:
      - 0 issues nuevos, 0 hotspots nuevos y 0 min de deuda nueva.
      - Cobertura 99.69 % y duplicación 0.0 %, en 550 líneas nuevas.
      - `new_reliability_issues`, `new_security_issues` y
        `new_maintainability_issues` no vinieron en la respuesta: quedan
        como "no disponible".
      - Las métricas `new_*` vienen en `periods[0].value`, no en `value`.
    - Overall:
      - 0 issues en total (Reliability 0, Security 0, Maintainability 0) y
        0 hotspots.
      - Cobertura 37.7 %, duplicación 2.6 % y deuda 0 min.
      - Complejidad cognitiva 49 y 615 líneas de código.
      - Ratings A en los cuatro (1.0).
    - Quality Gate: **OK (aprobado)**, con las 6 condiciones en OK:

      | Condición | Valor |
      |---|---|
      | Reliability rating en código nuevo | 1 (A) |
      | Security rating en código nuevo | 1 (A) |
      | Maintainability rating en código nuevo | 1 (A) |
      | Cobertura en código nuevo (mínimo 80) | 99.7 |
      | Duplicación en código nuevo (máximo 3) | 0.0 |
      | Hotspots revisados en código nuevo (mínimo 100) | 100.0 |

      `ignoredConditions: false`.
  - Advertencia de lectura: en un PR, Sonar calcula el "overall" sobre los
    archivos que toca el PR, no sobre todo el proyecto. Por eso da 615 líneas
    de código y complejidad 49, contra 11 213 y 2429 en 0.1.0-baseline. Esos
    valores, y la cobertura y duplicación overall, no se pueden comparar con
    la columna 0.1.0-baseline. La comparación del proyecto completo queda
    para el análisis de la rama después del merge.
  - Se agregaron 15 filas al final de la tabla para métricas que antes no
    tenía: issues totales, ratings, código nuevo y condiciones del QG. En
    esas filas, la columna 0.1.0-baseline dice "no registrado". Las filas
    existentes solo recibieron el valor de la celda Hito 1, que estaba vacía.
  - Link: https://sonarcloud.io/component_measures?id=Franco-Favotti_TPP-SDD-Sistema-de-Videollamadas-Rust&pullRequest=3
- Intervenciones: ninguna.
- Commit / PR: PR #3 (`feat/calidad-h1-modelo` → `feat/indicador_calidad`,
  `OPEN`). Esta entrada queda sin commitear.

### 2026-10-26 · Paso 6 · Hito 1, cierre del hito
- Pedido: cerrar el Hito 1. Hay que repasar los "pendiente" de sus entradas,
  registrar qué se resolvió y qué pasa a los hitos siguientes, y fijar el
  costo oficial.
- Prompt o spec: dos prompts, en orden. Antes de escribir se le mostró al
  usuario la lista de pendientes, como pidió en el primero.
  ```
  Usá la skill roomrtc-bitacora:
  1. Cerrá el Hito 1.
  1. Abrí el Hito 2: rama feat/calidad-h2-rtcp, change call-quality-rtcp, hora de
     inicio 18:20
  Antes de escribir, mostrame qué quedaba "pendiente" del Hito 1 en la bitácora.
  ```
  ```
  Sí, escribí así, con estas correcciones:
  - Hora de inicio del Hito 2: 08:20 (lo de 18:20 fue un error de tipeo).
  - Costo de la sesión 2: tomá $6,45 de /usage como valor oficial y anotá que
    ccusage da $6,09 (unos 6 % menos). Como la sesión 1 solo tiene ccusage
    ($7,46), anotá que es una estimación que puede quedar por debajo. Total del
    Hito 1: $13,91.
  - Tokens de la sesión 2 (de /usage): 27,1k de entrada, 76,5k de salida, 13,5M
    cache read, 288,4k cache write (Opus).
  - new_maintainability_issues: probá la métrica new_code_smells con la API; si no
    viene, dejá "no disponible" y anotá cuántos issues nuevos hay en total.
  - No hace falta correr SonarQube sobre esta rama.
  ```
  Spec: `openspec/changes/archive/2026-10-26-call-quality-model/` (archivada)
  y `openspec/specs/call-quality/spec.md`.
- Resultado:
  - **PRs del hito** (`gh pr list --state all`; los merges son de
    `git log --graph`):

    | PR | Título | Rama | Creado | Mergeado | +/− |
    |---|---|---|---|---|---|
    | #3 | feat/calidad h1 modelo | `feat/calidad-h1-modelo` → `feat/indicador_calidad` | 2026-10-26 01:58:26 | 02:15:21 (`ee461ef`) | +3669 / −2 |
    | #4 | docs: costo y mediciones del hito 1 | `feat/calidad-h1-modelo` → `feat/indicador_calidad` | 02:31:30 | 02:32:17 (`10520eb`) | +452 / −11 |

    El PR #4 trae `6706bb9 docs: costo y mediciones del hito 1`, que commitea
    las entradas "Costo del Hito 1..." y "SonarQube Cloud del PR #3" junto
    con sus dos salidas. `feat/indicador_calidad` quedó en `10520eb`, igual
    local que en `origin`.
  - **Pendientes de las entradas del Hito 1 que ya están resueltos.** Las
    entradas originales no se modifican.
    - "Apertura del Hito 1": el change se creó en `3fe926a`
      (call-quality-model).
    - Hora de inicio: 23:25, según la aclaración "Hora de inicio del Hito 1".
    - Commits de "revisar", "tests en rojo", "correcciones del code review" y
      "verificar": `3fe926a`, `bc7b250`, `1ef03c6`, `f0ba3b4` y `e95d5fd`,
      todos en el PR #3.
    - Prompts de `1ef03c6` y `f0ba3b4`: están en la aclaración "Prompts de
      1ef03c6 y f0ba3b4, y cobertura".
    - PR del cierre (`gh pr list` salía vacío): es el PR #3, mergeado.
    - "Sin commitear" en las entradas de cierre, costo y SonarQube: `5a7788c`
      (PR #3) y `6706bb9` (PR #4).
    - Causa del corte de la VM, reinicio de las 01:42 e intervalo de 23:58 a
      00:14: no se registran, por decisión del usuario (aclaración "Costo del
      Hito 1...").
  - **Costo oficial del Hito 1: 13,91 USD.**
    - Sesión 1 (`949db29a`): 7,46 USD según `ccusage`. Es el único dato
      disponible para esta sesión y es una estimación que puede quedar por
      debajo del real.
    - Sesión 2 (`8fe1408a`): el valor oficial es 6,45 USD, de `/usage`.
      `ccusage` dio 6,09 USD, 0,36 USD menos (5,6 %, unos 6 %). Esa lectura
      de `ccusage` se tomó a las 02:08:05, con la sesión en curso.
    - Tokens de la sesión 2 según `/usage` (Opus), informados por el
      usuario: 27,1k de entrada, 76,5k de salida, 13,5M de lectura de caché
      y 288,4k de escritura de caché. No coinciden con los de `ccusage` para
      la misma sesión (160 de entrada, 79 878 de salida, 12 392 199 de
      lectura y 275 857 de escritura). No se verificó la causa.
  - **`new_code_smells` del PR #3**: no se pudo consultar. Esta vez
    `SONAR_TOKEN` no estaba definida en el shell (`test -n "$SONAR_TOKEN"`
    falló) y la llamada a `api/measures/component` con
    `metricKeys=new_code_smells,new_bugs,new_vulnerabilities,new_violations`
    respondió `HTTP 401` (2026-10-26 08:33:41). Por eso las métricas nuevas
    por tipo siguen como "no disponible". El total de issues nuevos es 0
    (`new_violations`, `periods[0].value` = `"0"`, en
    `docs/experimento/salidas/paso-6-hito1-sonar-pr3.json`).
  - **SonarQube de la rama después del merge**: no se corre, por decisión
    del usuario.
  - **Pasan a los hitos siguientes**:
    - Hito 2, hallazgo 4 del code review: `calc_fraction_lost` puede
      desbordar si `highest_seq < base_seq`.
    - Hito 2, hallazgo 5: la conversión de jitter a ms está duplicada en
      `thread.rs` (líneas 514, 519 y 571) y no tiene guarda para
      `clock_rate` 0.
    - Hito 3, hallazgo 6: `QualityThresholds` no valida buena ≤ mala ni
      rechaza NaN.
- Intervenciones: el usuario fijó el costo oficial (6,45 USD de `/usage` para
  la sesión 2), informó los tokens de `/usage`, pidió probar
  `new_code_smells` y descartó correr SonarQube sobre la rama.
- Commit / PR: PRs #3 y #4, los dos mergeados (`ee461ef` y `10520eb`). Esta
  entrada queda sin commitear.

### 2026-10-26 · Paso 7 · Apertura del Hito 2 (integración con el motor RTCP)
- Pedido: abrir el Hito 2 de `docs/feature/test_aceptacion_calidad.md`
  (integración con el motor RTCP, sin sockets ni hilos; criterios 2.1 a 2.9).
- Prompt o spec: los mismos dos prompts de la entrada anterior. La hora de
  inicio que vale es la del segundo, porque corrige la del primero.
  El change `call-quality-rtcp` todavía no existe: `openspec/changes/` solo
  tiene `archive/`.
- Resultado:
  - Inicio del Hito 2: 2026-10-26 a las 08:20, informado por el usuario.
  - Rama `feat/calidad-h2-rtcp`, creada desde `10520eb` (el merge del PR #4)
    según el reflog (`checkout: moving from feat/indicador_calidad to
    feat/calidad-h2-rtcp`, 2026-10-26 08:17:25 -0300). No tiene commits
    propios ni está publicada: `git ls-remote --heads origin` no la lista.
  - Punto de partida: `git status` limpio y Hito 1 mergeado en
    `feat/indicador_calidad`.
  - Change previsto: `call-quality-rtcp`. Según `CLAUDE.md` (regla 5), se
    crea con `/opsx:propose` antes de tocar `src/`. Pendiente.
  - Vienen del Hito 1 los hallazgos 4 (`calc_fraction_lost` puede desbordar)
    y 5 (conversión de jitter duplicada en `thread.rs`, sin guarda de
    `clock_rate` 0).
- Intervenciones: el usuario corrigió la hora de inicio (de 18:20 a 08:20).
- Commit / PR: pendiente.

### 2026-10-26 · Paso 6 (aclaración) · Issues nuevos de mantenibilidad del PR #3
- Pedido: cerrar el pendiente de `new_code_smells` de la entrada "Hito 1,
  cierre del hito" sin volver a consultar la API.
- Prompt o spec:
  ```
    No hace falta: dejá new_code_smells como "no disponible" y usá el total de
    issues nuevos del PR #3 (new_violations). Si es 0, anotá que los de
    mantenibilidad también lo son.
  ```
- Resultado:
  - `new_code_smells` queda como "no disponible", y no se reintenta la
    consulta.
  - `new_violations` del PR #3 vale 0: `periods[0].value` = `"0"` en
    `docs/experimento/salidas/paso-6-hito1-sonar-pr3.json`. Como es el total
    de issues nuevos, los de mantenibilidad también son 0, y lo mismo pasa
    con los de reliability y security.
  - En Mediciones, en la fila "Código nuevo: issues de Reliability /
    Security / Maintainability" de la columna Hito 1, se agregó esa
    deducción sin borrar el "no disponible".
- Intervenciones: el usuario decidió no reintentar la consulta y deducir el
  valor del total.
- Commit / PR: pendiente (sin commit).

### 2026-10-26 · Paso 7 · Explore del Hito 2 (función pura de RTCP y estadísticas por intervalo)
- Pedido: con `/opsx:explore`, analizar `rtcp_handler_thread`,
  `rtcp_sender_thread` y `build_reception_reports`, y proponer cinco cosas:
  - cómo extraer una función pura que procese un `RtcpPacket`;
  - cómo agregar `expected_prior` y `received_prior`;
  - cómo evitar que el RR del par cree entradas en `remote_stats`;
  - cómo armar el estado de test sin sockets;
  - cómo distinguir audio de video para R14.
- Prompt o spec: dos prompts, en orden. El primero fue el comando
  `/opsx:explore` con este argumento:
  ```
  Hito 2: conectar el módulo de calidad con RTCP. Analizá
  rtcp_handler_thread y rtcp_sender_thread (src/client/thread.rs) y
  build_reception_reports (src/client/rtcp/packet.rs). Proponé: cómo extraer una
  función pura que procese un RtcpPacket sobre PeerState y devuelva eventos;
  cómo agregar expected_prior y received_prior a RemoteRtcpStats sin tocar cada
  inicialización (hay varias en thread.rs, peer.rs y threads/); cómo evitar que
  el RR del par agregue entradas a remote_stats; cómo armar el estado de test sin
  abrir sockets (PeerState::new exige UdpSocket, setup_peer_state hace bind) o si
  la función pura recibe &mut PeerInfo; y cómo saber si un bloque del RR se
  refiere a nuestro SSRC de audio o de video, para convertir el jitter con 48 o
  90 kHz (R14).
  ```
  ```
  Vamos con (a): un CallQuality por bloque, con media. En el Hito 3 habrá un
  tracker por sentido y por medio, combinados con peor(); anotalo como impacto.
  1. RTT del sentido recepción: None.
  2. SR: solo actualiza LSR si la entrada ya existe; no crea entradas (MODIFIED
     de rtcp-statistics).
  3. Los bloques que no son sobre nuestros SSRC no emiten nada: se filtran
     (MODIFIED).
  4. Borrar rtp_handler_thread (thread.rs:678) como task explícita.
  Además:
  - Aceptado: process_rtcp sobre &mut HashMap<PeerId, PeerInfo>,
    RemoteRtcpStats::new, build_reception_reports(&mut PeerInfo, now) dentro del
    lock y event_tx en rtcp_sender_thread.
  - Revisá el reloj: RtcpContext usa Instant, pero la regla 4 de CLAUDE.md no
    permite Instant::now() en los tests. Proponé cómo resolverlo (por ejemplo
    Duration desde el inicio de la llamada, como en el Hito 1) antes de proponer.
  - Ajustá en docs/feature/test_aceptacion_calidad.md el Background del Hito 2:
    el estado de test es un mapa de PeerInfo armado a mano (insert_dummy_peer),
    no un PeerState.
  - Anotá en el design que los bloques sobre audio llegan con LSR 0 (RTT sin
    dato) y los dos riesgos fuera de alcance (parser de tipos desconocidos y
    signo de cumulative_lost).
  Registrá el explore en la bitácora con estas decisiones y después seguimos con
  /opsx:propose call-quality-rtcp.
  ```
- Resultado:
  - Contexto relevado:
    - `openspec list --json` → `"changes": []`.
    - `openspec list --specs` → `call-quality` (10 requisitos) y
      `rtcp-statistics` (12).
    - Claude leyó `thread.rs` (`rtcp_sender_thread`, `rtcp_handler_thread` y
      `rtp_handler_thread`), `rtcp/packet.rs`, `rtcp/rr.rs`, `peer.rs`
      (`PeerInfo`, `PeerState`, `set_peer_ssrc`, `setup_peer_state` e
      `insert_dummy_peer`), los dos `threads/`, `connection.rs`,
      `EngineEvent` y `quality.rs`.
  - Hallazgos del relevamiento:
    - **R9 genera un bucle.** El RR de bob crea en nuestro `remote_stats` una
      entrada con nuestro propio SSRC, 1111. Desde ese momento,
      `build_reception_reports` le devuelve a bob un bloque sobre 1111, y
      cada peer queda reportándole al otro su propio SSRC.
    - `rtcp_sender_thread` arma los bloques sobre copias de los peers
      (`get_active_peers().cloned()`). Si `expected_prior` y
      `received_prior` se actualizaran ahí, se perderían y la pérdida
      volvería a ser acumulada.
    - Literales `RemoteRtcpStats { … }`: 6 (`thread.rs:492,549,678`,
      `peer.rs:815`, `video_threads.rs:252`, `audio_threads.rs:266`).
      - `rtp_handler_thread` (`thread.rs:678`) es código muerto: no tiene
        llamadores, y `rtc_engine` usa los hilos de `threads/`.
      - `set_peer_ssrc` solo lo usa un test.
    - `PeerState` no se puede construir sin sockets. `PeerInfo` sí, como
      muestra `insert_dummy_peer` (`peer.rs:927`).
    - Nuestros SSRC salen de `connection.rtp_session_video.ssrc()` y
      `rtp_session_audio.ssrc()` (`connection.rs:184,187`). El handler hoy no
      los recibe.
    - `RrPacket::from_bytes` corta el bucle cuando falta un bloque y conserva
      `header.report_count`. Por eso un RR truncado se puede detectar sin
      tocar el parser, con `report_count != reports.len()`.
    - Si el SR de bob llega antes que su primer RTP, la entrada se crea con
      `base_seq` 0 y el primer intervalo daría una pérdida cercana a 255.
  - Decisiones (propuestas por Claude y aceptadas por el usuario):
    - **Función pura**: `process_rtcp(packet, addr, &mut HashMap<PeerId, PeerInfo>, &RtcpContext) -> RtcpOutcome`.
      - `RtcpContext` lleva los SSRC locales de video y audio, el reloj y la
        llegada en NTP compacto.
      - `RtcpOutcome` lleva los eventos y `force_keyframe`.
      - El hilo hace el lock, la llama, envía los eventos y hace el `store`
        del PLI.
    - **`RemoteRtcpStats::new`**: un constructor que deja `expected_prior` y
      `received_prior` en 0 y reemplaza los literales que siguen en uso.
    - **`build_reception_reports(&mut PeerInfo, now)`**:
      - se llama dentro del lock, sobre el estado real;
      - usa `interval_fraction_lost` y elimina `calc_fraction_lost`
        (hallazgo 4).
    - **`rtcp_sender_thread` recibe `event_tx`** para emitir los
      `CallQuality` de sentido recepción (2.5).
    - **Forma del evento, opción (a)**: un `CallQuality` por bloque, con un
      campo `media` (audio o video). Impacto en el Hito 3: un tracker por
      sentido y por medio, combinados con `peor()`.
    - **RTT del sentido recepción**: `None`.
    - **SR**: solo actualiza el LSR si la entrada ya existe y no crea
      entradas. Es un MODIFIED de `rtcp-statistics`.
    - **RR**: no crea entradas en `remote_stats` (R9). Los bloques que no son
      sobre nuestros SSRC se filtran y no emiten nada, ni `CallQuality` ni
      `RtcpStats`. Es un MODIFIED de `rtcp-statistics`.
    - **R14**:
      - bloque sobre el SSRC de video local → 90 kHz;
      - bloque sobre el SSRC de audio local → 48 kHz;
      - la conversión usa `quality::jitter_ms`, que tiene la guarda para
        `clock_rate` 0 y elimina la duplicación de `thread.rs` (hallazgo 5).
    - **RR truncado** o con `report_count` mayor a los bloques presentes: se
      descarta entero (2.7), sin cambiar el parser.
    - **`rtp_handler_thread`** (`thread.rs:678`) se borra, en una task
      explícita.
  - Para el `design.md` del change, a pedido del usuario:
    - Los bloques sobre nuestro audio llegan con LSR 0, porque nuestro SR
      sale con el SSRC de video. Su RTT es "sin dato" (R4).
    - Quedan dos riesgos fuera de alcance:
      - `RtcpPacket::from_bytes` interpreta un tipo desconocido como RR;
      - el parser no extiende el signo de los 24 bits de `cumulative_lost`.
    - Todavía no hay `design.md`: se escribe con `/opsx:propose`.
  - **Reloj**: propuesta de Claude, a decidir por el usuario antes del
    propose (ver la respuesta en la conversación).
    - Problema: pasar a `Duration` no alcanza para la regla 4. Un test no
      puede armar un `PeerInfo` ni un `RemoteRtcpStats` sin un `Instant`,
      porque `last_seen` y `first_arrival` lo exigen, y la única forma de
      obtenerlo es `Instant::now()`. `insert_dummy_peer` lo llama.
    - Opciones:
      - (A) constructores de producción que crean ese `Instant` adentro;
      - (B) pasar `last_seen` y `first_arrival` a `Duration`, lo que toca
        ICE, `cleanup_inactive` y los hilos RTP de `threads/`.
    - Decisión del usuario, en un tercer prompt:
      ```
      Sí, (A). Dejá escrita la excepción en el design.md tal como la planteaste ("el
      Instant interno de los constructores es opaco; ningún test compara tiempos
      derivados de él"). Aceptados también: call_start compartido por los dos hilos,
      last_sr_at y compute_dlsr con Duration, y last_seen actualizado por el hilo y
      no por process_rtcp. Agregá la decisión a la entrada del explore en la bitácora.
      ```
      - **Opción (A)**: `PeerInfo::new(id, addr, ufrag)` y
        `RemoteRtcpStats::new(base_seq, rtp_ts, clock_rate)` crean el
        `Instant` internamente.
        - Va al `design.md` como excepción a la regla 4: "el `Instant`
          interno de los constructores es opaco; ningún test compara
          tiempos derivados de él".
        - `first_arrival` es el origen del jitter y se cancela en `D`.
          `last_seen` no participa en los cálculos de calidad.
      - **`call_start: Instant`**: se crea una sola vez en `RtcEngine` y lo
        comparten `rtcp_handler_thread` y `rtcp_sender_thread`. Cada hilo
        calcula `now = call_start.elapsed()`, y `RtcpContext.now` es un
        `Duration`.
      - **`last_sr_arrival: Instant` → `last_sr_at: Duration`**:
        `compute_dlsr(stats, now: Duration)` calcula
        `DLSR = now − last_sr_at`, determinístico en los tests.
      - **BYE**: `process_rtcp` no toca `last_seen`. `RtcpOutcome` informa
        el peer del BYE y el hilo hace `last_seen = Instant::now()`.
  - Se ajustó el Background del Hito 2 en
    `docs/feature/test_aceptacion_calidad.md`. El estado de test pasa a ser
    un mapa `HashMap<PeerId, PeerInfo>` con el `PeerInfo` de bob armado a
    mano, como en `insert_dummy_peer`, en lugar de un `PeerState`.
  - No se escribió código ni ningún artefacto de OpenSpec:
    `openspec list --json` sigue dando `"changes": []`.
- Intervenciones: el usuario eligió la forma del evento y decidió los cuatro
  puntos abiertos (RTT de recepción, SR, filtro de bloques y borrado de
  `rtp_handler_thread`). También pidió revisar el reloj por la regla 4,
  ajustar el Background del Hito 2 y dejar notas para el design.
- Commit / PR: pendiente.

### 2026-10-26 · Paso 7 · Hito 2, proponer: change call-quality-rtcp
- Pedido: crear con `/opsx:propose` el change `call-quality-rtcp` usando las
  decisiones del explore, incluida la excepción (A) del reloj, con los
  criterios 2.1 a 2.9 como scenarios.
- Prompt o spec: dos prompts, en orden. El primero fue el comando
  `/opsx:propose` con este argumento:
  ```
  call-quality-rtcp
  Cambios: función pura process_rtcp sobre &mut HashMap<PeerId, PeerInfo> con
  RtcpContext (SSRC locales, now: Duration desde call_start, arrival_compact) que
  devuelve RtcpOutcome (eventos, force_keyframe y peer del BYE); pérdida por
  intervalo con interval_fraction_lost en build_reception_reports(&mut PeerInfo,
  now) dentro del lock, con expected_prior y received_prior;
  RemoteRtcpStats::new y PeerInfo::new en lugar de los literales; borrar
  rtp_handler_thread; EngineEvent::CallQuality por bloque con media, sentido
  Envio (RR del par, con RTT) y Recepcion (nuestro reporte, RTT None); jitter
  con quality::jitter_ms según el SSRC local (R14); el RR del par no crea
  entradas en remote_stats; el SR solo actualiza LSR si la entrada existe;
  bloques ajenos filtrados; RR truncado descartado sin eventos; BYE y PLI sin
  cambios; formato de RTCP en el cable sin cambios. VideoScreen todavía ignora
  el evento nuevo. Usá las decisiones del explore, incluida la excepción del
  reloj (A). Scenarios: criterios 2.1 a 2.9.
  ```
  ```
  Acepto las tres decisiones y el agregado al 2.1 (el bloque sobre 2222 no suma
  eventos de calidad): dejalo en el documento y en el escenario. Registrá el
  propose en la bitácora con esas decisiones. Después hacé la revisión:
  Revisá el change call-quality-rtcp contra CLAUDE.md, docs/feature/ y las specs
  actuales. Listá sin corregir: criterios 2.1 a 2.9 de test_aceptacion_calidad.md
  que no tengan scenario, scenarios que necesiten sockets, hilos o tiempo real,
  contradicciones con call-quality y rtcp-statistics (en particular, que el
  MODIFIED del RR diga que los bloques ajenos no emiten RtcpStats ni
  CallQuality), y tareas que toquen src/server/ o el formato de RTCP en el cable.
  ```
  Spec: `openspec/changes/call-quality-rtcp/`.
  - `call-quality`: 4 requisitos ADDED.
    - Evento de calidad del sentido envío (escenarios 2.1, 2.2 y 2.9).
    - Evento de calidad del sentido recepción (2.5).
    - BYE y PLI sin eventos de calidad (2.6).
    - Formato de RTCP en el cable sin cambios (2.8).
  - `rtcp-statistics`:
    - 2 requisitos ADDED: pérdida por intervalo en los bloques de reporte
      (2.4) y estadísticas de recepción solo desde RTP (2.3, RR y SR).
    - 2 requisitos MODIFIED: procesamiento de SR entrantes y de RR entrantes.
      El de RR suma el escenario 2.7 y conserva los escenarios de la línea
      base.
- Resultado:
  - `openspec new change call-quality-rtcp` creó el change. Se escribieron
    `proposal.md`, los dos deltas de `specs/`, `design.md` (D1 a D7, riesgos
    y migración) y `tasks.md` (13 tareas en 3 grupos).
  - `openspec validate call-quality-rtcp --strict` →
    `Change 'call-quality-rtcp' is valid`. `openspec status` → 4/4
    artefactos.
  - Pregunta durante el propose: el SR modificado no tenía ningún criterio
    entre 2.1 y 2.9. Claude preguntó cómo cubrirlo y el usuario eligió
    "Ampliar el 2.3": el 2.3 suma que un SR sin entrada no crea ninguna y
    que uno con entrada actualiza el LSR. Siguen siendo 9 tests.
  - Ajustes en `docs/feature/test_aceptacion_calidad.md`:
    - El 2.3 incluye el SR.
    - El 2.1 suma que un bloque sobre un SSRC ajeno (2222) no agrega eventos
      de calidad. Este agregado fue de Claude; el usuario lo aceptó y quedó
      en el documento y en el escenario.
  - Decisiones de Claude que el usuario aceptó:
    1. La tarea 1.2 mueve tal cual la lógica actual del handler a
       `process_rtcp`, sin cambiar el comportamiento, para que los tests
       compilen. En la fase roja, 2.6 y 2.8 pasan desde el principio porque
       son regresiones; los otros 7 tienen que fallar.
    2. Cuentas esperadas: `cargo test` da 130 (121 + 9) y
       `cargo test calidad_ -- --list` da 23 nombres.
    3. `CallQualityEvent` lleva una `QualitySample` ya validada. Si la
       muestra no pasa R5, el bloque emite igual su `RtcpStats` pero no el
       `CallQuality`.
  - `Impact` incluye `src/client/ui/video_screen.rs`, porque el `match`
    sobre `EngineEvent` (línea 308) es exhaustivo y necesita una rama vacía.
  - No se escribió código: `git status --short` muestra la bitácora,
    `docs/feature/test_aceptacion_calidad.md` y
    `openspec/changes/call-quality-rtcp/`.
- Intervenciones: el usuario eligió cubrir el SR ampliando el 2.3, y aceptó
  las tres decisiones y el agregado al 2.1.
- Commit / PR: pendiente.

### 2026-10-26 · Paso 7 · Hito 2, revisar: revisión del change y /opsx:update
- Pedido: revisar `call-quality-rtcp` contra `CLAUDE.md`, `docs/feature/` y
  las specs actuales, listar los hallazgos sin corregirlos, y después
  corregirlos con `/opsx:update`.
- Prompt o spec: la revisión la pidió el segundo prompt de la entrada
  anterior. El update, este:
  ```
  Sí, corregilo con /opsx:update call-quality-rtcp:
  1. Regla 2: en el scenario y el test de 2.7 agregá un RR completo con un bloque
     sobre 1111 con jitter de 11 s: emite RtcpStats y no CallQuality. Sumalo al
     2.7 en test_aceptacion_calidad.md.
  2. El 2.7 parsea con RrPacket::from_bytes (sin Logger), no con RtcpPacket::from_bytes.
  3. 2.5: redactalo como "al llamar a reception_report".
  4. MODIFIED del RR: explícito que los bloques sobre otros SSRC no emiten ni
     RtcpStats ni CallQuality; y en el test de 2.1, que el bloque sobre 2222
     tampoco emite RtcpStats.
  5. MODIFIED de "LSR y DLSR de cada bloque de reporte": guarda el LSR solo si la
     entrada existe, usa last_sr_at (Duration desde call_start), escenario de DLSR
     con last_sr_at, implementación en process_rtcp y compute_dlsr.
  6. MODIFIED del SR: con clock_rate 0 no emite RtcpStats (igual que D6).
  7. Actualizá las líneas "Implementación" de BYE y PLI a process_rtcp.
  8. Task nueva para el archive: marcar las Observaciones A, B y C de
     rtcp-statistics como "corregida en call-quality-rtcp".
  9. docs/feature: en spec_indicador_calidad.md §4, "función pura sobre el mapa
     de PeerInfo" en lugar de PeerState; en el Background del Hito 2, agregar
     "now: Duration desde call_start, inyectado".
  10. Task 1.4: los bytes de referencia se sacan con un git worktree sobre
      v0.1.0-baseline.
  El 2.7 queda cruzando capabilities: está bien así.
  Después: openspec validate call-quality-rtcp --strict, y registrá la revisión y
  el update en la bitácora.
  ```
  Spec: `openspec/changes/call-quality-rtcp/`.
- Resultado:
  - **Hallazgos de la revisión**, sin corregir en ese momento:
    1. Criterios sin scenario: ninguno, los 9 tenían el suyo. Hueco frente
       a la regla 2 de `CLAUDE.md`: ningún scenario probaba un RR completo
       con valores fuera de rango, que no emite `CallQuality` pero sí
       `RtcpStats`.
    2. Sockets, hilos o tiempo real: ninguno.
       - El 2.7 parseaba con `RtcpPacket::from_bytes`, que necesita un
         `Logger`, y `Logger::new` escribe en `logs/`.
       - La excepción (A) ya estaba declarada.
       - El 2.5 hablaba del "reporte del segundo", aunque el test no usa
         hilos.
    3. Contradicciones:
       - El MODIFIED del RR decía que los bloques ajenos "se ignoran", pero
         no explícitamente "ni `RtcpStats` ni `CallQuality`".
       - "LSR y DLSR de cada bloque de reporte" quedaba sin modificar.
         Guardaba el LSR sin condición y usaba `last_sr_arrival`, lo que
         contradecía al SR modificado.
       - D6 (`clock_rate` 0 no emite `RtcpStats`) no estaba en la spec.
       - El 2.7 cruza capabilities.
       - Las líneas "Implementación" de BYE y PLI estaban desactualizadas.
       - Las Observaciones A, B y C de `rtcp-statistics` quedaban
         desactualizadas.
       - §4 de `spec_indicador_calidad.md` decía `PeerState`.
       - Al Background del Hito 2 le faltaba el `now: Duration`.
    4. Tareas sobre `src/server/` o el formato en el cable: ninguna.
  - **Correcciones aplicadas** (el usuario dejó el 2.7 cruzando
    capabilities):
    - `specs/rtcp-statistics/spec.md`:
      - El scenario 2.7 pasa a llamarse
        `calidad_2_7_rr_truncado_o_fuera_de_rango_sin_eventos_de_calidad`.
        Suma el RR completo con jitter de 11 s (990 000 ticks), que emite
        `RtcpStats` y ningún evento de calidad, y parsea con
        `RrPacket::from_bytes`.
      - MODIFIED del RR: los bloques sobre otros SSRC "no emiten
        `RtcpStats` ni eventos de calidad".
      - MODIFIED nuevo de "LSR y DLSR de cada bloque de reporte": el LSR se
        guarda solo si la entrada existe, con `last_sr_at` como `Duration`
        desde `call_start`. El scenario de DLSR va de 10 s a 11,5 s, e
        implementación en `process_rtcp` y `compute_dlsr`.
      - MODIFIED del SR: con `clock_rate` 0 guarda el LSR y no emite
        `RtcpStats`.
      - MODIFIED de BYE y PLI: solo cambia la línea "Implementación"
        (`process_rtcp` y `RtcpOutcome`). Texto y scenarios, iguales.
    - `specs/call-quality/spec.md`:
      - El AND del 2.1 dice que el bloque sobre 2222 no emite evento de
        calidad ni `RtcpStats`.
      - El 2.5 dice "se llama a `reception_report` para bob".
    - `design.md`:
      - D5 remite a los MODIFIED de LSR y SR, y al `clock_rate` 0.
      - D7: 2.7 con `RrPacket::from_bytes` y el caso de 11 s; 2.1 sin
        `RtcpStats` para 2222; 2.8 con `git worktree`.
    - `proposal.md`: la capability `rtcp-statistics` menciona el LSR, el
      `Duration`, y BYE y PLI.
    - `tasks.md`:
      - La 1.4 saca los bytes de un `git worktree` temporal sobre
        `v0.1.0-baseline` y lo borra al terminar.
      - Task nueva 3.5: al archivar, marcar las Observaciones A, B y C como
        "corregida en call-quality-rtcp". Quedan 14 tareas.
    - `docs/feature/test_aceptacion_calidad.md`:
      - El 2.7 suma el RR con jitter de 11 s.
      - El Background del Hito 2 dice "reloj: NTP compacto inyectado, y
        now: Duration desde call_start, inyectado".
    - `docs/feature/spec_indicador_calidad.md` §4: "una función pura sobre
      el mapa de `PeerInfo` que reciba un `RtcpPacket`".
  - `openspec validate call-quality-rtcp --strict` →
    `Change 'call-quality-rtcp' is valid`.
- Intervenciones: el usuario fijó las 10 correcciones y decidió dejar el 2.7
  cruzando capabilities.
- Commit / PR: pendiente.

### 2026-10-26 · Paso 7 · Hito 2, tests en rojo (tasks 1.1 a 1.5)
- Pedido: escribir un test por criterio, del 2.1 al 2.9, con el estado de test
  sin sockets del design y las firmas nuevas sin lógica, y registrar qué falla
  y por qué. Los criterios de regresión (2.6 y 2.8) pueden pasar desde el
  inicio.
- Prompt o spec: tres prompts, en orden.
  ```
  /opsx:apply call-quality-rtcp
  Hacé solo el grupo de tareas de tests: un test por criterio 2.1 a 2.9, con el
  nombre calidad_2_M_<descripcion>, usando el estado de test sin sockets que
  define el design.md. Para que compile, agregá solo las firmas nuevas (la
  función pura, EngineEvent::CallQuality) con cuerpos mínimos, sin lógica.
  Corré cargo test calidad_2_ y mostrame cuáles fallan y por qué. Los criterios
  de regresión (2.6 y 2.8) pueden pasar desde el inicio: indicalo. Después pará.
  ```
  ```
  Mi prompt anterior se contradecía; vale el change. Hacé la task 1.2 tal como
  está escrita: mové la lógica actual de rtcp_handler_thread a process_rtcp sin
  cambiar comportamiento (con el RR que todavía inserta en remote_stats y la
  pérdida acumulada), los constructores PeerInfo::new y RemoteRtcpStats::new en
  lugar de los literales, y los campos expected_prior, received_prior y last_sr_at
  sin usar todavía. Lo nuevo (CallQuality, reception_report) sigue sin lógica.
  Después corregí con /opsx:update solo la cuenta de la task 1.5: "--skip calidad_"
  da 107 y los calidad_1_ 14 (121 en total sin los calidad_2_).
  Corré cargo test calidad_2_ y mostrame el resultado: 2.6 y 2.8 tienen que
  pasar; el resto fallar, con 2.3 y 2.4 fallando por el comportamiento viejo.
  ```
  ```
  Usá la skill roomrtc-bitacora para registrar la etapa tests en rojo del Hito 2:
  el primer intento con stubs vacíos (2.6 fallando porque mi prompt se
  contradecía; sus salidas se reemplazaron), la corrección haciendo la task 1.2
  como estaba escrita, el resultado final de cargo test calidad_2_ (2.6 y 2.8
  pasan; 2.3, 2.4 y 2.7 fallan por el comportamiento viejo; el resto por falta de
  eventos), el /opsx:update de la task 1.5 y el hash del commit de los tests en
  rojo (<hash>).
  ```
  Spec: `openspec/changes/call-quality-rtcp/`, tasks 1.1 a 1.5 (grupo "Tests
  de aceptación del Hito 2 (fase roja)").
- Resultado:
  - **Conflicto detectado al empezar.** La task 1.2 pedía mover la lógica
    actual a `process_rtcp`. El primer prompt pedía firmas "sin lógica".
    Claude siguió el prompt y avisó que, con stubs vacíos, el 2.6 no podía
    pasar.
  - **Primer intento, con stubs vacíos:**
    - 1.1: `.claude/fase-roja` creado.
      `git check-ignore -v .claude/fase-roja` →
      `.gitignore:27:.claude/fase-roja`.
    - Bytes de referencia del 2.8: se sacaron de un `git worktree` temporal
      sobre `v0.1.0-baseline` (`847ceab`), con un test temporal que
      serializa el RR de `rr_tests` y el SR de `sr_tests`.
      - Salida en
        `docs/experimento/salidas/paso-7-hito2-bytes-linea-base.txt`.
      - RR:
        `[129, 201, 0, 7, 0, 0, 4, 210, 0, 0, 38, 148, 1, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0, 5, 0, 0, 0, 6]`.
      - SR:
        `[128, 200, 0, 6, 0, 0, 39, 15, 0, 0, 0, 0, 0, 1, 182, 105, 0, 6, 204, 126, 0, 0, 0, 100, 0, 0, 0, 200]`.
      - Después se borró el worktree; `git worktree list` muestra solo el
        principal.
    - Firmas agregadas:
      - `QualityDirection`, `CallQualityEvent` y `EngineEvent::CallQuality`
        en `rtc_engine.rs`;
      - la rama vacía en `video_screen.rs`;
      - `LocalSsrcs`, `RtcpContext`, `RtcpOutcome` y `process_rtcp` y
        `reception_report` vacíos en `thread.rs`;
      - `PeerInfo::new` y `RemoteRtcpStats::new`;
      - `build_reception_reports(&mut PeerInfo, now)`.
    - Tests: 7 en un módulo de tests nuevo de `thread.rs` y 2 (2.4 y 2.8)
      en `packet_tests` de `packet.rs`.
      - El fixture arma bob con `PeerInfo::new`, sin `PeerState` ni
        sockets.
      - El 2.7 parsea con `RrPacket::from_bytes`.
    - Resultado: `cargo test calidad_2_` →
      `FAILED. 1 passed; 8 failed`. Solo pasaba el 2.8. **El 2.6 fallaba**:
      el stub no emitía `Bye(2222)` (`left: 0`, `right: 1`).
    - Un comentario del fixture contenía el texto `Instant::now`, que hacía
      saltar el grep de la regla 4. Se reescribió.
    - Las salidas de este intento se reemplazaron después por las de la
      corrección; no quedan en el repo.
    - Al cerrar el intento, quedaron sin marcar la 1.2 (solo firmas) y la
      1.5 (su cuenta esperaba 121 con `--skip calidad_`, pero ese filtro
      excluye también los 14 del Hito 1).
  - **Corrección: task 1.2 tal como estaba escrita.**
    - `process_rtcp` recibió la lógica de BYE, SR, RR y PLI tal cual. El RR
      sigue insertando en `remote_stats` y la pérdida sigue acumulada.
    - El hilo quedó como envoltorio:
      - hace el lock y llama a `process_rtcp`;
      - actualiza `last_seen` del `bye_peer`;
      - envía los eventos fuera del lock;
      - hace el `store` del PLI;
      - mantiene los logs de BYE, PLI y SR.
    - Reloj y SSRC locales del handler: provisoriamente en `Duration::ZERO`
      y 0 hasta la task 2.5.
    - `RemoteRtcpStats::new` reemplazó 4 literales (`thread.rs`,
      `video_threads.rs`, `audio_threads.rs` y `set_peer_ssrc`).
      `PeerInfo::new` reemplazó 2 (`add_peer` e `insert_dummy_peer`, con
      `..PeerInfo::new(..)`).
    - Campos nuevos sin usar: `expected_prior`, `received_prior` y
      `last_sr_at` (el SR ya guarda `last_sr_at = ctx.now`).
      `compute_dlsr(stats, now)` sigue midiendo con el `Instant` viejo.
    - Se quitaron 3 imports que quedaron sin uso en los tests de `peer.rs`.
    - `reception_report` devuelve los bloques y ningún evento.
    - `cargo test -- --skip calidad_2_` → `121 passed; 0 failed` (la
      verificación de la 1.2).
  - **`/opsx:update` de la task 1.5**: solo cambió la cuenta. Ahora dice que
    `cargo test -- --skip calidad_` da 107 pasan y `cargo test calidad_1_`
    da 14 (121 en total sin los `calidad_2_`).
    `openspec validate call-quality-rtcp --strict` →
    `Change 'call-quality-rtcp' is valid`.
  - **Resultado final de la fase roja**:
    - Salidas en `docs/experimento/salidas/`:
      `paso-7-hito2-fase-roja-cargo-test-calidad.txt`,
      `paso-7-hito2-fase-roja-cargo-test-skip-calidad.txt` y
      `paso-7-hito2-fase-roja-cargo-test-calidad-1.txt`.
    - `cargo test calidad_2_` → `FAILED. 2 passed; 7 failed`.

      | Test | Resultado | Motivo |
      |---|---|---|
      | 2.6 BYE y PLI | pasa | regresión: la lógica movida emite `Bye` y pide el keyframe |
      | 2.8 bytes de la línea base | pasa | regresión: bytes idénticos a `v0.1.0-baseline` |
      | 2.3 | falla | comportamiento viejo: `remote_stats.is_empty()` falla, porque el RR crea la entrada 1111 |
      | 2.4 | falla | comportamiento viejo: el segundo intervalo da 12, no 0 (pérdida acumulada) |
      | 2.7 | falla | comportamiento viejo: el RR con `report_count` 2 y un bloque emite 1 `RtcpStats`, no 0 |
      | 2.1, 2.2, 2.9 | fallan | falta de eventos: 0 `CallQuality`, se esperaba 1 |
      | 2.5 | falla | falta de eventos: `reception_report` devuelve 0 eventos |

    - `cargo test -- --skip calidad_` → `107 passed; 0 failed`.
    - `cargo test calidad_1_` → `14 passed; 0 failed`.
    - `cargo test calidad_ -- --list` → 23 tests.
    - `cargo fmt --all -- --check` → exit 0.
    - `cargo clippy --all-targets` → los 2 avisos de la línea base
      (`sort_by_key` e iterar sobre los valores del mapa).
    - `cargo clippy --lib --bins -- -D clippy::unwrap_used -D clippy::expect_used`
      → exit 0.
  - Tasks: 1.1 a 1.5 marcadas. `openspec instructions apply` →
    `{'total': 15, 'complete': 5, 'remaining': 10}`.
    `.claude/fase-roja` sigue creado para el grupo 2.
- Intervenciones:
  - El usuario reconoció que su primer prompt contradecía el change y pidió
    hacer la task 1.2 tal como estaba escrita.
  - Pidió el `/opsx:update` de la cuenta de la 1.5.
  - Hizo el commit `7051543` fuera de Claude.
- Commit / PR: `7051543 test: tests de aceptación del hito 2 (en rojo)`
  (2026-10-26 10:30:15 -0300, del usuario): 13 archivos, 941 inserciones y
  240 borrados. Incluye las 4 salidas, `tasks.md` y los 8 archivos de
  `src/`. La rama `feat/calidad-h2-rtcp` no está publicada:
  `git ls-remote --heads origin feat/calidad-h2-rtcp` sale vacío. PR
  pendiente. Esta entrada queda sin commitear.

### 2026-10-26 · Paso 7 (aclaración) · roomrtc-verify avisa si los tests tocaron test_credentials.csv
- Pedido: agregar a la skill `roomrtc-verify` un último paso que, después de
  los tests, avise si `test_credentials.csv` quedó modificado o borrado y
  sugiera restaurarlo.
- Prompt o spec:
  ```
  Agregá a la skill roomrtc-verify un último paso: si después de correr los tests
  git status muestra test_credentials.csv modificado o borrado, avisarlo y sugerir
  git restore test_credentials.csv (es un defecto preexistente de los tests del
  servidor, fuera del alcance). Registralo en la bitácora.
  ```
- Resultado:
  - Se agregó a `.claude/skills/roomrtc-verify/SKILL.md` la sección
    "## 6. `test_credentials.csv` después de los tests". Corre
    `git status --short -- test_credentials.csv`:
    - si sale vacío, no hay nada que avisar;
    - si sale ` M` o ` D`, agrega al final del reporte un aviso con esa
      línea y sugiere `git restore test_credentials.csv`.
  - La skill no restaura el archivo, porque no edita nada, y el aviso no
    cuenta como falla ni cambia el veredicto.
  - Antecedente: es el defecto observado en la entrada "Hito 1, cierre"
    (observación ampliada sobre `test_credentials.csv`). En 12 corridas de
    `cargo test --lib server::storage` hubo 7 sin cambios, 3 con `D` y 2
    con `M`.
  - En el momento de este cambio, `git status --short -- test_credentials.csv`
    sale vacío.
  - La skill no se probó en esta entrada; se va a ejercitar en la
    verificación del Hito 2 (grupo 3 de `call-quality-rtcp`).
- Intervenciones: ninguna.
- Commit / PR: pendiente (sin commit).

### 2026-10-26 · Paso 7 · Hito 2, implementar (tasks 2.1 a 2.5)
- Pedido: implementar el grupo 2 de `call-quality-rtcp`, correr
  `cargo test calidad_2_` y `cargo test` al terminar, y tildar las tareas.
- Prompt o spec: dos prompts, en orden.
  ```
  Seguí con los grupos de tareas de implementación de call-quality-rtcp, de a
  uno. Después de cada grupo corré cargo test calidad_2_ y cargo test, y tildá
  las tareas hechas en tasks.md.
  ```
  ```
  Commiteé la implementación (<hash>). Usá la skill roomrtc-bitacora para
  registrar la etapa implementar del Hito 2: las tasks 2.1 a 2.5 con el resultado
  de cada par, el borrado de rtp_handler_thread y de calc_fraction_lost, el
  _logger quitado de rtcp_sender_thread como decisión fuera de las tasks, y el
  hash. Después ejecutá las tasks 3.1 a 3.4 y tildalas (la 3.5 va en el archive).
  ```
  Spec: `openspec/changes/call-quality-rtcp/`, grupo "2. Implementación"
  (tasks 2.1 a 2.5; design D1 a D6).
- Resultado:
  - El grupo 2 es el único de implementación. Se hizo entero y se corrió
    `cargo test calidad_2_` después de cada par de tareas:

    | Tareas | Qué se hizo | `cargo test calidad_2_` |
    |---|---|---|
    | 2.1 y 2.2 | `process_rtcp`: el SR solo actualiza `last_sr_ntp` y `last_sr_at` si la entrada existe y emite `RtcpStats` solo si `jitter_ms` da `Ok` (`clock_rate` distinto de 0). El RR descarta el paquete si `report_count != reports.len()`, no toca `remote_stats`, ignora los bloques que no son sobre `ctx.local` (`local_media`: video → 90 000, audio → 48 000), convierte el jitter con `quality::jitter_ms` y emite `CallQuality` de envío solo si `QualitySample::new` da `Ok` | `7 passed; 2 failed` (2.4 y 2.5) |
    | 2.3 y 2.4 | `build_reception_reports` calcula `fraction_lost` con `interval_fraction_lost` sobre los deltas de `expected_prior` y `received_prior` (con restas `wrapping`) y los actualiza. `reception_report` emite un `CallQuality` de recepción por bloque, con el medio según `clock_rate` y RTT `None` | `ok. 9 passed; 0 failed` |
    | 2.5 | Ver abajo | `ok. 9 passed; 0 failed` |

  - Tarea 2.5:
    - `RtcEngine::spawn_threads` crea un único `call_start = Instant::now()`.
    - `rtcp_handler_thread` recibe `LocalSsrcs` (SSRC de video y audio de
      `connection`) y `call_start`, y arma `RtcpContext` por paquete
      (`call_start.elapsed()`, `(now_ntp() >> 16) as u32`).
    - `rtcp_sender_thread` recibe `event_tx` y `call_start`. Dentro del lock
      llama a `reception_report` sobre los peers activos del estado real,
      con `values_mut()`.
    - `compute_dlsr` usa `now.saturating_sub(last_sr_at)`, y se eliminó el
      campo `last_sr_arrival`.
  - Borrados:
    - `rtp_handler_thread` (`thread.rs`), que no tenía llamadores.
    - `calc_fraction_lost` (`packet.rs`), que cierra el hallazgo 4 del
      Hito 1.
    - Las tres conversiones de jitter duplicadas de `thread.rs` se
      reemplazaron por `quality::jitter_ms`, que cierra el hallazgo 5.
    - Además se quitaron los imports que quedaron sin uso
      (`update_remote_rtcp_stats`; `RemoteRtcpStats` pasó a los tests).
  - Decisión fuera de las tasks: se quitó el parámetro `_logger` de
    `rtcp_sender_thread`, que no se usaba. Al sumar `event_tx` y
    `call_start` habría quedado con 8 parámetros y `clippy::too_many_arguments`
    avisa desde 8. Con el cambio queda en 7. `rtcp_handler_thread` también
    quedó en 7 parámetros. Claude lo informó al usuario como cambio no
    pedido.
  - Después del grupo:
    - `cargo test` → `ok. 130 passed; 0 failed`.
    - `cargo clippy --all-targets` → los 2 avisos de la línea base
      (`sort_by_key` e iterar sobre los valores del mapa), sin nuevos.
    - `cargo clippy --lib --bins -- -D clippy::unwrap_used -D clippy::expect_used`
      → exit 0.
    - `cargo fmt --all -- --check` → exit 0.
    - `grep -rn "rtp_handler_thread\b\|calc_fraction_lost\|last_sr_arrival" src`
      sale vacío.
  - Tasks 2.1 a 2.5 tildadas. `openspec instructions apply` →
    `{'total': 15, 'complete': 10, 'remaining': 5}`.
- Intervenciones: el usuario hizo los commits fuera de Claude.
- Commit / PR:
  - `28b3a0e feat: calidad de la llamada en el motor RTCP (hito 2)`
    (2026-10-26 10:40:33 -0300): 6 archivos, 318 inserciones y 175 borrados
    (código, `tasks.md` y bitácora hasta la entrada de la fase roja).
  - `c4d32ef`, con el mismo mensaje (10:43:19): la skill `roomrtc-verify`
    (+16) y la entrada de `test_credentials.csv` en la bitácora (+31).
  - El prompt trae el marcador `<hash>`; los hashes salen de `git log`.
  - Rama sin publicar (`git ls-remote --heads origin feat/calidad-h2-rtcp`
    sale vacío). PR pendiente. Esta entrada queda sin commitear.

### 2026-10-26 · Paso 7 · Hito 2, correcciones del code review
- Pedido: correr `/code-review` sobre la rama del Hito 2, verificar cada uno de
  los 7 hallazgos contra el código y clasificarlos. Corregir en este change los
  hallazgos 1, 2, 5 y 6, pasando primero por OpenSpec y por una fase roja, y
  documentar el 3, el 4 y el 7.
- Prompt o spec: tres prompts, en orden. El primero fue el comando, sin
  argumentos (corrió en segundo plano):
  ```
  /code-review
  ```
  ```
  Clasificación del code review (verificá cada punto contra el código antes de actuar):
  - Arreglar ahora: 1, 2, 5 y 6.
  - 3: verificá si con la cámara apagada el cliente igual manda RTP de video
    (frames negros). Si es así, alcanza con documentarlo; si no, avisame.
  - 4: dejarlo (riesgo documentado). Verificá con un test que un SDES típico no
    genera CallQuality.
  - 7: no aplica; con la opción (a) hay un tracker por sentido y por medio, así
    que cada uno recibe una muestra por segundo. Anotalo para el Hito 3.

  1. /opsx:update call-quality-rtcp:
     - Sentido recepción (2.5): sin RTP nuevo en el intervalo, reception_report no
       emite CallQuality (así R7 lleva a "Sin datos" a los 5 s si el par se cae).
       Agregalo al escenario 2.5 y al 2.5 de test_aceptacion_calidad.md.
     - LSR y DLSR: si no llegó ningún SR (LSR 0), el DLSR vale 0 (RFC 3550).
       Agregalo al escenario de DLSR y marcá en la tarea 3.5 que la observación del
       DLSR también queda corregida.
     - Tasks nuevas, en un grupo 4: tests que reproduzcan 1 y 2, los arreglos de 1,
       2, 5 y 6, y el test del SDES.
  2. Agregá primero los casos que reproducen 1 y 2 y mostrame que fallan.
  3. Después corregí 1, 2, 5 y 6 y mostrame cargo test (todo en verde) y Clippy.
  Al final: openspec validate call-quality-rtcp --strict y /opsx:verify.
  ```
  ```
  Acepto el ajuste de dlsr_de_1_5_s (con LSR real) y los riesgos documentados de
  RTT sin cámara física y en audio. La sugerencia de get_peer_by_addr la dejamos:
  anotala como mejora posible fuera de alcance. Corré cargo valgrind test --lib y
  guardá la salida. Después usá la skill roomrtc-bitacora para registrar el code
  review del Hito 2: la tabla de los 7 hallazgos con su verificación y
  clasificación (7 fue un falso positivo detectado gracias a la decisión (a) del
  explore), la fase roja de 1 y 2, los arreglos, el ajuste de dlsr_de_1_5_s, el
  test del SDES, el /opsx:verify final y que 138 tests pasan.
  ```
  Spec: `openspec/changes/call-quality-rtcp/`, revisado con `/opsx:update`:
  - `specs/call-quality/spec.md`, "Evento de calidad del sentido recepción":
    solo emite para los bloques con RTP nuevo desde el reporte anterior. El
    escenario 2.5 suma una segunda llamada sin RTP nuevo: el bloque sigue y no
    hay evento.
  - `specs/rtcp-statistics/spec.md`, "LSR y DLSR de cada bloque de reporte":
    con `last_sr_ntp` 0, `dlsr` vale 0 (RFC 3550). Escenario nuevo "DLSR 0 sin
    SR previo". El GIVEN de "DLSR de 1,5 s" pasa a decir que llegó un SR
    (`last_sr_ntp` distinto de 0).
  - `design.md`:
    - D1: `find_peer_by_addr_mut` en `peer.rs`, y log del SR desde el
      paquete.
    - D2: guarda de LSR 0 en `compute_dlsr`.
    - D6: emitir solo con `packets_received != received_prior`, más la nota
      del hallazgo 7 para el Hito 3.
    - D7: los tests nuevos.
    - Riesgos: cámara apagada, sin cámara física y SDES.
    - Non-Goals: unificar `get_peer_by_addr`.
  - `proposal.md`: las dos reglas nuevas y la revisión del code review.
  - `tasks.md`:
    - La 3.5 suma la observación del DLSR de "Otras observaciones" (el
      `grep -c` pasa a dar 4).
    - Grupo nuevo "4. Revisión del code review" (4.1 a 4.8).
  - `docs/feature/test_aceptacion_calidad.md`, criterio 2.5: sin RTP nuevo, el
    bloque se sigue enviando pero no hay evento de calidad.
- Resultado:
  - `/code-review` informó 7 hallazgos sobre el diff del Hito 2. El reviewer
    no compiló ni corrió nada. Claude verificó cada uno contra el código antes
    de actuar:

    | # | Hallazgo | Verificación | Decisión |
    |---|---|---|---|
    | 1 | `reception_report` emite `CallQuality` de recepción cada segundo aunque no llegue RTP, y R7 nunca lleva a "Sin datos" si el par se cae sin BYE | Confirmado: con las stats congeladas, `interval_fraction_lost(0, 0)` da 0 y se emite "pérdida 0 %" cada segundo (`thread.rs`, `reception_report`) | Corregido |
    | 2 | `compute_dlsr` da DLSR distinto de 0 sin SR previo, porque `last_sr_at` arranca en `Duration::ZERO` | Confirmado: con LSR 0, el DLSR es el tiempo desde `call_start` (`packet.rs`, `compute_dlsr`) | Corregido |
    | 3 | Sin RTT de envío para el audio ni para el video con la cámara apagada | Video: con la cámara apagada, `camera.rs` manda `black_frame_data` al encoder, así que sale RTP de video y el par acepta el SR. Audio: el SR sale solo con el SSRC de video, así que el audio siempre va con LSR 0 (ya figuraba en Riesgos). Sin cámara física, `start_camera` devuelve `Err` y no sale RTP de video | Documentado en Riesgos; el usuario acepta los casos sin cámara física y de audio |
    | 4 | Los tipos RTCP desconocidos (SDES, APP, XR) se parsean como RR | Confirmado en `RtcpPacket::from_bytes`; ya estaba en Riesgos | Riesgo documentado, más el test `sdes_tipico_no_emite_calidad` |
    | 5 | `peer_by_addr_mut` (`thread.rs`) copia `PeerState::get_peer_by_addr_mut` (`peer.rs`) | Confirmado: copia literal | Corregido |
    | 6 | El log del SR se arma desde los `RtcpStats` emitidos, así que un SR sin evento no se loguea | Confirmado: el log dependía de `source == Sr` | Corregido |
    | 7 | Unas 4 muestras por segundo hacen que la histéresis de R6 dependa de la cantidad de streams | No aplica: con la opción (a), hay un tracker por sentido y por medio y cada uno recibe una muestra por segundo | Falso positivo; anotado en D6 para el Hito 3 |

  - `/opsx:update`: la primera corrida de
    `openspec validate call-quality-rtcp --strict` dio exit 1 con
    `[WARNING] call-quality/spec.md: ADDED "Evento de calidad del sentido recepción": Requirement text is very long (>500 characters)`.
    Claude movió la justificación de R7 al escenario y a D6, y la segunda
    corrida dio `Change 'call-quality-rtcp' is valid`.
  - Tasks 4.1 a 4.3, fase roja (sin `.claude/fase-roja`):
    - Primera corrida: `test result: FAILED. 1 passed; 3 failed`. También
      falló `sdes_tipico_no_emite_calidad`, por un error de Claude al contar
      bytes en el test (`left: 32` / `right: 28`): el relleno del chunk eran
      3 ceros, no 7. Se corrigió el test, no el código.
    - Segunda corrida: `test result: FAILED. 2 passed; 2 failed`:
      - `dlsr_cero_sin_sr_previo`: `left: 1966080` / `right: 0` (30 s ×
        65 536; hallazgo 2).
      - `calidad_2_5_reporte_propio_emite_calidad_de_recepcion`:
        `assertion failed: calidad(&events).is_empty()` (hallazgo 1).
      - `sdes_tipico_no_emite_calidad` pasa desde el principio: el SDES de 28
        bytes no completa un bloque de 24, el `report_count` no coincide y
        `process_rtcp` lo descarta.
    - Salida: `docs/experimento/salidas/paso-7-hito2-review-fase-roja.txt`.
  - Tasks 4.4 a 4.7:
    - Hallazgo 1: `reception_report` anota, antes de
      `build_reception_reports`, qué SSRC tienen
      `packets_received != received_prior` y solo emite eventos para esos. El
      bloque se sigue mandando en el RR, así que el cable no cambia.
    - Hallazgo 2: `compute_dlsr` devuelve 0 si `last_sr_ntp` es 0.
    - Hallazgo 5: la función libre `find_peer_by_addr_mut` (`peer.rs`) la usan
      `PeerState::get_peer_by_addr_mut` y `process_rtcp`. Se borró
      `peer_by_addr_mut` de `thread.rs`.
    - Hallazgo 6: `rtcp_handler_thread` loguea
      `[RTCP] SR recibido de {addr} (ssrc …, NTP compacto …)` desde el paquete,
      en el mismo `match` que BYE y PLI. Se sacó el log que salía de los
      eventos.
  - Ajuste de `dlsr_de_1_5_s_desde_last_sr_at`: con el arreglo del hallazgo 2,
    el test falló, porque su fixture fijaba solo `last_sr_at` y dejaba LSR en 0
    (ahora significa "no llegó ningún SR"). Claude comprobó que el test no está
    en la línea base: `git show v0.1.0-baseline:src/client/rtcp/packet.rs` no
    lo tiene, y lo agregó `606f8fc` en este change. Por eso no lo cubre la
    regla 3. Le agregó `last_sr_ntp = 0xBBBB_CCCC` y ajustó el GIVEN de
    su escenario. El usuario aceptó el ajuste.
  - Task 4.8 y verificación final:
    - `cargo test` → `test result: ok. 138 passed; 0 failed` (136 + 2:
      `dlsr_cero_sin_sr_previo` y `sdes_tipico_no_emite_calidad`). Salida:
      `docs/experimento/salidas/paso-7-hito2-review-cargo-test.txt`.
    - `cargo clippy --all-targets` → los 2 avisos de la línea base
      (`sort_by_key` e iterar sobre los valores del mapa). Salida:
      `docs/experimento/salidas/paso-7-hito2-review-cargo-clippy.txt`.
    - `cargo clippy --lib --bins -- -D clippy::unwrap_used -D clippy::expect_used`
      → exit 0.
    - `cargo fmt --all -- --check` → exit 0.
    - `cargo test calidad_ -- --list` → 23 nombres.
    - `git diff --stat v0.1.0-baseline -- src/server/` → vacío.
    - `cargo valgrind test --lib` → exit 0,
      `test result: ok. 138 passed; 0 failed`, sin errores ni fugas
      informados. Salida:
      `docs/experimento/salidas/paso-7-hito2-review-cargo-valgrind.txt`.
    - `openspec validate call-quality-rtcp --strict` → válido.
  - `/opsx:verify` final:
    - Tasks: 22/23. La única pendiente es la 3.5, que por diseño se hace en el
      archive. Es el único CRITICAL.
    - Los 9 requisitos están implementados y los 22 escenarios tienen test.
      Sin warnings.
    - 1 sugerencia: `PeerState::get_peer_by_addr` (la versión inmutable)
      conserva su propia copia de la regla de dirección. Queda anotada en los
      Non-Goals de `design.md` como mejora posible fuera de alcance.
  - Archivos de `src/` modificados en esta etapa: `peer.rs`, `rtcp/packet.rs` y
    `thread.rs`, todos dentro de "Impact" de `proposal.md`.
- Intervenciones:
  - El usuario clasificó los 7 hallazgos y pidió verificar el 3 y el 4 antes
    de decidir.
  - **El hallazgo 7 fue un falso positivo**, detectado gracias a la decisión
    (a) del explore del Hito 2: un evento por bloque y un `QualityTracker` por
    sentido y por medio. El reviewer contó las muestras de todos los streams
    juntos (unas 4 por segundo). Con un tracker por sentido y por medio, cada
    uno recibe una muestra por segundo, y los "3 reportes seguidos" de R6
    siguen contando reportes.
  - En el hallazgo 3, Claude avisó que hay dos casos que la cámara apagada no
    explica: sin cámara física no hay RTP de video ni RTT de envío, y el audio
    nunca tiene LSR. El usuario los aceptó como riesgos documentados.
  - El usuario aceptó el ajuste de `dlsr_de_1_5_s_desde_last_sr_at` y pidió
    dejar la sugerencia de `get_peer_by_addr` como mejora fuera de alcance.
  - La validación estricta obligó a acortar el requisito de recepción (ver
    Resultado).
  - Claude guardó primero las salidas como `paso-8-…` y las renombró a
    `paso-7-…` antes de registrar la etapa, porque el Hito 2 es el paso 7.
- Commit / PR: pendiente (sin commit). Rama `feat/calidad-h2-rtcp`, sin
  publicar.

### 2026-10-26 · Paso 7 · Hito 2, cierre: roomrtc-verify y archive
- Pedido: verificar el Hito 2 con `roomrtc-verify` y archivar
  `call-quality-rtcp` sincronizando sus specs. Además, acortar los 3
  requisitos que superaban el límite de 500 caracteres sin cambiar reglas,
  completar la task 3.5 sobre los archivos ya archivados y registrar el
  archive.
- Prompt o spec: seis prompts, en orden. El primer `/opsx:archive` se
  interrumpió, porque el usuario rechazó la pregunta de cómo resolver los
  requisitos largos, y se volvió a enviar igual.
  ```
  Verificá el hito 2 con la skill roomrtc-verify
  ```
  ```
  /opsx:archive call-quality-rtcp
  ```
  ```
  /opsx:archive call-quality-rtcp
  ```
  ```
  Al acortar los 3 requisitos, mostrame el diff de cada uno antes y después: no
  puede cambiar ninguna regla (SHALL), solo moverse detalle de "Implementación"
  a los escenarios o al design. Aplicá el mismo texto acortado en el delta del
  change (openspec/changes/call-quality-rtcp/specs/rtcp-statistics/spec.md), así
  el change archivado y la spec principal coinciden. Después corré
  openspec validate --specs --strict y openspec validate call-quality-rtcp --strict.
  ```
  ```
  Hacé la task 3.5 ahora, sobre los archivos ya archivados:
  - En openspec/specs/rtcp-statistics/spec.md, marcá las 4 observaciones (A, B, C
    y la del DLSR sin SR) como "corregida en call-quality-rtcp", sin borrar su
    texto.
  - Tildá la 3.5 en openspec/changes/archive/2026-10-26-call-quality-rtcp/tasks.md.
  - Corré openspec validate --specs --strict y mostrame el resultado.
  Después usá la skill roomrtc-bitacora para registrar el archive del Hito 2: la
  sincronización, los 3 requisitos acortados por el límite de 500 caracteres (sin
  cambiar reglas), que el archive se hizo antes de la 3.5 y se completó después,
  y el resultado de las validaciones.
  ```
  Spec: `openspec/changes/archive/2026-10-26-call-quality-rtcp/`:
  - `specs/call-quality/spec.md`: 4 requisitos ADDED. Son los eventos de
    calidad de envío y de recepción, BYE y PLI sin eventos de calidad, y el
    formato de RTCP en el cable sin cambios.
  - `specs/rtcp-statistics/spec.md`:
    - 2 ADDED: pérdida por intervalo en los bloques de reporte y
      estadísticas de recepción solo desde RTP.
    - 5 MODIFIED: LSR y DLSR, y procesamiento de SR, RR, BYE y PLI.
  - Ahora sincronizados en `openspec/specs/`.
- Resultado:
  - **`roomrtc-verify`**, con base `10520eb` (merge del PR #4, último commit
    del Hito 1; no hay tag del hito) y el código commiteado hasta `e61fc4c`:
    "listo para cerrar".
    - `cargo test` → `test result: ok. 138 passed; 0 failed; 0 ignored`.
    - `cargo clippy --all-targets` → los 2 avisos de la línea base
      (`video_jitter_buffer.rs:268:24` y `ice/agent.rs:103:9`).
    - `cargo fmt --all -- --check` → exit 0.
    - De los 107 tests de la línea base no falta ninguno: `comm -23` sale
      vacío.
    - No hay `#[ignore]` nuevo.
    - No se quitó ningún `assert`. El único cambio a un test existente es
      el helper `insert_dummy_peer` (`peer.rs`), que pasó a usar
      `..PeerInfo::new(..)`. Se comparó campo por campo con el literal
      anterior y no cambia lo que se compara.
    - Los criterios 2.1 a 2.9 tienen un test cada uno y los 9 pasan.
    - `test_credentials.csv` está sin cambios.
  - **Primer `/opsx:archive`**:
    - Estado: 4 artefactos en `done` y tasks 22/23. Faltaba la 3.5, que dice
      "Al archivar".
    - El usuario eligió "Sincronizar ahora". La sync se hizo con un script
      del scratchpad (`sync.py`), que reemplaza cada bloque MODIFIED entero
      y agrega los ADDED al final de `## Requirements`. Resultado:
      `call-quality/spec.md: 4 ADDED, 0 MODIFIED` y
      `rtcp-statistics/spec.md: 2 ADDED, 5 MODIFIED`.
    - `openspec validate --specs --strict` dio
      `Totals: 1 passed, 1 failed (2 items)`, con 3 avisos
      `Requirement text is very long (>500 characters)` en rtcp-statistics.
      Antes de la sync pasaba: se comprobó con `git stash` sobre
      `openspec/specs` y la validación dio `2 passed`.
    - Los 3 requisitos eran MODIFIED: LSR y DLSR (704 caracteres), SR (624) y
      RR (688). `openspec validate call-quality-rtcp --strict` no los había
      detectado porque en el change solo controla el largo de los ADDED.
    - Claude no archivó y preguntó cómo seguir. El usuario rechazó la
      pregunta e interrumpió.
  - **Segundo `/opsx:archive`**:
    - Se comprobó que los 11 bloques del delta estaban en las specs
      principales tal cual (`OK` en los 11) y sin encabezados de delta.
    - El usuario eligió "Archivar ahora", con la 3.5 sin hacer y los 3 avisos
      todavía abiertos.
    - El change se movió a
      `openspec/changes/archive/2026-10-26-call-quality-rtcp/`, junto con
      `.openspec.yaml`, y `openspec list` quedó sin changes activos.
    - **El archive se hizo antes de completar la task 3.5.**
  - **Los 3 requisitos acortados**, sin cambiar reglas:
    - Largos: LSR y DLSR pasó de 704 a 482, SR de 624 a 496 y RR de 688 a 492.
    - Las 19 apariciones de SHALL siguen. Comparando las oraciones con SHALL
      antes y después, 4 cambiaron. En esas 4 solo se quitaron paréntesis
      explicativos o se reformuló sin cambiar el sentido.
    - Las reglas sin SHALL siguen en el texto: entrada inexistente (R9),
      `clock_rate` 0, RR truncado (R5), dirección desconocida y bloques
      sobre otros SSRC.
    - Qué se movió y adónde:
      - Las 3 líneas "Implementación:": `process_rtcp` (ramas Sr y Rr) y
        `compute_dlsr` ya figuraban en D1, D2 y D5 del design archivado. No se
        agregó texto al design.
      - `(ntp >> 16) as u32` y "1/65536 s": al THEN del escenario "LSR desde
        el NTP del SR".
      - El reloj de video (90 000 Hz): al THEN de "RR con un bloque". El de
        audio (48 000 Hz) ya lo cubre `calidad_2_9`.
      - Los campos `cumulative_lost`, `highest_seq` y `jitter_ms` del SR:
        ya estaban en el THEN de "SR de un peer con estadísticas de video".
      - "De una dirección que corresponde a un peer conocido" pasó a "de un
        peer conocido". El requisito sigue diciendo que un RR de una
        dirección desconocida no emite eventos.
      - `EngineEvent::RtcpStats` pasó a `RtcpStats`, que es el mismo tipo.
      - En el RR, además, "por cada bloque de reporte" pasó a "por cada
        bloque", y "los valores del bloque: X, Y y Z tal como llegan" a
        "X, Y y Z tal como llegan en el bloque".
    - Tomó cuatro pasadas: la primera dejó el RR en 528, la segunda en 505, la
      tercera en 492, y la cuarta solo reacomodó una línea de más de 100
      caracteres.
    - El mismo texto se aplicó en la spec principal y en el delta archivado,
      y `diff` confirma que esos bloques son iguales en los dos archivos.
  - **Task 3.5, completada después del archive**:
    - En `openspec/specs/rtcp-statistics/spec.md` se agregó
      `**Estado:** corregida en call-quality-rtcp.` debajo de las
      Observaciones A, B y C y en la viñeta de `compute_dlsr` (DLSR sin SR).
      El diff solo agrega líneas.
    - `grep -c "corregida en call-quality-rtcp"` → 4.
    - 3.5 tildada en el `tasks.md` archivado. Quedan 0 tasks sin tildar.
  - **Validaciones**:
    - `openspec validate --specs --strict`, después de acortar y otra vez
      después de la 3.5 → `✓ spec/call-quality`, `✓ spec/rtcp-statistics`,
      `Totals: 2 passed, 0 failed (2 items)`, exit 0.
    - `openspec validate call-quality-rtcp --strict` en el repo →
      `Unknown item 'call-quality-rtcp'`, porque el change ya estaba
      archivado. Para validarlo, Claude copió `openspec/config.yaml`,
      `openspec/specs/` y el change archivado a una raíz de OpenSpec temporal
      en el scratchpad, sin tocar el repo. Ahí dio
      `Change 'call-quality-rtcp' is valid`, exit 0.
- Intervenciones:
  - El usuario rechazó la pregunta de cómo resolver los 3 requisitos largos
    y volvió a lanzar `/opsx:archive`. En la segunda corrida eligió archivar
    antes de resolverlos y antes de la 3.5.
  - Al pedir el acortamiento, el usuario puso el criterio: ninguna regla
    (SHALL) cambia; solo se mueve detalle a los escenarios o al design.
    Claude avisó que sacando solo "Implementación:" no alcanzaba (quedaban
    576, 544 y 608 caracteres) y movió además los paréntesis explicativos.
  - El usuario pidió aplicar el texto en
    `openspec/changes/call-quality-rtcp/...` y validar el change por
    nombre. Como el change ya estaba archivado, se usaron la ruta
    `archive/2026-10-26-call-quality-rtcp/` y la raíz temporal (ver
    Resultado).
  - El usuario pidió hacer la 3.5 sobre los archivos ya archivados.
- Commit / PR:
  - Esta etapa: pendiente. Sin commitear: specs principales, change
    movido al archivo y esta entrada.
  - Aclaración de la entrada anterior ("Hito 2, correcciones del code
    review"), que decía "pendiente": el commit es
    `e61fc4c fix: hallazgos del code review del hito 2`
    (2026-10-26 11:35:21; 14 archivos, 683 inserciones y 40 borrados).
  - Rama `feat/calidad-h2-rtcp` sin publicar. PR pendiente.

### 2026-10-26 · Paso 7 · Hito 2, cierre del hito
- Pedido: cerrar el Hito 2. Hay que completar lo que falta de cada etapa,
  dejar registrada la decisión sobre el estado de test sin sockets y decir
  qué tests de regresión pasaron desde el inicio.
- Prompt o spec:
  ```
  Usá la skill roomrtc-bitacora para cerrar el Hito 2: completá lo que falte de
  cada etapa, la decisión sobre el estado de test sin sockets y cuáles tests de
  regresión pasaron desde el inicio.
  ```
  Spec: `openspec/changes/archive/2026-10-26-call-quality-rtcp/` (archivada,
  con las 23 tasks tildadas), sincronizada en
  `openspec/specs/call-quality/spec.md` y
  `openspec/specs/rtcp-statistics/spec.md`.
- Resultado:
  - **Etapas del hito y sus commits.** El commit de cada entrada sale de
    `git show <hash> -- docs/experimento/bitacora.md`, buscando qué
    encabezados agrega. Las entradas originales no se modifican.

    | Etapa (entrada) | Commit del trabajo | Commit de la entrada |
    |---|---|---|
    | Apertura del Hito 2 | — (sin código; el change se crea en el propose) | `234758c` (10:03:51) |
    | Explore | — (solo `docs/feature/test_aceptacion_calidad.md`) | `234758c` |
    | Proponer | `234758c docs: propuesta call-quality-rtcp` | `234758c` |
    | Revisar y `/opsx:update` | `234758c` | `234758c` |
    | Tests en rojo (1.1 a 1.5) | `7051543` (10:30:15) | `28b3a0e` (10:40:33) |
    | Aclaración `roomrtc-verify` y `test_credentials.csv` | `c4d32ef` (10:43:19) | `c4d32ef` |
    | Implementar (2.1 a 2.5) | `28b3a0e` (10:40:33) | `606f8fc` (10:58:28) |
    | Verificar (3.1 a 3.4) y primer `/opsx:verify` | `606f8fc` | **no hay entrada** (ver abajo) |
    | Correcciones del code review | `e61fc4c` (11:35:21) | `e61fc4c` |
    | Cierre: `roomrtc-verify` y archive | pendiente (sin commitear) | pendiente |

    Todas las entradas del hito que decían "Commit / PR: pendiente" o "queda
    sin commitear" quedan resueltas con esta tabla, salvo las dos últimas
    filas.
  - **Etapa "verificar" sin entrada propia.** Las tasks 3.1 a 3.4 y el
    primer `/opsx:verify` se hicieron antes del code review, pero no se
    registraron. Lo que sigue sale de `606f8fc` y de sus salidas:
    - `docs/experimento/salidas/paso-7-hito2-verde-cargo-test.txt`:
      `test result: ok. 130 passed; 0 failed` (3.1, 121 + 9).
    - `docs/experimento/salidas/paso-7-hito2-verificacion-reglas.txt`:
      `cargo fmt --all -- --check` exit 0 y `cargo clippy --all-targets`
      con los 2 avisos de la línea base (`video_jitter_buffer.rs:268:24` y
      `ice/agent.rs:103:9`) (3.2).
    - `docs/experimento/salidas/paso-7-hito2-verificacion-alcance.txt`:
      `git diff --stat v0.1.0-baseline -- src/server/` vacío, y
      `git diff --stat 10520eb -- src/` con 8 archivos, 751 inserciones y
      313 borrados (3.3).
    - `docs/experimento/salidas/paso-7-hito2-cargo-valgrind.txt`:
      `test result: ok. 130 passed; 0 failed` (3.4).
    - Cambios de código en `606f8fc`:
      - `rtcp_sender_thread` envía los eventos de recepción después de soltar
        el lock: guarda `(remote_addr, bloques, eventos)` dentro del lock y
        los manda afuera. D4 del design se actualizó en el mismo commit.
      - 6 tests comunes, sin prefijo `calidad_`, para los escenarios de la
        línea base de los requisitos MODIFIED:
        `dlsr_de_1_5_s_desde_last_sr_at`,
        `bye_con_ssrc_desconocido_desde_la_direccion_del_peer`,
        `sr_de_una_direccion_desconocida_no_emite_eventos`,
        `rr_con_un_bloque_emite_rtcp_stats_con_los_valores_del_bloque`,
        `rr_con_dos_bloques_emite_dos_rtcp_stats_en_orden` y
        `sr_de_un_peer_con_estadisticas_de_video_emite_rtcp_stats`.
        La nota de la task 3.1 dice que con ellos la cuenta final es 136.
      - D4 y D5 del design suman el `_logger` quitado y la excepción de
        `set_peer_ssrc`.
    - Pendiente: los prompts de esta etapa y los hallazgos de ese primer
      `/opsx:verify`. No están en esta sesión y no se reconstruyen.
  - **Decisión sobre el estado de test sin sockets**, tomada en el explore y
    aplicada en D1, D2, D3 y D7 del design:
    - Problema: `PeerState::new` exige dos `UdpSocket` y un certificado
      DTLS, y `setup_peer_state` hace `UdpSocket::bind("127.0.0.1:0")`. Eso
      choca con la regla 4 de `CLAUDE.md` (sin red en los tests `calidad_`).
    - Decisión: `process_rtcp` recibe `&mut HashMap<PeerId, PeerInfo>`, no un
      `PeerState`. El fixture arma bob con `PeerInfo::new`, como hace
      `insert_dummy_peer`, con dirección y SSRC fijos y sin sockets.
    - Alternativas descartadas:
      - recibir `&mut PeerInfo`, porque el BYE busca entre todos los peers
        por SSRC;
      - recibir `&mut PeerState`, porque no se puede construir sin sockets;
      - un constructor de test de `PeerState` con sockets opcionales, porque
        toca ICE, DTLS y SCTP.
    - Reloj, opción (A): `PeerInfo::new` y `RemoteRtcpStats::new` crean
      adentro los `Instant` de `last_seen` y `first_arrival`. Va al design
      como excepción a la regla 4: "el `Instant` interno de los
      constructores es opaco; ningún test compara tiempos derivados de él".
      El resto del reloj es `Duration` desde `call_start` (`RtcpContext.now`,
      `last_sr_at`), y la llegada en NTP compacto se inyecta. La opción (B),
      pasar esos campos a `Duration`, se descartó porque toca ICE,
      `cleanup_inactive` y los hilos RTP.
    - `docs/feature/test_aceptacion_calidad.md`: el Background del Hito 2
      dice que el estado de test es el mapa armado a mano y que `now` se
      inyecta.
    - Resultado: ningún test nuevo del hito abre sockets ni usa
      `Instant::now`. Lo verificó la task 3.2 y lo confirmó `roomrtc-verify`
      en el cierre.
  - **Tests de regresión que pasaron desde el inicio**:
    - `calidad_2_8_rr_y_sr_con_bytes_de_la_linea_base`: pasó en las dos
      corridas de la fase roja, con stubs vacíos y después de la task 1.2,
      porque los bytes en el cable no cambian.
    - `calidad_2_6_bye_y_pli_sin_cambios`: pasó desde que la task 1.2 movió
      la lógica tal cual a `process_rtcp`. En el primer intento, con stubs
      vacíos, **falló** (`left: 0`, `right: 1`), porque el prompt contradecía
      la task; esas salidas se reemplazaron (entrada "tests en rojo").
    - Los 121 tests previos al hito (107 de la línea base más 14
      `calidad_1_`): pasaron en cada etapa. Fase roja: `--skip calidad_` →
      107 y `calidad_1_` → 14. Después: 130, 136 y 138.
    - `sdes_tipico_no_emite_calidad`, del code review: pasó desde el
      principio, porque verifica un riesgo documentado y no un arreglo.
    - Los 6 tests comunes de `606f8fc` no cuentan: se agregaron después de
      implementar y no tienen fase roja registrada.
  - **Estado final del hito**:
    - Tests: 138 pasan, 0 fallan (lib), según `roomrtc-verify` y
      `cargo valgrind test --lib`.
    - Clippy: los 2 avisos de la línea base.
    - `cargo fmt`: exit 0.
    - `src/server/`: sin cambios.
    - `openspec validate --specs --strict` → `2 passed, 0 failed`.
    - Change archivado en `openspec/changes/archive/2026-10-26-call-quality-rtcp/`
      y `openspec list` sin changes activos.
    - Inicio: 08:20 (entrada "Apertura del Hito 2"). Último commit: `e61fc4c`
      a las 11:35:21. Hora de cierre del hito: pendiente.
  - **Pasan al Hito 3**:
    - Hallazgo 6 del Hito 1: `QualityThresholds` no valida buena ≤ mala ni
      rechaza NaN.
    - Estructura de D6: un `QualityTracker` por sentido y por medio,
      combinados con `peor()`. Con ella no aplica el hallazgo 7 del code
      review.
    - `VideoScreen::process_engine_events` ignora `EngineEvent::CallQuality`
      (rama vacía); el Hito 3 lo consume.
  - **Mejoras fuera de alcance**, anotadas en el design archivado:
    - Unificar `PeerState::get_peer_by_addr`.
    - El parser trata los tipos RTCP desconocidos como RR.
    - El parser no extiende el signo de `cumulative_lost`.
    - `advance_timestamp`.
    - Sin cámara física, o en audio, no hay RTT de envío (riesgos
      aceptados).
- Intervenciones: ninguna en esta entrada.
- Commit / PR: pendiente. Sin commitear: el archive (specs principales y
  change movido), la entrada del cierre con archive y esta. La rama
  `feat/calidad-h2-rtcp` no está publicada
  (`git ls-remote --heads origin feat/calidad-h2-rtcp` sale vacío), así que
  el PR hacia `feat/indicador_calidad` sigue pendiente.

### 2026-10-26 · Paso 7 · Hito 2, costo del hito
- Pedido: cargar en "Costo por hito" el tiempo y el costo del Hito 2
  informados por el usuario. El tiempo va como el que realmente se usó para
  resolver el hito.
- Prompt o spec:
  ```
  utilizar la skill roomrtc-bitacora para cargar los datos de tiempo consumido en este hito 2 (desde 08:20 hasta las 11) y el costo de $16, poner ese tiempo consumido ya que fue el que verdaderamente se usó para resolver este hito
  ```
- Resultado:
  - En la fila "Hito 2 (paso 7)" de "Costo por hito" se cargaron dos celdas
    que estaban en "pendiente". Las demás siguen en "pendiente".
    - **Tiempo total**: 2 h 40 min, de 08:20 a 11:00. Lo informó el usuario
      como el tiempo realmente usado en el hito, y es el valor oficial.
    - **Costo (USD)**: 16, informado por el usuario. No se indicó si sale
      de `/usage` o de `ccusage`, y en esta sesión no se corrió ninguno de
      los dos.
  - Contexto, sin cambiar el valor oficial:
    - La hora de inicio, 08:20, coincide con la de la entrada "Apertura del
      Hito 2".
    - Hay actividad registrada después de las 11:00: el commit `e61fc4c` es
      de las 11:35:21, y el archive y las entradas de cierre son
      posteriores. Por decisión del usuario, el tiempo del hito es 08:20 a
      11:00.
  - Así se cierra el pendiente "Hora de cierre del hito" de la entrada
    "Hito 2, cierre del hito": 11:00.
- Intervenciones: el usuario fijó el tiempo y el costo oficiales del hito.
- Commit / PR: pendiente (sin commit).

### 2026-10-26 · Paso 7 · Hito 2, SonarQube Cloud del PR #5
- Pedido: cargar en la columna "Hito 2" de la tabla de SonarQube Cloud los
  valores del análisis del PR #5 que informó el usuario.
- Prompt o spec:
  ```
  Usá la skill roomrtc-bitacora para cargar la columna Hito 2 de la tabla de
  SonarQube Cloud con los valores del PR: Quality Gate Passed, issues nuevos 0
  (Reliability / Security / Maintainability), cobertura del código nuevo 42.2 %,
  duplicación del código nuevo 2.0%, security hotspots 0. Link al PR: https://sonarcloud.io/component_measures?id=Franco-Favotti_TPP-SDD-Sistema-de-Videollamadas-Rust&pullRequest=5.
  ```
- Resultado:
  - **PR #5** (`gh pr view 5`): "feat/calidad h2 rtcp",
    `feat/calidad-h2-rtcp` → `feat/indicador_calidad`.
    - Creado el 2026-10-26 a las 14:56:09Z y mergeado a las 15:02:22Z
      (`62a4f95`).
    - +3828 / −357.
    - Commits: `234758c`, `7051543`, `28b3a0e`, `c4d32ef`, `606f8fc`,
      `e61fc4c` y `25c220a docs: archiva call-quality-rtcp`.
    - Análisis:
      https://sonarcloud.io/component_measures?id=Franco-Favotti_TPP-SDD-Sistema-de-Videollamadas-Rust&pullRequest=5
  - Celdas cargadas en la columna "Hito 2". Estaban vacías y todos los
    valores los informó el usuario; no se consultó la API:

    | Fila | Valor |
    |---|---|
    | Quality Gate (Sonar way) | Passed (aprobado), PR #5 |
    | Código nuevo: issues nuevos | 0 (suma de los 0 / 0 / 0) |
    | Código nuevo: issues de Reliability / Security / Maintainability | 0 / 0 / 0 |
    | Código nuevo: cobertura | 42.2 % |
    | Código nuevo: duplicación | 2.0 % |
    | Código nuevo: hotspots nuevos | 0 |

  - Los "security hotspots 0" se cargaron en la fila de código nuevo, porque
    el análisis de un PR mide el código nuevo. La fila "Security hotspots"
    (overall) quedó vacía.
  - Quedaron vacías las filas que el usuario no informó:
    - las de overall (bugs, vulnerabilidades, code smells, deuda,
      cobertura, duplicación, complejidad, líneas, issues totales y
      ratings);
    - en código nuevo: líneas nuevas y deuda nueva;
    - las 6 condiciones del Quality Gate.
  - **Inconsistencias a revisar:**
    - La cobertura del código nuevo (42.2 %) está por debajo de las 80 de la
      condición "QG: cobertura en código nuevo (error si < 80)" que se
      registró para el Hito 1, pero el Quality Gate informado es Passed. No
      se verificó qué condiciones evaluó Sonar en este PR.
    - El criterio de terminado de la feature (§5 de
      `spec_indicador_calidad.md` y criterios globales de
      `test_aceptacion_calidad.md`) pide al menos 80 % de cobertura en el
      código nuevo.
- Intervenciones: el usuario informó los valores del análisis y el link.
- Commit / PR: el PR #5 está mergeado (`62a4f95`). Esta entrada queda sin
  commitear.

### 2026-10-26 · Paso 7 (aclaración) · Líneas +/− del Hito 2 en "Costo por hito"
- Pedido: cargar en "Costo por hito" las líneas del PR #5, que la entrada
  anterior dejó como pendiente.
- Prompt o spec:
  ```
  agrega lo de costo por hito
  ```
- Resultado: en la fila "Hito 2 (paso 7)" de "Costo por hito", la celda
  "Líneas +/-" pasó de "pendiente" a `+3828 / −357 (PR #5, gh pr view 5)`.
  El dato sale de `gh pr view 5 --json additions,deletions`, corrido en esta
  sesión. Sigue el mismo criterio que la fila del Hito 1, que toma las líneas
  de su PR (#3). Las celdas de sesiones, tiempo de sesión, tokens y modelo
  siguen en "pendiente".
- Intervenciones: ninguna.
- Commit / PR: pendiente (sin commit).

### 2026-10-28 · Paso 7 (aclaración) · Hito 2, cierre: horario, costo, SonarQube y roomrtc-verify
- Pedido: revisar en qué estado quedó el cierre del Hito 2 y completar la
  bitácora. Hay que corregir el horario y el costo con las sesiones reales
  (ccusage y los `.jsonl`), cargar a mano las métricas de SonarQube del PR #5
  y correr `roomrtc-verify`. Las entradas anteriores no se modifican: esta
  las aclara.
- Prompt o spec: cinco prompts, en orden.
  ```
  Estamos retomando el cierre del Hito 2 (change call-quality-rtcp) del experimento SDD. No modifiques nada todavía: solo revisá y devolveme un informe con una tabla "Ítem | Estado (hecho / falta / no sé) | Evidencia".

  Revisá:
  1. Git:
     - rama actual y si tiene commits sin pushear;
     - si la rama feat/calidad-h2-rtcp ya tiene PR (usá `gh pr list --state all`) y si está mergeado en feat/indicador_calidad;
     - si hay cambios sin commitear;
     - si test_credentials.csv está modificado.
  2. OpenSpec:
     - que el change call-quality-rtcp esté archivado (`openspec list` y la carpeta openspec/changes/archive);
     - que las specs base call-quality y rtcp-statistics tengan los requisitos del Hito 2;
     - que `openspec validate --strict` pase.
  3. Tarea 3.5: en el tasks.md archivado, que esté tildada y que las 4 observaciones del código original figuren como "corregida en call-quality-rtcp".
  4. Archivo .claude/fase-roja: no debe existir.
  5. Bitácora (docs/experimento/bitacora.md): comparala con lo cargado para el Hito 1 y decime qué falta del Hito 2. Revisá en especial:
     - entrada de cierre;
     - hora de inicio (08:20) y de creación del PR;
     - tiempo total (2 h 40 min) y costo (USD 24) en "Costo por hito";
     - líneas agregadas y borradas;
     - tests (138);
     - resultados de verify y code review (7 hallazgos, 4 corregidos);
     - métricas de Sonar del PR (Quality gate Passed, issues 0/0/4, hotspots 0, cobertura 42,2 %, cobertura del código nuevo 91,1 %, duplicación 2,0 %);
     - Valgrind 0.
  6. Salidas crudas en docs/experimento/salidas/: que existan las del Hito 2.
  7. Verificación: corré la skill roomrtc-verify y reportá el resultado (tests, fmt, clippy, valgrind). Después restaurá test_credentials.csv si quedó modificado.

  Al final, listame en orden los pasos que faltan para cerrar el Hito 2 y quedar listos para arrancar el Hito 3.
  ```
  ```
  1. Duplicación 2,0 %: es del total del proyecto (Overall) en SonarQube después del Hito 2, no del código nuevo.

  2. Sonar: no defino el token. Cargá los valores que te pasé; son los que muestra SonarQube para el PR #5 después del Hito 2:
     - Quality gate: Passed.
     - Issues (confiabilidad / seguridad / mantenibilidad): 0 / 0 / 4.
     - Security hotspots: 0.
     - Cobertura total: 42,2 %.
     - Cobertura del código nuevo: 91,1 %.
     - Duplicación total: 2,0 %.
     Aclará en la bitácora que se cargaron a mano desde la interfaz de Sonar, sin JSON.

  3. Costo: no lo cargues todavía. Primero revisá las sesiones del Hito 2:
     - Corré `npx ccusage@latest session --since 20261025` y mostrame la tabla completa.
     - Buscá en ~/.claude/projects/ la carpeta de este repo y listá los .jsonl de sesiones (ID, fecha y hora del primer y último mensaje) desde el 26/10 a las 08:00 en adelante.
     - Identificá cuáles corresponden al Hito 2 (desde las 08:20 del inicio hasta la creación del PR #5; podés usar `gh pr view 5 --json createdAt` para la hora del PR).
     - Para cada sesión del Hito 2 dame: ID, inicio, fin, duración, modelo, tokens de entrada, salida, escritura de caché y lectura de caché, y costo según ccusage.
     - Sumá el total y comparalo con los USD 24 que tengo anotados.
     No modifiques la bitácora hasta que confirme los números.
  ```
  ```
  Respuestas:

  1. Hora de cierre: 11:56:09 (creación del PR #5), según la regla inicio → PR.
  2. Tramo 08:28–08:37: es el cierre del Hito 1, no cuenta para el Hito 2. El Hito 2 arranca a las 08:37:19 (/opsx:explore).
     Hito 2: 08:37 → 11:56 = 3 h 19 min. Si la bitácora dice 08:20 como inicio, corregilo a 08:37 y dejá una nota que lo explique.
  3. Costo oficial: el del tramo 08:37 → 11:56 según ccusage, ≈ USD 19,86. Aclarar que es una estimación prorrateada por tokens (error de hasta USD 0,12).
     Como referencia, en una nota: sesiones completas 0c101b00 + 7edc576d = USD 21,94 (ccusage) y ≈ USD 24 (/usage).
     Tokens del tramo: input 442, output 270.761, cache write 627.323, cache read 48.304.479. Modelo: claude-opus-5-5. Sesiones: 0c101b00 y 7edc576d.

  Cargá todo en la bitácora (entrada de cierre y fila del Hito 2 en "Costo por hito"), junto con las métricas de Sonar que te pasé antes. Mostrame el diff antes de commitear.

  Después, con el mismo criterio, revisá el Hito 1: identificá sus sesiones en ccusage (949db29a y la anterior), su tramo inicio → PR #3 y sus tokens, y decime si los USD 13 / 1 h 50 min cambian.
  ```
  ```
  Antes de commitear:

  1. Tokens: en la fila de cada hito en "Costo por hito" quiero las columnas input, output, cache write, cache read y total, además de tiempo y costo. Si la tabla no tiene esas columnas, agregalas. Valores:
     - Hito 2: 442 / 270.761 / 627.323 / 48.304.479 / total 49.203.005.
     - Hito 1: 338 / 175.084 / 435.525 / 28.697.226 / total 29.308.173.
  2. Issues: dejá los dos valores en la fila del Hito 2: total 0 / 0 / 4 y código nuevo 0 / 0 / 0. No son lo mismo, no reemplaces uno por el otro.
  3. Hito 1: corregí su fila con el mismo criterio (23:31:55 → 01:58:26, 2 h 27 min, ≈ USD 12,61, sesiones 949db29a y 8fe1408a), con la misma notación "antes ...". Agregá una entrada que explique el cambio de criterio: tiempo y costo = del /opsx:explore a la creación del PR, costo de ccusage prorrateado por tokens.
  4. Mostrame el diff completo de la bitácora.

  Después hacé dos commits separados:
  - "docs: costo y mediciones del hito 2"
  - "docs: recalculo del hito 1 con criterio explore → PR"
  ```
  ```
  1. Duplicación del código nuevo del PR #5: 0.5. El 2,0 % es la del total del proyecto y ya está cargada.
    2. Sí, arreglá la frase torpe con --amend; todavía no se pusheó.
    3. Lo del prompt del Hito 1 está bien así.
    4. El push lo hago yo. Avisame cuando esté todo commiteado y después creá el PR de documentación hacia feat/indicador_calidad con gh pr create.
  ```
  Spec: `openspec/changes/archive/2026-10-26-call-quality-rtcp/` (archivada).
- Resultado:
  - **Estado del cierre** (comandos de solo lectura, 2026-10-28):
    - Rama `feat/calidad-h2-rtcp`, sin commits sin pushear
      (`git log @{u}..HEAD` vacío). HEAD en `25c220a`.
    - `openspec list` → `No active changes found.`;
      `openspec validate --all --strict` → `2 passed, 0 failed`.
    - Task 3.5 tildada en el `tasks.md` archivado. Las 4 observaciones
      figuran como "corregida en call-quality-rtcp" en
      `openspec/specs/rtcp-statistics/spec.md`, que es donde la task pide
      marcarlas (`grep -c` → 4).
    - `.claude/fase-roja` no existe.
  - **PRs del hito** (`gh pr view 5`; hora local, -03). Con esto se
    resuelven el "PR pendiente" y la fila "Cierre: `roomrtc-verify` y
    archive → pendiente" de la entrada "Hito 2, cierre del hito". Ese
    trabajo quedó en `25c220a docs: archiva call-quality-rtcp`, dentro del
    PR #5.

    | PR | Título | Rama | Creado | Mergeado | +/− |
    |---|---|---|---|---|---|
    | #5 | feat/calidad h2 rtcp | `feat/calidad-h2-rtcp` → `feat/indicador_calidad` | 2026-10-26 11:56:09 | 12:02:22 (`62a4f95`) | +3828 / −357 |

  - **Horario del hito** (corrige el inicio de "Apertura del Hito 2" y el
    tramo de "Hito 2, costo del hito"):
    - Inicio: **08:37:19**, con el `/opsx:explore` del Hito 2 en la sesión
      `0c101b00`. Las 08:20 que figuran en las entradas anteriores eran la
      hora prevista. De 08:28:13 a 08:37:19, esa sesión cerró el Hito 1
      (prompts "Cerrá el Hito 1…" y sus correcciones), y ese tramo no cuenta
      para el Hito 2. La sesión `eb24cfc2` (08:18:16) es solo un `/clear`:
      tiene 0 tokens y no aparece en ccusage.
    - Cierre: **11:56:09**, la creación del PR #5, con la regla inicio → PR.
      Entre las 11:00 y las 11:56 hubo trabajo del hito: code review,
      correcciones, `roomrtc-verify` y archive.
    - Tiempo total: **3 h 19 min** (08:37:19 a 11:56:09). Reemplaza los
      2 h 40 min (08:20 a 11:00) de "Hito 2, costo del hito".
  - **Sesiones y costo.** Salidas completas en
    `docs/experimento/salidas/paso-7-hito2-ccusage-session.txt`.

    | Sesión | Tramo del hito | Duración del tramo | Modelo | Input | Output | Cache write | Cache read | Costo (USD) |
    |---|---|---|---|---:|---:|---:|---:|---:|
    | `0c101b00` | 08:37:21 a 10:57:08 (primer y último mensaje del tramo) | 2 h 19 min 49 s, desde 08:37:19 | claude-opus-5-5 | 244 | 171 613 | 288 874 | 33 131 104 | ≈ 12,42 |
    | `7edc576d` | 10:58:32 a 11:54:48 | 56 min 16 s | claude-opus-5-5 | 198 | 99 148 | 338 449 | 15 173 375 | ≈ 7,44 |
    | **Total** | | | | **442** | **270 761** | **627 323** | **48 304 479** | **≈ 19,86** |

    - Los tokens salen de sumar el `usage` de los mensajes del tramo en los
      `.jsonl` de cada sesión, incluidos los subagentes y sin repetir
      `message.id` + `requestId`. Para la sesión entera, esa suma coincide
      exactamente con ccusage.
    - **El costo de cada tramo es una estimación prorrateada por tokens**
      sobre el costo de la sesión según ccusage (0c101b00: 13,35;
      7edc576d: 8,59). Los precios por token se ajustaron a los totales de
      ccusage, con un residuo de hasta USD 0,12. **Costo oficial del Hito 2:
      ≈ 19,86 USD.** Reemplaza los 16 USD de "Hito 2, costo del hito".
    - Referencia: las dos sesiones completas (`0c101b00` + `7edc576d`)
      suman 21,94 USD según ccusage y ≈ 24 USD según `/usage`. Fuera del
      hito quedan el cierre del Hito 1 (≈ 0,93) y la carga de la bitácora
      después del PR (12:10:50 a 12:31:35, ≈ 1,15).
  - **SonarQube Cloud del PR #5.** Los valores se cargaron a mano desde la
    interfaz de Sonar, sin JSON ni API (`SONAR_TOKEN` no está definida).
    Corrigen la entrada "Hito 2, SonarQube Cloud del PR #5":
    - Quality Gate: Passed.
    - Issues de Reliability / Security / Maintainability: dos valores
      distintos, que no se reemplazan entre sí:
      - total (overall): **0 / 0 / 4**, 4 issues en total; van en las filas
        de Bugs, Vulnerabilidades, Code smells e Issues totales;
      - código nuevo: **0 / 0 / 0**, como figuraba en la entrada "Hito 2,
        SonarQube Cloud del PR #5" (confirmado por el usuario).
    - Security hotspots: 0.
    - Cobertura total (overall): **42.2 %**. Antes estaba en la fila del
      código nuevo, y era un error.
    - Cobertura del código nuevo: **91.1 %**. Con este valor se resuelve la
      inconsistencia anotada (42.2 % < 80 con el QG en Passed): el 42.2 %
      era la cobertura total.
    - Duplicación total (overall): **2.0 %**. Antes estaba en la fila del
      código nuevo.
    - Duplicación del código nuevo: **0.5 %** (informada por el usuario en el
      quinto prompt).
  - **`roomrtc-verify` del cierre** (base `10520eb`, HEAD `25c220a`).
    Salida completa en
    `docs/experimento/salidas/paso-7-hito2-cierre-roomrtc-verify.txt`:
    - `cargo test` → exit 0,
      `test result: ok. 138 passed; 0 failed; 0 ignored`.
    - `cargo clippy --all-targets` → exit 0, solo los 2 avisos de la línea
      base (`video_jitter_buffer.rs:268:24` y `ice/agent.rs:103:9`).
    - `cargo fmt --all -- --check` → exit 0, sin diferencias.
    - `cargo valgrind test --lib` → exit 0,
      `test result: ok. 138 passed; 0 failed`, sin errores ni fugas.
    - Siguen estando los 107 tests de la línea base, no hay `#[ignore]`
      nuevos ni asserts quitados en `src/`, y los 9 tests `calidad_2_1` a
      `calidad_2_9` pasan.
    - `git diff --stat v0.1.0-baseline -- src/server/` sale vacío.
    - `test_credentials.csv` quedó sin cambios, así que no hubo que
      restaurarlo.
- Intervenciones: el usuario fijó el inicio en 08:37:19 (el tramo de 08:28
  a 08:37 es del Hito 1), el cierre en 11:56:09 y el costo oficial en el
  prorrateo de ccusage. También informó a mano las métricas de SonarQube y
  aclaró que la duplicación de 2,0 % es overall. En el cuarto prompt pidió las
  columnas de tokens en "Costo por hito" y separar los issues del total
  (0 / 0 / 4) de los del código nuevo (0 / 0 / 0). En el quinto informó la
  duplicación del código nuevo (0.5 %).
- Commit / PR: `docs: costo y mediciones del hito 2` (este commit, en
  `feat/calidad-h2-rtcp`; sin push ni PR todavía).

### 2026-10-28 · Paso 6 (aclaración) · Hito 1, recálculo de tiempo y costo con el criterio explore → PR
- Pedido: recalcular el tiempo y el costo del Hito 1 con el criterio que se
  fijó al cerrar el Hito 2, para que los dos hitos se midan igual. Se
  corrige su fila en "Costo por hito" con la notación "antes …".
- Prompt o spec: dos prompts, en orden. El primero pide la revisión (último
  párrafo) y el segundo, la corrección.
  ```
  Después, con el mismo criterio, revisá el Hito 1: identificá sus sesiones en ccusage (949db29a y la anterior), su tramo inicio → PR #3 y sus tokens, y decime si los USD 13 / 1 h 50 min cambian.
  ```
  ```
  Antes de commitear:

  1. Tokens: en la fila de cada hito en "Costo por hito" quiero las columnas input, output, cache write, cache read y total, además de tiempo y costo. Si la tabla no tiene esas columnas, agregalas. Valores:
     - Hito 2: 442 / 270.761 / 627.323 / 48.304.479 / total 49.203.005.
     - Hito 1: 338 / 175.084 / 435.525 / 28.697.226 / total 29.308.173.
  2. Issues: dejá los dos valores en la fila del Hito 2: total 0 / 0 / 4 y código nuevo 0 / 0 / 0. No son lo mismo, no reemplaces uno por el otro.
  3. Hito 1: corregí su fila con el mismo criterio (23:31:55 → 01:58:26, 2 h 27 min, ≈ USD 12,61, sesiones 949db29a y 8fe1408a), con la misma notación "antes ...". Agregá una entrada que explique el cambio de criterio: tiempo y costo = del /opsx:explore a la creación del PR, costo de ccusage prorrateado por tokens.
  4. Mostrame el diff completo de la bitácora.

  Después hacé dos commits separados:
  - "docs: costo y mediciones del hito 2"
  - "docs: recalculo del hito 1 con criterio explore → PR"
  ```
- Resultado:
  - **Criterio** (vale para todos los hitos desde ahora):
    - **Tiempo**: del `/opsx:explore` del hito a la creación de su PR
      (`gh pr view <n> --json createdAt`).
    - **Costo**: el de ccusage para ese tramo. ccusage solo informa el costo
      por sesión, así que el de una sesión que excede el tramo se prorratea
      por tokens: se suma el `usage` de los mensajes del tramo en los
      `.jsonl`, incluidos los subagentes y sin repetir `message.id` +
      `requestId`, y se valúa con precios por token ajustados a los totales
      de ccusage (residuo de hasta USD 0,12). Es una estimación.
    - **Tokens**: los del mismo tramo, en las columnas Input, Output, Cache
      write, Cache read y Total tokens de "Costo por hito".
    - Antes, el Hito 1 mezclaba fuentes (`/usage` para la sesión 2 y
      ccusage para la sesión 1) y cortaba en las 01:15, una hora informada
      a mano.
  - **Tramo del Hito 1**:
    - Inicio: 23:31:55, con el `/opsx:explore` en `949db29a`. De 23:25:08 a
      23:31:55, esa sesión registró el commit y el PR del paso 5 y la hora
      de inicio (≈ 0,58 USD, fuera del hito).
    - Fin: 01:58:26, la creación del PR #3 (`createdAt`
      2026-10-26T04:58:26Z).
    - La sesión anterior a `949db29a`, `085d42eb` (23:11:09 a 23:14:48,
      0,77 USD), registró el paso 5. No es del Hito 1.
  - **Sesiones y costo.** Salidas completas en
    `docs/experimento/salidas/paso-6-hito1-recalculo-ccusage.txt`.

    | Sesión | Tramo del hito | Duración del tramo | Modelo | Input | Output | Cache write | Cache read | Costo (USD) |
    |---|---|---|---|---:|---:|---:|---:|---:|
    | `949db29a` | 23:31:59 a 01:06:43 (primer y último mensaje del tramo) | 1 h 34 min 48 s, desde 23:31:55 | claude-opus-5-5 | 186 | 99 237 | 163 611 | 17 296 595 | ≈ 6,88 |
    | `8fe1408a` | 01:09:07 a 01:57:11 | 48 min 4 s | claude-opus-5-5 | 152 | 75 847 | 271 914 | 11 400 631 | ≈ 5,73 |
    | **Total** | | | | **338** | **175 084** | **435 525** | **28 697 226** | **≈ 12,61** |

    Total de tokens: 29 308 173.
  - **Qué cambia en la fila "Hito 1 (paso 6)"** (los valores anteriores
    quedan en cada celda como "antes …"):
    - Tiempo total: de 1 h 50 min (23:25 a 01:15) a **2 h 27 min**
      (23:31:55 a 01:58:26; exactamente 2 h 26 min 31 s). Con el corte en
      las 01:15 quedaban afuera el code review, el verify y el archive.
    - Costo: de 13,91 a **≈ 12,61 USD**. Referencia: las dos sesiones
      completas suman 15,08 según ccusage (7,46 + 7,62). `8fe1408a` sigue
      después del PR (02:07:31 a 02:28:41, costo y SonarQube, ≈ 1,89). Los
      6,45 de `/usage` y los 6,09 de ccusage para esa sesión se tomaron
      con la sesión en curso.
- Intervenciones: el usuario fijó el criterio (explore → PR, costo de
  ccusage prorrateado por tokens) y pidió las columnas de tokens.
- Commit / PR: `docs: recalculo del hito 1 con criterio explore → PR` (este
  commit, en `feat/calidad-h2-rtcp`; sin push ni PR todavía).

### 2026-10-28 · Paso 7 (aclaración) · Merge del PR #6 (documentación del Hito 2)
- Pedido: registrar el merge del PR con la documentación del cierre del
  Hito 2 (costo, mediciones y recálculo del Hito 1).
- Prompt o spec:
  ```
  Registrá en la bitácora el merge del PR de documentación del Hito 2 y abrí el Hito 3
  ```
- Resultado:
  - Cuando llegó el pedido, el PR #6 seguía abierto
    (`gh pr list --state all`: `6 feat/calidad h2 rtcp feat/calidad-h2-rtcp OPEN`).
    Con el visto bueno del usuario, Claude lo mergeó con `gh pr merge 6 --merge`.
  - PR #6: https://github.com/Franco-Favotti/TPP-SDD-Sistema-de-Videollamadas-Rust/pull/6,
    de `feat/calidad-h2-rtcp` a `feat/indicador_calidad`. Se creó
    a las 20:57:54 (`createdAt` 2026-10-28T23:57:54Z), con +958 / −19 líneas
    y estos dos commits:
    - `4ae43da` docs: costo y mediciones del hito 2
    - `9fd18e6` docs: recalculo del hito 1 con criterio explore → PR
  - Merge: `ad376ad` (`Merge pull request #6 from Franco-Favotti/feat/calidad-h2-rtcp`),
    `mergedAt` 2026-10-29T00:07:52Z (21:07:52 hora local), `state` MERGED.
  - Esto completa el campo "Commit / PR" de las dos entradas anteriores
    ("Hito 2, cierre: horario, costo, SonarQube y roomrtc-verify" y "Hito 1,
    recálculo de tiempo y costo"), que decían "sin push ni PR todavía". Esas
    entradas no se editan.
  - Archivos que entraron con el PR: `docs/experimento/bitacora.md` y tres
    salidas en `docs/experimento/salidas/`
    (`paso-6-hito1-recalculo-ccusage.txt`, `paso-7-hito2-ccusage-session.txt`,
    `paso-7-hito2-cierre-roomrtc-verify.txt`).
- Intervenciones: el usuario autorizó que Claude hiciera el merge.
- Commit / PR: merge `ad376ad`, PR #6.

### 2026-10-28 · Paso 8 · Apertura del Hito 3 (integración con la UI)
- Pedido: abrir el Hito 3 de `docs/feature/test_aceptacion_calidad.md`
  (integración con la UI de egui, con `QualityPanel` en `VideoScreen`;
  criterios 3.1 a 3.9).
- Prompt o spec: el mismo prompt de la entrada anterior. El change del
  Hito 3 todavía no existe: `openspec/changes/` solo tiene `archive/`, y
  `openspec/specs/` tiene `call-quality` y `rtcp-statistics`.
- Resultado:
  - Rama `feat/calidad-h3-ui`. Según el reflog, se creó desde `62a4f95` (el
    merge del PR #5) a las 21:06:10 del 2026-10-28
    (`checkout: moving from feat/indicador_calidad to feat/calidad-h3-ui`).
    Después del merge del PR #6 se avanzó con
    `git merge --ff-only origin/feat/indicador_calidad` hasta `ad376ad`.
    No tiene commits propios y todavía no está publicada:
    `git ls-remote --heads origin` no la lista.
  - Punto de partida: `git status` limpio y los Hitos 1 y 2 mergeados en
    `feat/indicador_calidad`.
  - Inicio del Hito 3: pendiente. Con el criterio explore → PR (entrada
    "Hito 1, recálculo de tiempo y costo"), el hito empieza con el
    `/opsx:explore` y termina con la creación del PR, así que el inicio es
    la hora de ese explore.
  - Change: `call-quality-ui`, el nombre que fija el paso 8.3 (informado
    por el usuario). Según `CLAUDE.md` (regla 5), se crea con
    `/opsx:propose` antes de tocar `src/`. Todavía no existe.
  - Pasan del Hito 2 (entrada "Hito 2, cierre del hito"):
    - Hallazgo 6 del Hito 1: `QualityThresholds` no valida que buena ≤ mala
      ni rechaza NaN.
    - Estructura de D6: un `QualityTracker` por sentido y por medio,
      combinados con `peor()`.
    - `VideoScreen::process_engine_events` ignora `EngineEvent::CallQuality`
      (la rama está vacía) y el Hito 3 lo tiene que consumir.
- Intervenciones: el usuario dio el nombre del change (`call-quality-ui`).
  También pidió dejar la hora de inicio en "pendiente" hasta el primer
  mensaje del `/opsx:explore`, y commitear esta entrada sola, sin push,
  porque la rama se publica en el paso 8.10.
- Commit / PR: `docs: apertura del hito 3` (este commit, en
  `feat/calidad-h3-ui`; sin push hasta el paso 8.10).

### 2026-10-28 · Paso 8 · Hito 3, proponer: change call-quality-ui
- Pedido: crear con `/opsx:propose` el change `call-quality-ui` con las
  decisiones del explore, con los criterios 3.1 a 3.9 como scenarios.
- Prompt o spec: el comando `/opsx:propose` con este argumento:
  ```
  call-quality-ui
  QualityPanel con Default, actualizado desde process_engine_events con
  EngineEvent::CallQuality y el reloj inyectado; indicador con texto y color
  (Buena, Regular, Mala, Sin datos); detalle con pérdida en %, jitter en ms y
  RTT en ms ("RTT —" si no hay dato), para ambos sentidos; se quita la ventana
  de estadísticas crudas; umbrales leídos de config/client.config
  (quality_loss_good_pct, etc.) con los de producción por defecto. Los
  controles existentes no cambian. Scenarios: criterios 3.1 a 3.9.
  ```
  Spec: `openspec/changes/call-quality-ui/`. Así quedó la versión del
  propose, antes de la revisión:
  - `call-quality`:
    - 5 requisitos ADDED: indicador de calidad en la pantalla de video (3.1,
      3.2 y 3.6), detalle en unidades legibles (3.3 y 3.4), sin datos por
      falta de eventos (3.5), indicador propio de cada llamada (3.7 y 3.8) y
      controles sin cambios (3.9).
    - 1 MODIFIED: "Umbrales de producción", con la lectura de config y el
      rechazo de umbrales inválidos como cláusulas AND de `calidad_1_12`.
  - `rtcp-statistics`:
    - MODIFIED "Entrega de eventos a la pantalla de video": `CallQuality`
      actualiza el indicador y `RtcpStats` se descarta.
    - REMOVED "Ventana de estadísticas de red".
- Resultado:
  - Decisiones del explore que tomó el change, todas confirmadas por el
    usuario:
    - El indicador va en la fila del título y el detalle abajo a la
      izquierda.
    - El detalle tiene 4 filas, una por sentido y medio (D6 del Hito 2).
    - La config se lee como enteros, con `Config::parse` para testear sin
      archivos.
    - Los tests extra van sin el prefijo `calidad_`.
  - `openspec new change call-quality-ui` creó el change. Se escribieron
    `proposal.md`, los dos deltas de `specs/`, `design.md` (D1 a D7, riesgos
    y migración) y `tasks.md` (17 tareas en 3 grupos).
  - `openspec validate call-quality-ui --strict` →
    `Change 'call-quality-ui' is valid`. `openspec status` → 4/4
    artefactos.
  - Pregunta durante el propose:
    - El conflicto: `openspec/config.yaml` exige que cada scenario sea un
      test `calidad_`, pero el explore había dejado los tests de los
      umbrales sin el prefijo.
    - Claude preguntó cómo cubrirlo y el usuario eligió "MODIFIED de
      'Umbrales de producción'". En la revisión se reemplazó por un
      requisito ADDED (ver la entrada siguiente).
  - Cuentas esperadas en esta versión: 152 tests (138 + 9 + 5) y 32
    nombres `calidad_`.
  - No se escribió código: solo `openspec/changes/call-quality-ui/`.
- Intervenciones: el usuario eligió cómo cubrir los umbrales en la spec, con
  el MODIFIED de "Umbrales de producción", que la revisión cambió después.
- Commit / PR: `af2b6a9` (`docs: propuesta call-quality-ui`, en
  `feat/calidad-h3-ui`, junto con la revisión). Sin push ni PR.

### 2026-10-28 · Paso 8 · Hito 3, revisar: revisión del change y /opsx:update
- Pedido: revisar `call-quality-ui` contra `CLAUDE.md`, `docs/feature/` y las
  specs actuales, listar los hallazgos sin corregirlos, corregirlos con
  `/opsx:update` y commitear la propuesta.
- Prompt o spec: cuatro prompts, en orden. El primero pide la revisión:
  ```
  Revisá el change call-quality-ui contra CLAUDE.md, docs/feature/ y las specs
  actuales. Listá sin corregir:
  1. Criterios 3.1 a 3.9 de test_aceptacion_calidad.md que no tengan scenario.
  2. Scenarios que necesiten ventana, cámara o tiempo real.
  3. Contradicciones con call-quality y rtcp-statistics.
  4. Tareas que cambien los controles existentes (cámara, mute, archivo,
     finalizar llamada) o el manejo de BYE y PLI.
  5. El requisito de umbrales: ¿cambia el significado o el código del test
     calidad_1_12 del Hito 1? Debe seguir pasando sin modificarse; lo nuevo va
     en los 5 tests sin prefijo.
  6. Que los textos exactos de 3.3 ("Pérdida 10,2 %", "Jitter 45 ms",
     "RTT 250 ms") y de 3.4 ("RTT —") estén en los scenarios.
  7. Que ningún test de calidad_3_ lea config/client.config (los tests pasan
     los umbrales).
  8. Que la ventana de detalle no tape los controles.
  ```
  El segundo fue el comando `/opsx:update` con este argumento, que llegó
  cortado en el punto 4:
  ```
  call-quality-ui
  Aplicá estas correcciones de la revisión:

  1. Umbrales: acortá el requisito MODIFIED "Umbrales de producción" a menos de
     500 caracteres sin cambiar las reglas. No modifiques el scenario
     calidad_1_12: sacale las dos cláusulas AND nuevas. Creá un requisito nuevo
     "Umbrales desde configuración" con dos scenarios:
     - calidad_3_10: los umbrales se leen de client.config y, si falta una
       clave, se usa el valor de producción.
     - calidad_3_11: los umbrales no numéricos o negativos se rechazan y se usan
       los de producción.
     Renombrá los tests umbrales_desde_config_* y umbrales_validate_* para que
     correspondan a esos dos scenarios (un test por scenario).
     config_parse_lee_enteros_booleanos_y_texto queda como test de soporte, sin
     scenario.
     Agregá 3.10 y 3.11 a docs/feature/test_aceptacion_calidad.md, con una nota
     de que salieron de la revisión del change.
  2. 3.7: el scenario debe decir lo que el test prueba: al empezar una llamada
     nueva el panel arranca vacío ("Sin datos") y un evento de la llamada
     anterior no se muestra. "Vuelve a la lista de usuarios" pasa a la prueba
     manual del Hito 4.
  3. 3.9: el test debe verificar, en el render sin ventana, que siguen
     dibujados los botones de cámara, mute, archivo y finalizar llamada, además
     de la posición del indicador. Sacá la referencia a los tests de
     user_list_screen, que están comentados y no corren.
  4. BYE: drain_engine_events tiene que mantener el comportamiento actual (un
     log por cada BYE y los efectos
  ```
  El tercero completa el punto 4 y responde las preguntas de Claude:
  ```
  Respuestas:

  (a) Punto 4 completo: drain_engine_events tiene que mantener el comportamiento
  actual del BYE: un log por cada BYE y sus efectos (estado, close_requested,
  stop_camera, etc.) aplicados en orden, cuando se procesa cada evento. Aceptado
  el callback on_bye: impl FnMut(u32), con un test de soporte que verifique que
  dos BYE producen dos llamadas en orden.
  Después venían tres puntos más:
   5. Detalle: anclá la ventana abajo a la izquierda, sin redimensionar y con
      altura máxima, para que no llegue a la fila de controles. Anotalo en
      design.md y como chequeo de la prueba manual del Hito 4.
   6. En design.md anotá que los requisitos de histéresis y "Sin datos" dicen
      "de cada sentido" y que la implementación usa un tracker por sentido y por
      medio (D6), sin cambio de comportamiento. No los modifiques.
   7. Corregí el Background del Hito 3 para que diga drain_engine_events (D4).

  (b) Sacá el MODIFIED "Umbrales de producción": sin cláusulas nuevas no aporta
  nada, y así calidad_1_12 queda intacto. Lo nuevo va solo en el ADDED.
  (c) Sí, agregá Config::get_value y from_config_or_default, como propusiste.
  (d) Sí, cambiá la fila 3.7 en docs/feature/test_aceptacion_calidad.md y pasá
  "vuelve a la lista de usuarios" a la lista de la prueba manual del Hito 4.

  Punto 3 (draw_controls): aceptado. Condición: los textos de los botones y lo
  que hace cada uno quedan idénticos; solo cambia dónde se dibujan.

  Aplicá todo, corré openspec validate call-quality-ui --strict, confirmá que
  cada requisito del delta queda por debajo de 500 caracteres y decime la
  cuenta final de tests.
  ```
  El cuarto pide el commit y este registro:
  ```
  Dejá la fila 3.9 como la reescribiste. Commiteá: git add openspec docs && git commit -m "docs: propuesta call-quality-ui". Restaurá test_credentials.csv antes si aparece modificado. Después usá la skill roomrtc-bitacora para registrar las etapas proponer y revisar, con las decisiones de la revisión (umbrales en ADDED con 3.10 y 3.11 sin tocar calidad_1_12, 3.7 y 3.9 ajustados a lo que prueban, callback on_bye, draw_controls, detalle anclado, D9).
  ```
  Spec: `openspec/changes/call-quality-ui/`.
- Resultado:
  - **Hallazgos de la revisión**, sin corregir en ese momento:
    1. Criterios sin scenario: ninguno, los 9 tenían el suyo. Dos
       cubrían menos que el criterio:
       - 3.7 no decía "la app vuelve a la lista de usuarios".
       - 3.9 no verificaba que los controles siguieran funcionando, y
         citaba los tests de `user_list_screen`, que están comentados
         (`/* … */` desde `user_list_screen.rs:513`) y no corren.
    2. Ventana, cámara o tiempo real: ningún test los usa, pero en la spec
       3.7 (el flujo de `GuiApp`) y 3.9 (controles que funcionan) prometían
       más de lo que su test prueba.
    3. Contradicciones:
       - La descripción del MODIFIED "Umbrales de producción" tenía 584
         caracteres. `validate --strict` sobre el change pasaba, pero
         después del archive `openspec validate --specs --strict` iba a
         fallar.
       - Los requisitos de histéresis y "Sin datos" dicen "de cada sentido",
         y la implementación usa un tracker por sentido y por medio.
       - El Background del Hito 3 decía `process_engine_events`, pero los
         tests usan `drain_engine_events`.
       - `rtcp-statistics`: ninguna, fuera de los dos requisitos que toca
         el delta.
    4. Controles, BYE y PLI: ninguna task tocaba los botones ni PLI. La
       2.7 cambiaba el camino del BYE: devolvía solo el SSRC del último BYE
       (un log en vez de uno por BYE) y aplicaba los efectos después del
       bucle.
    5. `calidad_1_12`: su código no cambiaba y seguía pasando. Pero su
       scenario sumaba dos cláusulas AND que solo verificaban tests sin
       prefijo, en contra de la regla de `config.yaml`.
       `config_parse_lee_enteros_booleanos_y_texto` no cubría ninguna
       cláusula. El requisito decía "negativos" y el scenario no.
    6. Textos exactos de 3.3 y 3.4: están, con los mismos caracteres que
       en `test_aceptacion_calidad.md` (incluida la raya "—").
    7. Ningún test `calidad_3_` lee `config/client.config`.
    8. Ventana de detalle: con el tamaño por defecto no debería tapar los
       controles, pero nada lo garantizaba. Era una `egui::Window` flotante
       que, con la ventana del cliente chica, podía subir hasta los
       controles, y `calidad_3_9` no la verificaba.
  - **Decisiones de la revisión** (las 7 correcciones y las respuestas (a)
    a (d) del usuario; los detalles técnicos los propuso Claude y el
    usuario los aceptó):
    - **Umbrales en un requisito ADDED.** Se sacó el MODIFIED "Umbrales de
      producción", así que `calidad_1_12` y su requisito quedan intactos.
      El ADDED nuevo, "Umbrales desde configuración", tiene dos scenarios:
      - `calidad_3_10_umbrales_desde_config_con_valores_de_produccion_por_defecto`.
      - `calidad_3_11_umbrales_invalidos_se_rechazan_y_se_usan_los_de_produccion`,
        que también cubre el NaN del hallazgo 6.
      Los 4 tests `umbrales_*` se reemplazaron por esos dos.
      `config_parse_lee_enteros_booleanos_y_texto` queda como test de
      soporte. Se suman `Config::get_value`, para rechazar `abc` o `2.5` en
      lugar de usar el default sin avisar, y
      `QualityThresholds::from_config_or_default`, para testear "se usan los
      de producción" sin `GuiApp`.
    - **3.7 ajustado a lo que prueba:** el panel nuevo arranca en "Sin
      datos" y un evento del canal de la llamada anterior no se muestra.
      "Vuelve a la lista de usuarios" pasó a la prueba manual del Hito 4.
    - **3.9 ajustado a lo que prueba:** en el render sin ventana se buscan
      "Camara ON", "Camara OFF", "Mute", "⏳ Esperando conexión..." y
      "Finalizar llamada", y que el indicador esté en la fila del título y
      no en la de controles. Sin la referencia a `user_list_screen`.
    - **BYE con callback:**
      `drain_engine_events(rx, panel, now, on_bye: impl FnMut(u32))` llama
      a `on_bye` en el momento en que procesa cada BYE. Se mantienen un log
      por BYE y los efectos en orden. El test de soporte es
      `drain_aplica_cada_bye_en_orden`.
    - **`draw_controls` (D8):** el dibujo de los controles sale de
      `VideoScreen::show_controls` a una función pura que devuelve una
      `ControlAction`. La condición del usuario: los textos y lo que hace
      cada botón quedan idénticos; solo cambia dónde se dibujan. La task
      2.7 lo controla con `git diff`.
    - **Detalle anclado (D3):** `Window` anclada en `LEFT_BOTTOM [10, -10]`,
      sin redimensionar ni colapsar y con `max_height(DETAIL_MAX_HEIGHT)`.
      Se comprueba en la prueba manual del Hito 4.
    - **D9:** los requisitos de histéresis y "Sin datos" dicen "de cada
      sentido" y la implementación usa un tracker por sentido y por medio,
      sin cambio de comportamiento. No se modifican.
    - El Background del Hito 3 dice `drain_engine_events` (D4).
  - **Archivos revisados**:
    - Los 4 artefactos del change.
    - El MODIFIED "Entrega de eventos a la pantalla de video" de
      `rtcp-statistics` dice que cada `Bye` se aplica al procesarse.
    - `docs/feature/test_aceptacion_calidad.md`: Background del Hito 3,
      filas 3.7 y 3.9, filas nuevas 3.10 y 3.11 con la nota de la
      revisión, y dos ítems nuevos en la prueba manual del Hito 4. La fila
      3.9 la reescribió Claude sin que se lo pidieran para ese archivo, y
      el usuario la aceptó.
  - **Largo de los requisitos.** El MODIFIED "Entrega de eventos" llegó a
    626 caracteres con el agregado del BYE. Para comparar, Claude midió el
    requisito original de la spec principal: `openspec` le contaba 484 y
    Claude 485, así que las dos cuentas miden lo mismo. Se acortó sin
    cambiar las reglas: la línea "Implementación" quedó sin las rutas.
    Medido con `openspec show call-quality-ui --type change --json`:

    | Spec | Operación | Requisito | Caracteres |
    |---|---|---|---:|
    | call-quality | ADDED | Indicador de calidad en la pantalla de video | 444 |
    | call-quality | ADDED | Detalle de calidad en unidades legibles | 448 |
    | call-quality | ADDED | Indicador sin datos por falta de eventos | 263 |
    | call-quality | ADDED | Indicador propio de cada llamada | 199 |
    | call-quality | ADDED | Controles de la pantalla de video sin cambios | 250 |
    | call-quality | ADDED | Umbrales desde configuración | 416 |
    | rtcp-statistics | MODIFIED | Entrega de eventos a la pantalla de video | 451 |

  - `openspec validate call-quality-ui --strict` →
    `Change 'call-quality-ui' is valid`.
  - Cuentas esperadas, sin correr todavía:
    - `cargo test`: 151 (138 + 11 `calidad_3_` + 2 de soporte).
    - `cargo test calidad_ -- --list`: 34 nombres (14 + 9 + 11).
  - Commit: antes de `git add`, `git status -s` mostró
    ` M test_credentials.csv`, que se restauró con
    `git checkout -- test_credentials.csv`. El commit tiene 7 archivos,
    con 630 inserciones y 3 borrados.
- Intervenciones:
  - El usuario fijó las 8 preguntas de la revisión y las 7 correcciones.
    Su prompt del `/opsx:update` llegó cortado en el punto 4: Claude no
    escribió nada hasta que el usuario lo completó y sumó los puntos 5 a 7.
  - Eligió sacar el MODIFIED de "Umbrales de producción", aceptó
    `get_value`, `from_config_or_default`, `on_bye` y `draw_controls` (con
    la condición de los textos idénticos), y pidió cambiar la fila 3.7 de
    `docs/feature/`.
  - Aceptó la fila 3.9 tal como la reescribió Claude.
- Commit / PR: `af2b6a9` (`docs: propuesta call-quality-ui`, en
  `feat/calidad-h3-ui`). Sin push ni PR. Estas dos entradas de la bitácora
  todavía no están commiteadas.

### 2026-10-28 · Paso 8 · Hito 3, tests en rojo (tasks 1.1 a 1.5)
- Pedido: escribir un test por criterio, del 3.1 al 3.11, más los 2 tests de
  soporte, con un `egui::Context` sin ventana y el reloj inyectado. Agregar
  solo el andamiaje con cuerpos mínimos, mantener en verde los 138 tests
  existentes y registrar qué falla y por qué.
- Prompt o spec: dos prompts, en orden. El primero fue el comando
  `/opsx:apply` con este argumento:
  ```
  call-quality-ui
  Hacé solo el grupo de tareas de tests y su andamiaje: un test por criterio
  3.1 a 3.11 con el nombre calidad_3_M_<descripcion>, más los 2 de soporte,
  dibujando en un egui::Context sin ventana y con el reloj inyectado. Para que
  compile, agregá solo QualityPanel, draw_controls, get_value,
  from_config_or_default y el callback on_bye con cuerpos mínimos, sin lógica.
  Los 138 tests actuales tienen que seguir en verde. Corré cargo test
  calidad_3_ y mostrame cuáles fallan y por qué. Si alguno pasa desde el
  inicio, indicá cuál y por qué. Después pará.
  ```
  ```
  Opción 3: no toques el hook. Antes de implementar, commiteá en este orden (restaurá test_credentials.csv si aparece modificado):

  1. Si la propuesta no está commiteada: git add openspec docs/feature && git commit -m "docs: propuesta call-quality-ui"
  2. Las dos entradas pendientes de la bitácora (proponer y revisar): git add docs/experimento && git commit -m "docs: bitácora propuesta y revisión del hito 3"
  3. La fase roja: git add src openspec docs/experimento && git commit -m "test: tests de aceptación del hito 3 (en rojo)"

  Mostrame git log --oneline -5. Registrá en la bitácora la etapa tests en rojo, incluyendo que el hook bloqueó por el test de soporte sin prefijo y que se decidió no modificarlo.

  Después seguí con /opsx:apply call-quality-ui empezando por la task 2.6 (drain_engine_events con on_bye), así el test de soporte pasa a verde y el hook deja de bloquear. Seguí con el resto de los grupos de a uno; después de cada grupo corré cargo test calidad_3_ y cargo test, y tildá las tasks. No borres .claude/fase-roja hasta que pasen los 11 calidad_3_ y los 151 tests.
  ```
  Spec: `openspec/changes/call-quality-ui/`, tasks 1.1 a 1.5 (grupo "Tests
  de aceptación del Hito 3 (fase roja)").
- Resultado:
  - **1.1**: `.claude/fase-roja` ya existía (creado a las 22:15, sin que
    Claude lo creara). `git check-ignore -v .claude/fase-roja` →
    `.gitignore:27:.claude/fase-roja`.
  - **1.2, andamiaje** (cuerpos mínimos, sin lógica):
    - `src/client/ui/quality_panel.rs` (nuevo), registrado en `ui/mod.rs`:
      - `QualityPanel` con `Default`.
      - `level` y `view` devuelven "Sin datos" en gris; `on_event` y
        `toggle_detail` no hacen nada; `detail_open` da `false`.
      - `QualityView` y `DetailRow`.
      - `show_header` y `show_detail` no dibujan.
      - `drain_engine_events(rx, panel, now, on_bye)` no vacía el canal.
    - `video_screen.rs`: `ControlsState`, `ControlAction` y un
      `draw_controls` que devuelve `None` sin dibujar.
    - `quality.rs`:
      - La variante `QualityError::UmbralInvalido(&'static str)`, con
        `Display` "Umbral invalido: <clave>".
      - `validate` da `Ok(())`, `from_config` da `Ok(Default)` y
        `from_config_or_default` da `(Default, None)`.
    - `config_loader.rs`:
      - `Config::parse` es el bucle de `load` movido tal cual.
      - `load` sigue leyendo línea por línea con
        `lines().map_while(Result::ok)` y delega en `parse`. Así, ante
        UTF-8 inválido se comporta igual que antes. Un primer borrador usaba
        `read_to_string` y Claude lo corrigió por esa diferencia.
      - `get_value` es `self.map.get(key)`.
  - **1.3 y 1.4, tests**:
    - En `quality_panel.rs`, `calidad_3_1` a `calidad_3_9` y
      `drain_aplica_cada_bye_en_orden`. El helper `render` dibuja
      `show_header`, `draw_controls` y `show_detail` en dos frames sobre un
      `egui::Context::default()`, con `screen_rect` de 1024×768, y junta el
      texto y el rectángulo de cada `Shape::Text`.
    - En `quality.rs`, `calidad_3_10` y `calidad_3_11`, sobre
      `Config::parse`.
    - En `config_loader.rs`, `config_parse_lee_enteros_booleanos_y_texto`.
    - El grep de la regla 4 sobre los tests nuevos no encuentra nada
      (`UdpSocket`, `TcpStream`, `CameraController`, `nokhwa`,
      `thread::sleep`, `Instant::now`, `SystemTime::now`, `Config::load`,
      `client.config`).
  - **1.5, fase roja.** Salida completa en
    `docs/experimento/salidas/paso-8-hito3-fase-roja.txt`.
    - `cargo test calidad_3_` → `FAILED. 1 passed; 10 failed`.

      | Test | Resultado | Motivo |
      |---|---|---|
      | 3.8 eventos rezagados | pasa | regresión: el canal propio de cada llamada y el "Sin datos" por defecto ya lo cumplen |
      | 3.1 | falla | `show_header` no dibuja: "indicador no dibujado" |
      | 3.2 | falla | `level` da `SinDatos`, se esperaba `Buena` |
      | 3.3 | falla | `toggle_detail` no abre el detalle (`panel.detail_open()` da `false`) |
      | 3.4 | falla | falta "RTT —" en el render |
      | 3.5 | falla | a los 4,9 s la vista dice "Sin datos", no "Buena" |
      | 3.6 | falla | el canal no se vacía: `SinDatos` en vez de `Mala` |
      | 3.7 | falla | el panel de la llamada anterior no registra datos: `SinDatos` en vez de `Buena` |
      | 3.9 | falla | `draw_controls` no dibuja: falta el botón "Camara ON" |
      | 3.10 | falla | `from_config` ignora `quality_loss_good_pct: 3` (`[2.0, 10.0]` en vez de `[3.0, 10.0]`) |
      | 3.11 | falla | `from_config` da `Ok` con `quality_jitter_good_ms: -5` en vez de `Err(UmbralInvalido("quality_jitter_good_ms"))` |

    - Tests de soporte:
      - `config_parse_lee_enteros_booleanos_y_texto` → pasa, porque `parse`
        ya es el código de `load` (lo preveía la task 1.5).
      - `drain_aplica_cada_bye_en_orden` → falla: `on_bye` recibe `[]`, no
        `[1, 2]`.
    - `cargo test -- --skip calidad_3_ --skip config_parse_ --skip drain_aplica_`
      → `138 passed; 0 failed; ... 13 filtered out`.
    - `cargo test calidad_ -- --list` → 34 tests.
    - `cargo fmt --all -- --check` → exit 0.
    - `cargo clippy --all-targets` → los 2 avisos de la línea base
      (`sort_by_key` e iterar sobre los valores del mapa).
    - `cargo clippy --lib --bins -- -D clippy::unwrap_used -D clippy::expect_used`
      → exit 0.
  - **El hook `Stop` bloqueó el final del turno.** `.claude/hooks/check.sh`
    corre `cargo test --quiet -- --skip calidad_` mientras existe
    `.claude/fase-roja`. El test de soporte `drain_aplica_cada_bye_en_orden`
    no tiene el prefijo `calidad_`, así que el hook lo corrió y falló:
    `116 passed; 1 failed; ... 34 filtered out`. Claude propuso tres
    opciones: implementar la task 2.6, ampliar el `--skip` del hook o
    dejarlo así hasta el apply siguiente. El usuario eligió la tercera:
    **no se modificó el hook**, y la task 2.6 va primera en la
    implementación para que el test pase a verde.
  - `test_credentials.csv` cambió con `cargo test` (y con el hook) y se
    restauró con `git checkout -- test_credentials.csv` antes de cada
    commit.
  - Tasks: 1.1 a 1.5 marcadas. `openspec instructions apply` →
    `{'total': 18, 'complete': 5, 'remaining': 13}`.
- Intervenciones:
  - El usuario decidió no modificar el hook ante el bloqueo por el test de
    soporte sin prefijo, y adelantar la task 2.6.
  - Pidió los tres commits en orden. El paso 1, el commit de la propuesta,
    no hizo falta porque ya estaba en `af2b6a9`. En el paso 2, Claude
    agregó solo `docs/experimento/bitacora.md` en lugar de
    `docs/experimento`, para que la salida de la fase roja entrara en el
    commit de los tests.
- Commit / PR:
  - `b8ff113 docs: bitácora propuesta y revisión del hito 3`: las entradas
    de proponer y revisar.
  - `eda8f6d test: tests de aceptación del hito 3 (en rojo)`: 7 archivos,
    698 inserciones y 27 borrados. Incluye la salida, `tasks.md` y los 5
    archivos de `src/`.
  - Sin push ni PR. Esta entrada queda sin commitear.

### 2026-10-28 · Paso 8 · Hito 3, implementar (tasks 2.1 a 3.4)
- Pedido: implementar el change empezando por la task 2.6, para que el test
  de soporte que bloqueaba el hook pase a verde. Después, el resto de los
  grupos de a uno, corriendo `cargo test calidad_3_` y `cargo test` después
  de cada grupo, tildando las tasks y sin borrar `.claude/fase-roja` hasta
  que pasaran los 11 `calidad_3_` y los 151 tests.
- Prompt o spec: el pedido de implementar está en el segundo prompt de la
  entrada anterior (desde "Después seguí con /opsx:apply call-quality-ui").
  Este registro lo pidió este prompt:
  ```
  Restaurá test_credentials.csv si aparece modificado y commiteá en dos partes:
  1. git add src config openspec && git commit -m "feat: indicador de calidad en la pantalla de video (hito 3)"
  2. git add docs/experimento && git commit -m "docs: bitácora fase roja e implementación del hito 3"
  Antes, registrá en la bitácora la etapa implementar con lo que me contaste: 2.6 primero por el hook, el diff idéntico de draw_controls, el salto de línea de client.config y la verificación del grupo 3. Mostrame git log --oneline -6.
  ```
  Spec: `openspec/changes/call-quality-ui/`, tasks 2.1 a 2.9 y 3.1 a 3.4.
- Resultado:
  - **Orden**: 2.6, 2.3, 2.4, 2.5, 2.1, 2.2, 2.7, 2.8, 2.9 y después el
    grupo 3.
    - **2.6 primero, por el hook.** El hook `Stop` bloqueaba porque
      `drain_aplica_cada_bye_en_orden` no tiene el prefijo `calidad_`.
      `drain_engine_events` pasó a vaciar el canal y a tratar cada evento
      en el momento: `Bye` llama a `on_bye(ssrc)`, `CallQuality` va al
      panel y `RtcpStats` se descarta.
    - Con solo la 2.6, el test seguía fallando (`left: SinDatos`,
      `right: Buena`). Los BYE ya llegaban como `[1, 2]`, pero el test
      también comprueba que el panel registre el `CallQuality`, que es la
      task 2.3. Por eso la 2.3 se hizo a continuación. Con ella pasaron
      `drain_aplica_cada_bye_en_orden`, `calidad_3_6`, `calidad_3_7` y
      `calidad_3_8`.
    - La 2.3 se cerró con la 2.4: `calidad_3_2` y `calidad_3_5` también
      comprueban la etiqueta de la vista. La 2.5 se marcó después de la
      2.7, porque `calidad_3_9` necesita `draw_controls`. La 2.9 se hizo
      junto con la 2.8, porque `VideoScreen::new` pasó a recibir los
      umbrales y sin ella no compilaba.
  - **Implementación**:
    - `quality_panel.rs`:
      - 4 slots en el orden Envío video, Envío audio, Recepción video y
        Recepción audio (`slot_index` con `match`, sin cambiar los derives
        de `RtcpMediaKind`), combinados con `peor()`.
      - `view` arma las filas. Una fila en "Sin datos" tiene
        `values: None`.
      - `format_loss` da "Pérdida 10,2 %", `format_jitter` da
        "Jitter 45 ms" y `format_rtt` da "RTT 250 ms" o "RTT —".
      - `show_header` dibuja el título y, a la derecha, el botón
        "● <nivel>" con su color, que al pulsarse llama a
        `toggle_detail`.
      - `show_detail` dibuja la `Window` "Calidad de la llamada", anclada
        en `LEFT_BOTTOM [10, -10]`, sin redimensionar ni colapsar y con
        `max_height(DETAIL_MAX_HEIGHT)` = 160.
    - `quality.rs`:
      - `validate` revisa cada par y nombra la clave de `client.config`
        del valor rechazado.
      - `from_config` lee con `read_number` sobre `get_value`: una clave
        ausente toma el valor por defecto, un `Number` pasa por
        `f64::from`, `u32::try_from` o `u64::try_from`, y cualquier otro
        tipo da `UmbralInvalido(clave)`.
      - `from_config_or_default` devuelve los umbrales de producción y el
        error cuando la lectura falla.
    - **`draw_controls`, con un diff idéntico.** El dibujo pasó a la
      función pura y `show_controls` quedó como un `match` sobre
      `ControlAction` con los mismos efectos de antes. En
      `git diff v0.1.0-baseline -- src/client/ui/video_screen.rs`, cada
      literal de los botones ("Camara ON", "Camara OFF", "Finalizar
      llamada", "📎 Enviar archivo", "⏳ Esperando conexión..."), el
      tooltip, `rfd::FileDialog`, `.set_title("Seleccionar archivo")`,
      `send_file` y "Seleccionando archivo..." aparece una vez quitado y
      una vez agregado, idéntico. El único cambio es
      `if self.is_muted { "Unmute" } else { "Mute" }`, que pasó a
      `state.is_muted` con el mismo valor. Los mensajes de estado de la
      cámara y del mute, `start_camera`, `stop_camera` y `set_audio_mute`
      no figuran en el diff porque sus líneas no cambiaron.
    - `video_screen.rs`:
      - Campos `quality` y `call_start`. `now = call_start.elapsed()` se
        calcula una vez por frame.
      - `process_engine_events` llama a `drain_engine_events` con un
        `on_bye` que tiene el log, el estado, `close_requested`,
        `stop_camera` y `request_repaint`. El log y el estado del BYE
        tienen el mismo texto que en la línea base; solo cambió la
        indentación.
      - Se borraron `sr_stats`, `rr_stats` y `show_stats`. `grep` de
        `fraction_lost`, `highest_seq` y "Estadísticas de Red" en el
        archivo: vacío.
    - `interfaz.rs`: `GuiApp::new` llama a `from_config_or_default` y, si
      hay error, loguea con `logger.error`. `transition_to_video` le pasa
      los umbrales a `VideoScreen::new`.
    - **`config/client.config`**: se agregaron un comentario y las 8
      claves `quality_*` con los valores de producción.
      `git diff --stat` muestra `11 +-`, con un borrado, porque el archivo
      original no terminaba con salto de línea y `jitter_buffer_ms: 500`
      cuenta como quitada y agregada. Los valores no cambiaron.
  - **Al terminar el grupo 2**:
    - `cargo build` termina sin avisos.
    - `cargo test calidad_3_` → `11 passed; 0 failed`.
    - `cargo test` → `151 passed; 0 failed`.
    - `cargo clippy --lib --bins -- -D clippy::unwrap_used -D clippy::expect_used`
      → exit 0.
  - **Verificación del grupo 3.** Salidas completas en
    `docs/experimento/salidas/paso-8-hito3-verificacion.txt` y
    `docs/experimento/salidas/paso-8-hito3-valgrind.txt`.
    - 3.1: con los 11 y los 151 en verde, se borró `.claude/fase-roja`.
      Después, `cargo test` → `151 passed; 0 failed` (exit 0).
    - 3.2:
      - `cargo fmt --all -- --check` → exit 0.
      - `cargo clippy --all-targets` → solo los 2 avisos de la línea base
        (`sort_by_key` e iterar sobre los valores del mapa), cada uno en
        `lib` y en `lib test`, como en la línea base.
      - `cargo clippy --lib --bins -- -D clippy::unwrap_used -D clippy::expect_used`
        → exit 0.
      - En `git diff v0.1.0-baseline -- src` no hay `-> Result<_, String>`
        ni `Box<dyn Error>` nuevos.
      - `cargo test calidad_ -- --list` → 34 nombres, los 34 con el patrón
        `calidad_[0-9]+_[0-9]+_[a-z0-9_]+`.
      - El grep de la regla 4 sobre los tests nuevos no encuentra nada.
    - 3.3:
      - `git diff --stat v0.1.0-baseline -- src/server/` sale vacío.
      - `git diff --stat 62a4f95 -- src config` muestra solo los
        archivos de "Impact": `quality.rs`, `interfaz.rs`, `ui/mod.rs`,
        `quality_panel.rs`, `video_screen.rs`, `config_loader.rs` y
        `config/client.config`, con 892 inserciones y 119 borrados.
      - `src/client/rtcp/` y `src/client/thread.rs` no tienen cambios.
      - `calidad_1_12` no aparece en el diff de `quality.rs`.
    - 3.4: `cargo valgrind test --lib` → `151 passed; 0 failed` en
      26,66 s, exit 0 y sin reportes de errores ni fugas.
      `openspec validate call-quality-ui --strict` →
      `Change 'call-quality-ui' is valid`.
  - Tasks: `openspec instructions apply` → `all_done`,
    `{'total': 18, 'complete': 18, 'remaining': 0}`.
  - `test_credentials.csv` cambió con cada corrida de `cargo test` y se
    restauró cada vez con `git checkout -- test_credentials.csv`.
  - Pendientes del hito:
    - la skill `roomrtc-verify` y `/opsx:verify`;
    - la prueba manual de la ubicación del detalle (Hito 4);
    - `/opsx:archive call-quality-ui`;
    - el push y el PR (paso 8.10).
- Intervenciones: el usuario fijó el orden (la 2.6 primero), la condición
  para borrar `.claude/fase-roja` y los dos commits.
- Commit / PR: `feat: indicador de calidad en la pantalla de video (hito 3)`
  (código, `config/` y `tasks.md`) y
  `docs: bitácora fase roja e implementación del hito 3` (esta entrada, la
  de la fase roja y las dos salidas nuevas). Los hashes se ven en
  `git log`. Sin push ni PR.

### 2026-10-28 · Paso 8 · Hito 3, correcciones del code review
- Pedido: explicar por qué `cargo test --lib` daba 159 tests y no 151, y
  aplicar los hallazgos del `/code-review` del Hito 3 como tasks de un grupo
  5 de `tasks.md`, de a uno. El hallazgo 6 se documenta sin cambio de
  código. Al final: `roomrtc-verify`, restaurar `test_credentials.csv`,
  commit y esta entrada.
- Prompt o spec: dos prompts, en orden. El primero fue el comando, sin
  argumentos (corrió en segundo plano):
  ```
  /code-review
  ```
  ```
  Antes de tocar nada: ¿por qué cargo test --lib da 159 tests si esperábamos 151 (138 + 11 + 2)? Listame cuáles son los 8 de más y de qué task salen.

  Después, agregá en tasks.md un grupo 5 "Hallazgos del code review" con una task por cada uno de estos y aplicalos de a uno:
  - 5.1 (hallazgo 1): agrupá los parámetros de VideoScreen::new en un struct para que clippy vuelva a la línea base de 2 avisos. Sin #[allow].
  - 5.2 (hallazgo 2): corregí panel_combina_los_cuatro_slots_y_ubica_cada_fila para que deje vacío el slot de recepción de audio, como dice la task 4.1, y verifique que ese slot no cuenta para el nivel combinado y no muestra valores.
  - 5.3 (hallazgo 3): separá from_config_rechaza_histeresis_y_tiempo_sin_datos_negativos en dos tests, uno para negativos y otro para el valor no numérico.
  - 5.4 (hallazgo 4): show_header usa panel.level(now) en vez de armar la vista completa.
  - 5.5 (hallazgo 5): el helper frame de los tests dibuja en el mismo orden que VideoScreen::update. Si eso rompe el test del clic, avisame antes de cambiar el test.
  - 5.6 (hallazgo 7): helper controles(muted, sctp) en los tests.
  El hallazgo 6 no cambia código: anotá en design.md por qué RtcpStats sigue en el canal (lo exige la 2.7) y que es candidato a sacar más adelante.

  Al terminar, verificá con la skill roomrtc-verify (clippy tiene que dar exactamente los 2 avisos de la línea base), restaurá test_credentials.csv y commiteá "fix: hallazgos del code review (hito 3)". Registrá en la bitácora la etapa code review con los 7 hallazgos y qué se hizo con cada uno.
  ```
  Spec: `openspec/changes/call-quality-ui/`:
  - `tasks.md`: grupo nuevo "5. Hallazgos del code review" (5.1 a 5.8).
    La 5.7 es el hallazgo 6 y la 5.8 es la verificación.
  - `design.md`:
    - D4 suma por qué `RtcpStats` sigue en el canal.
    - D10 nueva, "Ajustes del code review": el struct `CallChannels` y el
      orden de dibujo del helper `frame`.
- Resultado:
  - **Los 8 tests de más.** Salen todos de la task 4.1 ("Cobertura del
    código nuevo"), que estaba hecha pero sin commitear ni tildar. La task
    misma esperaba 159 (151 + 8). Comprobado con
    `git diff -U0 -- src/ | grep -E '^\+\s*fn '`:
    - `quality_panel.rs`: `panel_combina_los_cuatro_slots_y_ubica_cada_fila`,
      `drain_descarta_rtcp_stats`, `draw_controls_con_sctp_listo_y_muteado`,
      `draw_controls_devuelve_el_boton_pulsado` y
      `clic_en_el_indicador_abre_y_cierra_el_detalle`.
    - `quality.rs`: `validate_rechaza_umbral_mala_no_finito` y
      `from_config_rechaza_histeresis_y_tiempo_sin_datos_negativos`.
    - `config_loader.rs`: `config_load_lee_el_archivo_y_tolera_que_falte`.
  - **Los 7 hallazgos.** El reviewer corrió `cargo test --lib` (159 pasan),
    `cargo fmt --check` y clippy sobre el trabajo sin commitear:

    | # | Hallazgo | Qué se hizo |
    |---|---|---|
    | 1 | Con `thresholds`, `VideoScreen::new` tiene 8 parámetros y `clippy::too_many_arguments` suma un tercer aviso a la línea base (`video_screen.rs:127`) | Task 5.1: struct `CallChannels { ui, events, sctp_events }` en `video_screen.rs`, con los tres receptores que `CallSession::new` crea para cada llamada. `VideoScreen::new` queda con 6 parámetros, y los umbrales siguen siendo uno propio, como dice "Impact" de `proposal.md`. Sin `#[allow]`. `interfaz.rs` arma el struct. Clippy vuelve a dar los 2 avisos de la línea base |
    | 2 | La task 4.1 dice que el test deja vacío el slot de recepción de audio, pero el test cargaba los 4 slots | Task 5.2: el test ya no manda evento de recepción de audio, y esa fila se espera en "Sin datos", gris y con `values: None`. Como `peor()` es `max` y "Sin datos" es el nivel más bajo, el assert del nivel combinado ("Mala") no distingue si el slot vacío cuenta o no. Por eso Claude sumó un segundo panel: tres slots "Buena" y recepción de audio vacía dan "Buena", no "Sin datos" |
    | 3 | `from_config_rechaza_histeresis_y_tiempo_sin_datos_negativos` también prueba `quality_rtt_good_ms: true`, que no es negativo | Task 5.3: el caso del booleano pasó a `from_config_rechaza_umbral_no_numerico`, y el original quedó solo con los negativos |
    | 4 | `show_header` arma la vista completa (4 filas y 12 `String`) solo para la etiqueta y el color | Task 5.4: usa `panel.level(now)` con `level_label` y `level_color` |
    | 5 | El helper `frame` dibuja la cabecera antes que `show_detail`, al revés que `VideoScreen::update` | Task 5.5: `frame` llama primero a `show_detail` y después al `CentralPanel`. El test del clic siguió pasando, así que no hubo que consultar ni cambiarlo |
    | 6 | `drain_engine_events` descarta `RtcpStats`, que el motor sigue mandando cada segundo | Task 5.7, sin cambio de código: en design.md D4 se anotó que el escenario 2.7 exige que el motor lo emita y que quitarlo tocaría `thread.rs`. Queda como candidato a sacar en un change que modifique ese escenario |
    | 7 | `ControlsState` se arma a mano en al menos 4 tests | Task 5.6: helper `controles(is_muted, sctp_ready)`. `grep "ControlsState {"` en `quality_panel.rs` da solo el helper |

  - **Verificación (`roomrtc-verify`, task 5.8).** Hito 3, con base `HEAD`
    `1316255` y los cambios sin commitear (task 4.1 y grupo 5):
    - `cargo test` → exit 0,
      `test result: ok. 160 passed; 0 failed; 0 ignored` (159 + el test
      separado en la 5.3). Salida:
      `docs/experimento/salidas/paso-8-hito3-review-cargo-test.txt`.
    - `cargo clippy --all-targets` → exit 0, solo los 2 avisos de la línea
      base, en `src/client/call/video_jitter_buffer.rs:268:24` y
      `src/client/ice/agent.rs:103:9`, duplicados en `lib test`. Salida:
      `docs/experimento/salidas/paso-8-hito3-review-cargo-clippy.txt`.
    - `cargo fmt --all -- --check` → exit 0, sin diferencias.
    - Ninguno de los 107 tests de la línea base falta (`comm` vacío). No hay
      `#[ignore]` nuevos, `--ignored` no lista nada y en el diff no se
      quitó ninguna línea con `assert`, `#[test]` ni `should_panic`.
    - `cargo test calidad_3_` → `11 passed; 0 failed`. `cargo test calidad_ -- --list`
      → 34 nombres, todos con el patrón.
    - `openspec validate call-quality-ui --strict` →
      `Change 'call-quality-ui' is valid`.
  - `test_credentials.csv` quedó modificado por los tests y se restauró con
    `git restore test_credentials.csv`.
  - El commit incluye también la task 4.1, que estaba sin commitear. La 4.1
    sigue sin tildar: falta comprobar que la cobertura de las líneas nuevas
    supera el 80 % con `cargo llvm-cov`.
- Intervenciones:
  - El usuario pidió explicar los 159 tests antes de tocar nada, definió
    cada task del grupo 5 y la condición de consultar si la 5.5 rompía el
    test del clic (no lo rompió).
  - Por su cuenta, Claude:
    - agrupó los canales y no los umbrales en la 5.1;
    - sumó el segundo panel de la 5.2;
    - agregó las tasks 5.7 (hallazgo 6) y 5.8 (verificación);
    - agregó la D10 de design.md.
- Commit / PR: `bb67244` `fix: hallazgos del code review (hito 3)`. Esta
  entrada y las dos salidas quedan sin commitear. Sin push ni PR.

### 2026-10-28 · Paso 8 · Hito 3, cierre del hito
- Pedido: medir la cobertura de las líneas nuevas y cerrar la task 4.1,
  archivar `call-quality-ui`, validar las specs principales y cerrar el
  Hito 3 en la bitácora con todas sus etapas.
- Prompt o spec:
  ```
  1. Corré cargo llvm-cov sobre los archivos tocados en el hito (quality_panel.rs, quality.rs, config_loader.rs, video_screen.rs, interfaz.rs) y decime la cobertura de líneas de cada uno y de las líneas nuevas. Si las líneas nuevas superan el 80 %, tildá la 4.1. Si no, decime qué líneas quedan sin cubrir antes de agregar tests. Guardá la salida en docs/experimento/salidas/paso-8-hito3-llvm-cov.txt.
  2. Restaurá test_credentials.csv y commiteá: git add docs/experimento openspec && git commit -m "docs: bitácora code review y cobertura del hito 3"
  3. Seguí con /opsx:archive call-quality-ui. Después corré openspec validate --specs --strict y openspec list. Si algún requisito pasa de 500 caracteres, acortalo sin cambiar las reglas y avisame. Commit: "docs: archiva call-quality-ui".
  4. Usá la skill roomrtc-bitacora para cerrar el Hito 3 (todas las etapas) y commiteá "docs: bitácora del hito 3". Mostrame git log --oneline -8 y git status.
  ```
  Spec: `openspec/changes/archive/2026-10-28-call-quality-ui/` (archivada,
  con las 27 tasks tildadas), sincronizada en
  `openspec/specs/call-quality/spec.md` y
  `openspec/specs/rtcp-statistics/spec.md`.
- Resultado:
  - **Cobertura (task 4.1).** `cargo llvm-cov --lib --lcov` sobre `HEAD`
    `bb67244` → `test result: ok. 160 passed; 0 failed`. Salida:
    `docs/experimento/salidas/paso-8-hito3-llvm-cov.txt`.
    - Cobertura de líneas por archivo (`cargo llvm-cov report --summary-only`):

      | Archivo | Líneas | Sin cubrir | Cobertura |
      |---|---|---|---|
      | `client/ui/quality_panel.rs` | 537 | 7 | 98.70 % |
      | `client/call/quality.rs` | 450 | 1 | 99.78 % |
      | `config_loader.rs` | 73 | 3 | 95.89 % |
      | `client/ui/video_screen.rs` | 377 | 345 | 8.49 % |
      | `client/interfaz.rs` | 217 | 217 | 0.00 % |
      | TOTAL de la lib | 10150 | 5427 | 46.53 % |

    - Líneas nuevas: las agregadas en `git diff -U0 62a4f95 HEAD`, cruzadas
      con las líneas `DA:` del lcov (un script en el scratchpad de la
      sesión). Las no ejecutables no cuentan:

      | Archivo | Ejecutables nuevas | Cubiertas | Cobertura |
      |---|---|---|---|
      | `quality_panel.rs` | 519 | 518 | 99.81 % |
      | `quality.rs` | 144 | 144 | 100.00 % |
      | `config_loader.rs` | 51 | 50 | 98.04 % |
      | `video_screen.rs` | 76 | 30 | 39.47 % |
      | `interfaz.rs` | 14 | 0 | 0.00 % |
      | **Total** | **804** | **742** | **92.29 %** |

    - Supera el 80 %, así que se tildó la 4.1. Lo que queda sin cubrir son
      los envoltorios de `VideoScreen` y `GuiApp`, que la 4.1 ya excluía
      porque no se pueden construir en un test, y dos líneas sueltas:
      - `quality_panel.rs:75`, el brazo de `slot_index` de recepción de
        audio. Quedó sin cubrir con la task 5.2, que sacó el evento de
        recepción de audio de `panel_combina_los_cuatro_slots_y_ubica_cada_fila`.
      - `config_loader.rs:62`, una llave de cierre de `Config::parse`.
    - `test_credentials.csv` no cambió con esta corrida.
    - Commit: `46970d8 docs: bitácora code review y cobertura del hito 3`.
      Incluye la entrada del code review, las salidas del code review y de
      cobertura, y la 4.1 tildada. La entrada del code review decía que
      "la 4.1 sigue sin tildar" y que la entrada quedaba sin commitear:
      las dos cosas quedan resueltas con este commit.
  - **Archive (`/opsx:archive call-quality-ui`).**
    - `openspec status` → 4 artefactos `done`. `openspec list --json` →
      `completedTasks: 27`, `totalTasks: 27`.
    - Sincronización de las specs, hecha por Claude con un script que copia
      los bloques del delta sin transcribirlos:
      - `call-quality`: se agregaron los 6 requisitos ADDED (de 14 a 20),
        con 11 escenarios `calidad_3_`.
      - `rtcp-statistics`: MODIFIED "Entrega de eventos a la pantalla de
        video" reemplazado, y REMOVED "Ventana de estadísticas de red"
        quitado. El script dejó pegado el requisito siguiente y Claude
        agregó la línea en blanco que faltaba.
      - No quedó ningún encabezado de delta en las specs principales.
    - No se preguntó si sincronizar: el follow-up de `tasks.md` ya decía
      que el archive saca "Ventana de estadísticas de red" de
      `openspec/specs/rtcp-statistics/spec.md`.
    - El change se movió a
      `openspec/changes/archive/2026-10-28-call-quality-ui/`.
    - `openspec validate --specs --strict` → `✓ spec/call-quality`,
      `✓ spec/rtcp-statistics`, `Totals: 2 passed, 0 failed (2 items)`,
      exit 0. `openspec list` → `No active changes found.`
    - Largo de los requisitos (texto antes del primer escenario): ninguno
      pasa de 500 caracteres. Los más largos son "Procesamiento de SR
      entrantes" con 496, "Procesamiento de BYE" con 495 y "Procesamiento
      de RR entrantes" con 492, todos de `rtcp-statistics` y anteriores a
      este hito. No se acortó nada.
    - Commit: `d4863f2 docs: archiva call-quality-ui`.
  - **Etapas del hito y sus commits.** El commit de cada entrada sale de
    `git show <hash> -- docs/experimento/bitacora.md`. Las entradas
    originales no se modifican.

    | Etapa (entrada) | Commit del trabajo | Commit de la entrada |
    |---|---|---|
    | Apertura del Hito 3 | — (sin código) | `bbe0bae` (21:22:33) |
    | Explore | — | **no hay entrada** (ver Pendientes) |
    | Proponer | `af2b6a9` (22:12:40) | `b8ff113` (22:24:33) |
    | Revisar y `/opsx:update` | `af2b6a9` (el change ya entró revisado) | `b8ff113` |
    | Tests en rojo (1.1 a 1.5) | `eda8f6d` (22:24:34) | `1316255` (23:07:51) |
    | Implementar (2.1 a 3.4) | `12c9a95` (23:07:51) | `1316255` |
    | Cobertura (4.1), hecha antes del code review | tests en `bb67244` (23:36:03), sin commitear hasta ese momento; task tildada en `46970d8` (23:42:14) | esta entrada |
    | Correcciones del code review (grupo 5) | `bb67244` (23:36:03) | `46970d8` |
    | Archive | `d4863f2` (23:44:20) | esta entrada |
    | Cierre del hito | — | `docs: bitácora del hito 3` (este commit) |

  - **Tests de regresión que pasaron desde el inicio** (entrada "tests en
    rojo"):
    - `calidad_3_8_eventos_rezagados_no_llegan_a_la_llamada_nueva`: pasó en
      la fase roja, porque el canal propio de cada llamada y el "Sin datos"
      por defecto ya lo cumplían.
    - `config_parse_lee_enteros_booleanos_y_texto`: pasó desde el andamiaje,
      porque `parse` es el cuerpo de `load` movido tal cual.
    - Los 138 tests previos al hito (107 de la línea base, 14 `calidad_1_`,
      9 `calidad_2_` y 8 de soporte) pasaron en cada etapa: 138 en la fase
      roja (`--skip`), después 151, 159 y 160.
  - **Estado final del hito**:
    - Tests: 160 pasan, 0 fallan (lib): 138 + 11 `calidad_3_` + 2 de
      soporte de la fase roja + 8 de la 4.1 + 1 de la 5.3.
    - `cargo test calidad_ -- --list` → 34 nombres (14 + 9 + 11), todos
      con el patrón.
    - Clippy: los 2 avisos de la línea base. `cargo fmt`: exit 0.
    - `src/server/`, `src/client/rtcp/` y `src/client/thread.rs`: sin
      cambios.
    - Cobertura de las líneas nuevas: 92.29 %.
    - `cargo valgrind test --lib`: la última corrida es la de la task 3.4,
      con 151 tests. No se volvió a correr después de la 4.1 ni del code
      review.
    - Specs: `openspec validate --specs --strict` → 2 passed. Change
      archivado y sin changes activos.
    - Inicio del hito: pendiente (hora del `/opsx:explore`). Último commit
      de trabajo: `d4863f2`, a las 23:44:20.
  - **Pasan al Hito 4** (prueba manual):
    - Vuelta a la lista de usuarios al terminar la llamada por "Finalizar
      llamada" o por BYE.
    - El detalle no llega a la fila de controles, ni siquiera al achicar la
      ventana del cliente.
    - Los controles funcionan como antes.
  - **Mejora fuera de alcance**: sacar `EngineEvent::RtcpStats` del canal,
    en un change que modifique el escenario 2.7 (design.md D4 archivado).
- Intervenciones: el usuario fijó el umbral de cobertura para tildar la
  4.1, el criterio de los 500 caracteres y los tres commits. No hubo
  correcciones.
- Commit / PR: `46970d8` (code review y cobertura), `d4863f2` (archive) y
  `docs: bitácora del hito 3` (esta entrada). La rama `feat/calidad-h3-ui`
  no está publicada (`git ls-remote --heads origin feat/calidad-h3-ui` sale
  vacío), así que el push y el PR hacia `feat/indicador_calidad` (paso
  8.10) siguen pendientes.
- Pendientes del hito:
  - Entrada del `/opsx:explore` del Hito 3 y su hora, que es el inicio del
    hito con el criterio explore → PR. No está en esta sesión y no se
    reconstruye.
  - `/opsx:verify`: el follow-up del change lo pedía antes del PR y no se
    corrió.
  - `cargo valgrind test --lib` con los 160 tests.
  - Push, PR, SonarQube Cloud del PR y la fila "Hito 3" de "Costo por
    hito" (sesiones, tiempo, costo, tokens y líneas +/−, que salen del PR).

### 2026-10-29 · Paso 8 (aclaración) · Explore del Hito 3 e inicio del hito
- Pedido: completar el pendiente "entrada del `/opsx:explore` del Hito 3 y
  su hora" de la entrada "Hito 3, cierre del hito", con el prompt que pasó
  el usuario y la hora sacada de los registros de sesión.
- Prompt o spec: el prompt del explore, tal como lo pasó el usuario:
  ```
  /opsx:explore Hito 3: mostrar el indicador en VideoScreen
  (src/client/ui/video_screen.rs). Proponé cómo separar el estado (QualityPanel)
  del dibujo para testearlo, cómo dibujar en un egui::Context sin ventana en los
  tests, dónde ubicar el indicador sin tapar los controles y cómo leer los
  umbrales de config/client.config con los valores de producción por defecto.
  Tené en cuenta lo heredado del Hito 2 que está en la bitácora: el hallazgo 6
  (QualityThresholds), la decisión D6 (un tracker por sentido y por medio) y la
  rama vacía de CallQuality en process_engine_events.
  ```
  El pedido de esta aclaración está en el prompt de la entrada siguiente
  (punto 1).
- Resultado:
  - Búsqueda: `grep -l "opsx:explore Hito 3"` sobre los `.jsonl` de
    `~/.claude/projects/-home-franco-Escritorio-TPP-TPP-SDD-Sistema-de-Videollamadas-Rust/`
    encontró dos sesiones. Una es la sesión actual (`b2473da9`), donde
    aparece solo dentro del pedido de esta aclaración. La otra es
    `a4e9fd82-91f6-4a7a-9c04-74b675e43f5e`.
  - En `a4e9fd82`, el primer mensaje de usuario con
    `<command-name>/opsx:explore</command-name>` y
    `<command-args>Hito 3: mostrar el indicador en VideoScreen …` tiene
    `"timestamp": "2026-10-29T00:25:29.725Z"`, que en hora local (−03:00)
    es **2026-10-28 21:25:29**. Cae dentro del rango que indicó el usuario
    (21:25 a 21:36).
  - **Inicio del Hito 3 (criterio explore → PR): 2026-10-28 21:25:29**,
    sesión `a4e9fd82`. Es 3 minutos después de `bbe0bae docs: apertura del
    hito 3` (21:22:33).
  - Las decisiones del explore no se reconstruyen acá. Las que tomó el
    change figuran en la entrada "Hito 3, proponer" y en el design
    archivado (D1 a D9).
- Intervenciones: el usuario pasó el prompt textual y el rango horario, y
  pidió sacar la hora exacta de los registros de sesión.
- Commit / PR: `docs: verify y valgrind final del hito 3`, junto con la
  entrada siguiente.

### 2026-10-29 · Paso 8 · Hito 3, verify (después del archive) y valgrind final
- Pedido: hacer a mano la verificación equivalente a `/opsx:verify` sobre
  el change ya archivado, volver a correr `cargo valgrind test --lib` con los
  160 tests y commitear.
- Prompt o spec:
  ```
  1. Explore del Hito 3. El prompt fue este (copialo tal cual en la entrada):

  /opsx:explore Hito 3: mostrar el indicador en VideoScreen
  (src/client/ui/video_screen.rs). Proponé cómo separar el estado (QualityPanel)
  del dibujo para testearlo, cómo dibujar en un egui::Context sin ventana en los
  tests, dónde ubicar el indicador sin tapar los controles y cómo leer los
  umbrales de config/client.config con los valores de producción por defecto.
  Tené en cuenta lo heredado del Hito 2 que está en la bitácora: el hallazgo 6
  (QualityThresholds), la decisión D6 (un tracker por sentido y por medio) y la
  rama vacía de CallQuality en process_engine_events.

  La hora exacta no la anoté. Sacala de los registros de sesión: buscá en ~/.claude/projects/ (carpeta de este repo) el primer mensaje de hoy que empiece con "/opsx:explore Hito 3" y usá su timestamp, en hora local. Debería estar entre las 21:25 y las 21:36. Anotá también el ID de esa sesión.

  2. /opsx:verify: como el change ya está archivado, hacé la verificación equivalente a mano sobre openspec/changes/archive/<fecha>-call-quality-ui/. Por cada requisito y scenario del delta, indicá dónde está implementado y qué test lo cubre, y clasificá los problemas como CRITICAL, WARNING o SUGGESTION, como haría /opsx:verify. Tiene que dar 0 CRITICAL. En la bitácora, anotá que el verify se hizo después del archive por un error de orden, y cómo se hizo.

  3. Valgrind: corré de nuevo cargo valgrind test --lib con los 160 tests y guardá la salida en docs/experimento/salidas/paso-8-hito3-valgrind-final.txt.

  4. Restaurá test_credentials.csv, commiteá "docs: verify y valgrind final del hito 3" y mostrame git status. El push lo hago yo y después seguimos con el PR.
  ```
  Spec: `openspec/changes/archive/2026-10-28-call-quality-ui/` (delta de
  `call-quality` y `rtcp-statistics`, design, proposal y tasks).
- Resultado:
  - **El verify se hizo después del archive, por un error de orden.** El
    follow-up de `tasks.md` pedía `/opsx:verify` antes del PR. En la etapa
    de cierre se corrió `/opsx:archive` sin haberlo hecho, y el pendiente se
    detectó al registrar el cierre. Con el change archivado, `/opsx:verify`
    no tiene un change activo sobre el cual correr. Por eso Claude hizo la
    verificación a mano, con los mismos tres ejes (completitud, corrección y
    coherencia) y la misma escala de severidad:
    - Requisitos y escenarios: leídos del delta archivado
      (`grep "^### Requirement\|^#### Scenario"` sobre `specs/*/spec.md`).
    - Implementación: ubicada con `grep -n` en `quality_panel.rs`,
      `video_screen.rs`, `quality.rs`, `config_loader.rs`, `interfaz.rs`,
      `config/client.config` y `rtc_engine.rs`.
    - Tests: los nombres de los escenarios contra `cargo test -- --list`, y
      todos en verde en la corrida de valgrind de esta entrada.
    - Coherencia: "Impact" de `proposal.md` contra
      `git diff --stat 62a4f95 HEAD -- src config`, y las tasks tildadas.
  - **Completitud.**
    - Tasks: 27 `[x]` y 0 `[ ]` en el `tasks.md` archivado.
    - "Impact" contra el diff: coinciden los 7 archivos. Son
      `quality_panel.rs` (nuevo), `ui/mod.rs`, `video_screen.rs`,
      `quality.rs`, `config_loader.rs`, `interfaz.rs` y
      `config/client.config`, con 1189 inserciones y 130 borrados.
    - Fuera de alcance, sin cambios: `git diff --stat v0.1.0-baseline -- src/server/`
      vacío, y `git diff --stat 62a4f95 HEAD -- src/client/rtcp src/client/thread.rs`
      vacío.
  - **Requisitos y escenarios del delta:**

    | Requisito (delta) | Implementación | Escenario → test |
    |---|---|---|
    | ADDED Indicador de calidad en la pantalla de video | `QualityPanel::level` (`quality_panel.rs:119`, peor de 4 slots con `peor()`), `level_label`/`level_color` (`:34`, `:43`), `show_header` (`:168`), `drain_engine_events` (`:210`, `while let`); `VideoScreen::update` llama a `show_header` (`video_screen.rs:181`) | 3.1 → `calidad_3_1_sin_eventos_muestra_sin_datos_gris` · 3.2 → `calidad_3_2_tres_buenas_muestran_buena_verde` · 3.6 → `calidad_3_6_frame_con_eventos_pendientes_termina_en_mala`. "Sin datos no empeora": `panel_combina_los_cuatro_slots_y_ubica_cada_fila` (soporte) |
    | ADDED Detalle de calidad en unidades legibles | `view` (`:127`), `format_loss`/`format_jitter`/`format_rtt` (`:53`, `:57`, `:62`), `toggle_detail`, `show_detail` (`:184`, `anchor LEFT_BOTTOM` en `:190`, `DETAIL_MAX_HEIGHT` en `:24`) | 3.3 → `calidad_3_3_detalle_en_unidades_legibles` · 3.4 → `calidad_3_4_rtt_sin_dato_muestra_guion`. Fila vencida sin valores y clic: `panel_combina_…` y `clic_en_el_indicador_abre_y_cierra_el_detalle` (soporte) |
    | ADDED Indicador sin datos por falta de eventos | `QualityTracker` por slot con `stale_after`; reloj `now = call_start.elapsed()` (`video_screen.rs:162`, `update`) | 3.5 → `calidad_3_5_cinco_segundos_sin_eventos_sin_datos` |
    | ADDED Indicador propio de cada llamada | `VideoScreen::new` crea `QualityPanel::new(thresholds)` y `call_start` (`video_screen.rs:161-162`); canal propio en `RtcEngine::new` (`rtc_engine.rs:177`) | 3.7 → `calidad_3_7_llamada_nueva_arranca_sin_datos` · 3.8 → `calidad_3_8_eventos_rezagados_no_llegan_a_la_llamada_nueva` |
    | ADDED Controles de la pantalla de video sin cambios | `draw_controls` (`video_screen.rs:87`) con los textos de la línea base; `show_controls` como envoltorio; `thread.rs` sin cambios (BYE y PLI) | 3.9 → `calidad_3_9_controles_y_tests_existentes_intactos`. Soporte: `draw_controls_con_sctp_listo_y_muteado`, `draw_controls_devuelve_el_boton_pulsado` |
    | ADDED Umbrales desde configuración | `validate` (`quality.rs:106`), `from_config` (`:133`) con `read_number` (`:172`), `from_config_or_default` (`:162`); `Config::parse`/`get_value` (`config_loader.rs:41`, `:69`); `GuiApp::new` loguea el error (`interfaz.rs:63-66`); 8 claves en `config/client.config:12-19` | 3.10 → `calidad_3_10_umbrales_desde_config_con_valores_de_produccion_por_defecto` · 3.11 → `calidad_3_11_umbrales_invalidos_se_rechazan_y_se_usan_los_de_produccion`. Soporte: `validate_rechaza_umbral_mala_no_finito`, `from_config_rechaza_histeresis_y_tiempo_sin_datos_negativos`, `from_config_rechaza_umbral_no_numerico`, `config_parse_lee_enteros_booleanos_y_texto`, `config_load_lee_el_archivo_y_tolera_que_falte` |
    | MODIFIED Entrega de eventos a la pantalla de video | `drain_engine_events` (`quality_panel.rs:210`): `Bye` → `on_bye` (`:218`), `CallQuality` → `on_event`, `RtcpStats` descartado (`:221`); `process_engine_events` (`video_screen.rs:382-388`) con el log "Recibido BYE", el estado "Peer {} finalizó la llamada", `close_requested` y `stop_camera` | "Varios eventos pendientes en un frame" → `calidad_3_6_…` · "BYE del par" → `drain_aplica_cada_bye_en_orden` (orden y ruteo de los BYE; ver W1). Soporte: `drain_descarta_rtcp_stats` |
    | REMOVED Ventana de estadísticas de red | `grep -rn "show_stats\|sr_stats\|rr_stats\|Estadísticas de Red" src/` solo encuentra el assert de `calidad_3_3`, que verifica que no aparece | `calidad_3_3_…` (assert de ausencia) |

  - **Problemas encontrados:**
    - CRITICAL: ninguno.
    - WARNING:
      - W1: los efectos del escenario "BYE del par" (cerrar la llamada,
        detener la cámara y el estado "Peer 2222 finalizó la llamada")
        están en el closure de `VideoScreen::process_engine_events`, que no
        se puede construir en un test. El test automático cubre el ruteo y
        el orden (`drain_aplica_cada_bye_en_orden`), y el texto es el de la
        línea base (entrada "Hito 3, implementar"). Se comprueba en la
        prueba manual del Hito 4.
    - SUGGESTION:
      - S1: `quality_panel.rs:75`, el brazo de recepción de audio de
        `slot_index`, quedó sin cubrir desde la task 5.2. Un evento de
        recepción de audio en cualquier test de soporte lo cubre.
      - S2: `EngineEvent::RtcpStats` sigue viajando por el canal sin
        consumidor (hallazgo 6 del code review, en D4 archivado).
      - S3: la ubicación del detalle respecto de los controles (D3) no
        tiene test automático. Ya figura en Risks y en la prueba manual del
        Hito 4.
    - Resultado: **0 CRITICAL, 1 WARNING y 3 SUGGESTION.**
  - **Valgrind final**: `cargo valgrind test --lib` →
    `test result: ok. 160 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 32.82s`,
    exit 0. La salida no tiene reportes de errores ni de fugas. Salida:
    `docs/experimento/salidas/paso-8-hito3-valgrind-final.txt`.
  - Con esto quedan resueltos tres pendientes de la entrada "Hito 3, cierre
    del hito": el explore y su hora (entrada anterior), `/opsx:verify` y
    `cargo valgrind test --lib` con los 160 tests.
- Intervenciones: Claude había dejado el verify como pendiente en la
  entrada del cierre. El usuario decidió hacerlo a mano sobre el change
  archivado y pidió dejar registrado el error de orden.
- Commit / PR: `docs: verify y valgrind final del hito 3`. El push lo hace
  el usuario. El PR sigue pendiente (paso 8.10).

### 2026-10-29 · Paso 8 (aclaración) · Merge del PR #7 y costo del Hito 3
- Pedido: registrar el merge del PR #7 (Hito 3) y su costo con el criterio
  explore → PR, medido con ccusage.
- Prompt o spec:
  ```
  Registrá en la bitácora el merge y el costo del Hito 3 (tramo explore → PR, con ccusage) y abrí el Hito 4
  ```
- Resultado:
  - **PR #7**: https://github.com/Franco-Favotti/TPP-SDD-Sistema-de-Videollamadas-Rust/pull/7,
    de `feat/calidad-h3-ui` a `feat/indicador_calidad`, `state` MERGED
    (`gh pr view 7`).
    - Creado: `createdAt` 2026-10-29T04:02:46Z (01:02:46 hora local). Es
      el fin del hito con el criterio explore → PR.
    - Mergeado por `Franco-Favotti`: `mergedAt` 2026-10-29T04:22:52Z
      (01:22:52 hora local), merge `05315df`
      (`Merge pull request #7 from Franco-Favotti/feat/calidad-h3-ui`).
    - 13 commits, de `bbe0bae docs: apertura del hito 3` a
      `d09401c docs: mediciones del hito 3`. +4215 / −172 líneas.
  - Esto completa el "Commit / PR" pendiente de las entradas del Hito 3
    ("Hito 3, cierre del hito" y "Hito 3, verify (después del archive)"),
    que no se editan.
  - **Costo del Hito 3.** La fila "Hito 3 (paso 8)" de "Costo por hito" y
    la columna "Hito 3" de "SonarQube Cloud" se cargaron en el commit
    `d09401c docs: mediciones del hito 3` (01:18:15), sin una entrada que
    lo explicara. Esta entrada la suple y no cambia la fila:
    - Tramo: 2026-10-28 21:25:29 (`/opsx:explore`, sesión `a4e9fd82`) a
      2026-10-29 01:02:46 (creación del PR #7): **3 h 37 min**.
    - Sesiones: `a4e9fd82` (tramo 21:25:29 a 23:22:19) y `b2473da9`
      (23:24:17 a 01:02:43).
    - Costo: **≈ 18,37 USD** (12,12 + 6,25), prorrateado por tokens sobre
      el costo de ccusage de cada sesión (12,94 y 6,42). Quedan afuera
      ≈ 0,82 de `a4e9fd82` antes del explore y ≈ 0,17 de `b2473da9`
      después del PR. Salida de la medición:
      `docs/experimento/salidas/paso-8-hito3-ccusage-session.txt`.
    - Tokens del tramo: 416 / 234 441 / 722 244 / 40 163 665, total
      41 120 766.
    - **Recontrol en esta sesión**: `npx ccusage@latest session --since 20261028`
      da los mismos valores para las dos sesiones del hito
      (`a4e9fd8…` 306 / 182,550 / 351,490 / 32,404,263, $12.94;
      `b2473da…` 168 / 63,916 / 428,860 / 9,828,251, $6.42). Salida:
      `docs/experimento/salidas/paso-8-hito3-ccusage-recheck.txt`.
  - **Diferencia en "Líneas +/−"**: la fila dice +4026 / −160, y hoy
    `gh pr view 7` da +4215 / −172. La diferencia son los 189 / 12 de
    `d09401c` (`git show --stat`: 189 insertions, 12 deletions), que se
    pusheó al PR después de medir. La fila no se cambia; el valor del PR
    completo es el de esta entrada.
  - Comparado con los hitos anteriores (fila de cada uno en "Costo por
    hito"): Hito 1 2 h 27 min y ≈ 12,61 USD; Hito 2 3 h 19 min y ≈ 19,86
    USD; Hito 3 3 h 37 min y ≈ 18,37 USD.
- Intervenciones: ninguna.
- Commit / PR: `docs: merge y costo del hito 3` (este commit, en
  `feat/calidad-h4-integracion`; sin push).

### 2026-10-29 · Paso 9 · Apertura del Hito 4 (integración y prueba manual)
- Pedido: abrir el Hito 4 de `docs/feature/test_aceptacion_calidad.md`
  (dos clientes reales con el servidor local, perfiles de
  `test_network.sh`, corte de red, fin de llamada, ubicación del detalle,
  valgrind y SonarQube final de `0.2.0-call-quality`).
- Prompt o spec: el mismo prompt de la entrada anterior y este, que corrige
  lo de OpenSpec y pide verificar el clon nuevo:
  ```
  1. En la entrada de apertura del Hito 4, corregí lo de OpenSpec: el Hito 4 tiene su change, call-quality-integration (Paso 9), con tests de integración en tests/calidad_integracion.rs (calidad_4_1 a 4_3, en memoria y con reloj inyectado), la documentación del indicador en el README y docs/, y la prueba manual con W1, S3 y "volver a la lista de usuarios" del Hito 3. Sigue el mismo ciclo que los hitos anteriores.

  2. Como el repo se volvió a clonar, verificá y anotá en la entrada:
     - que la ruta del clon sea la misma que antes (ccusage agrupa las sesiones por ruta);
     - que .claude/settings.json y .claude/hooks/check.sh estén y funcionen;
     - gh repo set-default (si no está configurado, decime y lo hago yo);
     - mkdir -p logs.

  3. Commiteá en dos partes, igual que en los hitos anteriores:
     - "docs: merge y costo del hito 3" (la entrada 1 y paso-8-hito3-ccusage-recheck.txt);
     - "docs: apertura del hito 4" (la entrada 2).
     Mostrame git log --oneline -3 y git status.
  ```
- Resultado:
  - Rama `feat/calidad-h4-integracion`, creada desde `05315df` (merge del
    PR #7). Según el reflog, el repo se clonó de nuevo a las 19:58:19
    (`clone: from github.com:Franco-Favotti/...`), y la rama se creó a las
    20:01:21 (`checkout: moving from feat/indicador_calidad to feat/calidad-h4-integracion`).
    No tiene commits propios y no está publicada
    (`git ls-remote --heads origin feat/calidad-h4-integracion` sale
    vacío).
  - Punto de partida: `git status` limpio, Hitos 1 a 3 mergeados en
    `feat/indicador_calidad`. `openspec/changes/` sin changes activos.
  - Inicio del Hito 4: pendiente. Con el criterio explore → PR, es la hora
    del primer paso de trabajo del hito.
  - **Change de OpenSpec: `call-quality-integration`** (paso 9), con el
    mismo ciclo que los hitos anteriores (explore, propose, revisión,
    tests en rojo, implementación, code review, verify, archive y PR).
    Todavía no existe: `openspec/changes/` solo tiene `archive/`. Su
    alcance, informado por el usuario:
    - Tests de integración en `tests/calidad_integracion.rs`,
      `calidad_4_1` a `calidad_4_3`, en memoria y con reloj inyectado
      (regla 4 de `CLAUDE.md`). El directorio `tests/` todavía no existe.
    - Documentación del indicador en el README y en `docs/`.
    - Prueba manual, que incluye lo que pasa del Hito 3 (abajo).
  - **Pasan del Hito 3** a la prueba manual:
    - W1 del verify: efectos del BYE del par (cerrar la llamada, detener
      la cámara y el estado "Peer … finalizó la llamada").
    - S3 del verify: el detalle anclado abajo a la izquierda no llega a la
      fila de controles, ni al achicar la ventana.
    - Vuelta a la lista de usuarios al terminar por "Finalizar llamada" o
      por BYE, y controles funcionando como antes.
  - **Sugerencias abiertas** (no son del Hito 4 salvo que se decida otra
    cosa): S1 (brazo de recepción de audio de `slot_index` sin cubrir) y
    S2 (`EngineEvent::RtcpStats` sin consumidor).
  - **Verificación del clon nuevo:**
    - Ruta: `pwd` da `/home/franco/Escritorio/TPP/TPP-SDD-Sistema-de-Videollamadas-Rust`,
      igual al `cwd` de la sesión `a4e9fd82` del Hito 3. Las sesiones
      siguen en la misma carpeta de proyectos
      (`~/.claude/projects/-home-franco-Escritorio-TPP-TPP-SDD-Sistema-de-Videollamadas-Rust/`,
      con `a4e9fd82`, `b2473da9` y la actual `3fc8772d`), y
      `ccusage session` las lista juntas.
    - `.claude/settings.json` y `.claude/hooks/check.sh` vienen en el clon
      (están en `git ls-files`). `settings.json` es JSON válido (`jq .`) y
      `check.sh` es ejecutable. El hook Stop corrió al terminar el turno
      anterior: creó `logs/` y los logs de los tests a las 20:14. A mano,
      `echo '{"stop_hook_active":false}' | CLAUDE_PROJECT_DIR=$PWD .claude/hooks/check.sh`
      → exit 0 (tests y clippy en verde). La corrida modificó
      `test_credentials.csv` y se restauró con `git checkout`.
    - `gh repo set-default`: no está configurado. `gh repo set-default --view`
      no imprime nada y no hay `remote.*.gh-resolved` en `git config`. Lo
      configura el usuario.
    - `mkdir -p logs`: hecho. `logs/` ya existía, creado por el hook.
- Intervenciones: el usuario corrigió lo de OpenSpec. Claude había escrito
  que el Hito 4 no tenía change ni tests `calidad_4_*`, y el hito tiene su
  change, `call-quality-integration`. También pidió verificar el clon
  nuevo y va a configurar `gh repo set-default`.
- Commit / PR: `docs: apertura del hito 4` (este commit, en
  `feat/calidad-h4-integracion`; sin push).

### 2026-10-29 · Paso 9 · Explore del Hito 4 (test de integración en memoria y documentación)
- Pedido: explorar un test de integración en `tests/` con alice y bob
  intercambiando SR y RR en memoria (red limpia, pérdida, reportes
  cortados) y qué documentar del indicador en el README y en `docs/`.
- Prompt o spec: dos prompts, en orden. El primero es el del explore y el
  segundo, el de las decisiones (incluye el pedido de esta entrada y el
  `/opsx:propose` que sigue).
  ```
  /opsx:explore Hito 4: integración. Proponé un test de integración en tests/
  con dos lados (alice y bob) que intercambian SR y RR en memoria durante varios
  ciclos simulados, usando la función pura del Hito 2 y el reloj inyectado, sin
  sockets ni hilos. Tiene que cubrir: red limpia → Buena; pérdida simulada del
  10 % → Mala; reportes cortados → Sin datos a los 5 s. Ojo: un test en tests/
  solo ve la API pública del crate, así que lo que hoy sea #[cfg(test)] no le
  sirve. Proponé también qué agregar al README y a docs/ para explicar el
  indicador y sus estados.
  ```
  ```
  Decisiones: A2 + C1, B1, pasar por bytes con RrPacket/SrPacket sin Logger, agregar los criterios 4.1 a 4.3 y la documentación tal como la propusiste. No toques calidad.yml.

  Registrá en la bitácora la etapa explorar con la hora exacta del primer mensaje de la sesión 3fc8772d (sacala del .jsonl) como inicio del Hito 4.

  Después:
  /opsx:propose call-quality-integration
  - Refactor sin cambio de comportamiento: extraer de rtcp_sender_thread una función pura rtcp_reports(peer, local_ssrc, local, now, ntp) -> (Vec<RtcpPacket>, Vec<EngineEvent>); el hilo la llama con now_ntp(). Test de unidad de rtcp_reports dentro de la lib (C1). calidad_2_8 y los tests de rtcp/ tienen que seguir pasando sin cambios.
  - tests/calidad_integracion.rs con alice y bob en memoria, reloj simulado, SR y RR pasados por to_bytes/from_bytes, eventos por drain_engine_events hasta QualityPanel:
    - calidad_4_1_red_limpia_llega_a_buena (retardo 25 ms, RTT ≈ 50 ms)
    - calidad_4_2_perdida_simulada_lleva_a_mala (12,5 %)
    - calidad_4_3_reportes_cortados_sin_datos_a_los_5_s
  - Criterios 4.1 a 4.3 en docs/feature/test_aceptacion_calidad.md (Given/When/Then), además de la prueba manual existente, que suma W1, S3 y la vuelta a la lista de usuarios.
  - Documentación: sección en el README, docs/calidad_llamada.md (incluido el redondeo del 10 % y la limitación de loopback) y un párrafo en docs/Interfaz_UI.md.
  - Cada requisito del delta por debajo de 500 caracteres. Los tests de soporte llevan el prefijo calidad_4_ o se implementan antes de la fase roja, para que el hook no bloquee.
  ```
- Resultado:
  - **Inicio del Hito 4: 2026-10-29 20:21:47**, sesión `3fc8772d`. Sale
    del `.jsonl` de la sesión: el mensaje con
    `<command-name>/opsx:explore</command-name>` tiene `"timestamp":
    "2026-10-29T23:21:47.992Z"` (−03:00).
    - El primer mensaje de la sesión es anterior: el `/clear` y el pedido
      "Registrá en la bitácora el merge y el costo del Hito 3 …", a las
      20:01:40 / 20:01:52 (`2026-10-29T23:01:40.001Z` y
      `2026-10-29T23:01:52.528Z`). Ese tramo registró el Hito 3 y abrió el
      Hito 4, como el de `949db29a` antes del explore del Hito 1, así que
      con el criterio explore → PR queda fuera del hito. Se usa la hora
      del explore.
  - **API pública** (lo que ve un test en `tests/`, crate `room_rtc`):
    `process_rtcp`, `RtcpContext`, `LocalSsrcs`, `reception_report`
    (`thread.rs`), `PeerInfo::new`, `RemoteRtcpStats::new`,
    `update_remote_rtcp_stats`, los paquetes RTCP con campos `pub`,
    `QualityPanel` y `drain_engine_events`. Lo único `#[cfg(test)]` que
    haría falta, `insert_dummy_peer`, lo reemplaza `PeerInfo::new`.
  - **Hallazgos y decisiones del usuario:**
    - A: el armado de SR y RR está inline en `rtcp_sender_thread` y usa
      `now_ntp()` (`SystemTime`). Decisión **A2**: extraer
      `rtcp_reports(peer, local_ssrc, local, now, ntp)` pura; el hilo la
      llama con `now_ntp()`.
    - B: 10 % justo da `fraction_lost` 25 → 9,77 % → "Regular" (R3 y
      1.13). Decisión **B1**: simular 12,5 % (1 de cada 8, `fraction_lost`
      32). El redondeo se documenta.
    - C: `calidad.yml` corre `cargo llvm-cov --lib` y
      `cargo valgrind test --lib`, que no incluyen `tests/`. Decisión
      **C1**: test de unidad de `rtcp_reports` en la lib. `calidad.yml` no
      se toca.
    - Paso por bytes con `RrPacket`/`SrPacket::to_bytes`/`from_bytes`, que
      no piden `Logger` (`RtcpPacket::from_bytes` sí, y escribe en
      `logs/`).
    - Test: `update_remote_rtcp_stats` recibe un `Instant`; el test lo
      calcula como `stats.first_arrival + offset`, sin `Instant::now` en
      el código del test (regla 4).
    - Documentación: sección en el README, `docs/calidad_llamada.md` nuevo
      y un párrafo en `docs/Interfaz_UI.md`. Criterios 4.1 a 4.3 en
      `docs/feature/test_aceptacion_calidad.md`.
- Intervenciones: el usuario eligió A2 + C1, B1 y el paso por bytes, y
  pidió no tocar `calidad.yml`.
- Commit / PR: pendiente.

### 2026-10-29 · Paso 9 · Hito 4, proponer: change call-quality-integration
- Pedido: crear el change `call-quality-integration` con proposal, specs,
  design y tasks, con las decisiones del explore.
- Prompt o spec: el segundo prompt de la entrada anterior (el de las
  decisiones), que termina con `/opsx:propose call-quality-integration` y
  su alcance. Spec: `openspec/changes/call-quality-integration/`, tal como
  quedó en esta etapa:
  - `proposal.md`: refactor de `rtcp_sender_thread` con una función pura
    `rtcp_reports(peer, local_ssrc, local, now, ntp)`, el test de
    integración `tests/calidad_integracion.rs`, los criterios 4.1 a 4.3 y
    la documentación. Capacidades modificadas: `call-quality` y
    `rtcp-statistics`.
  - `specs/call-quality/spec.md`: ADDED "Calidad de punta a punta entre dos
    clientes" con los escenarios `calidad_4_1_red_limpia_llega_a_buena`,
    `calidad_4_2_perdida_simulada_lleva_a_mala` y
    `calidad_4_3_reportes_cortados_sin_datos_a_los_5_s`.
  - `specs/rtcp-statistics/spec.md`: MODIFIED "Envío periódico de RR y SR",
    con la frase "El armado SHALL recibir el tiempo desde el inicio de la
    llamada y el NTP del SR como parámetros".
  - `design.md`: D1 (`rtcp_reports`; el hilo clonaba `LocalRtcpStats`
    antes de tomar `peer_state`), D2 (fase roja con un stub), D3 (arnés con
    reloj simulado en pasos de 5 ms y cola de paquetes), D4 (pérdida de
    12,5 %), D5 (qué afirma cada test) y D6 (documentación).
  - `tasks.md`: 15 tasks en 4 grupos (fase roja, implementación,
    documentación y verificación). La prueba manual quedó como bullets de
    "Workflow follow-up", sin checkbox.
- Resultado:
  - `openspec new change call-quality-integration` creó el change, y
    `openspec validate call-quality-integration --strict` →
    `Change 'call-quality-integration' is valid`.
  - Decisiones de Claude en esta etapa, informadas al usuario:
    - Stub de la función en la fase roja (D2): con el refactor primero, los
      tres tests pasarían de entrada, porque lo demás ya existe de los
      Hitos 1 a 3.
    - Ningún escenario nuevo para la función pura: necesitaría un test
      `calidad_` por un criterio no pedido.
    - Solo video en el test de integración.
    - `cargo valgrind test --test calidad_integracion` en local (task 4.3),
      porque CI corre valgrind con `--lib`.
  - Inicio del hito: el de la entrada del explore (20:21:47). Esta etapa
    usó la sesión `3fc8772d`.
- Intervenciones: ninguna en esta etapa. Las correcciones llegaron en la
  revisión (entrada siguiente).
- Commit / PR: `docs: propuesta call-quality-integration` (con el change
  ya revisado).

### 2026-10-29 · Paso 9 · Hito 4, revisar: revisión del change y /opsx:update
- Pedido: revisar el change contra `CLAUDE.md`, `docs/feature/` y las specs
  actuales sin corregir, y después aplicar las correcciones con
  `/opsx:update`.
- Prompt o spec: tres prompts, en orden.
  ```
  Revisá el change call-quality-integration contra CLAUDE.md, docs/feature/ y las specs actuales. Listá sin corregir:
  1. Puntos del Hito 4 de test_aceptacion_calidad.md (4.1 a 4.3 y la prueba manual con W1, S3 y la vuelta a la lista de usuarios) que no queden cubiertos por un test o por la prueba manual.
  2. Tests que usen red, hilos, Instant::now o tiempo real.
  3. Cambios de comportamiento escondidos en el refactor de rtcp_sender_thread: ¿salen los mismos paquetes, en el mismo orden y con el mismo contenido? ¿calidad_2_8 lo verifica?
  4. D1: comparado con el código actual, ¿cambia el orden en que se toman los locks? ¿Puede el clon de LocalRtcpStats mandar datos más viejos que antes? ¿Hay riesgo de deadlock nuevo?
  5. Tareas que toquen src/server/, el formato de RTCP en el cable o calidad.yml.
  6. Que el requisito MODIFIED "Envío periódico de RR y SR" describa comportamiento y no detalles de implementación, y que todos los requisitos del delta queden por debajo de 500 caracteres.
  7. Que la limitación "solo video en la integración" y el redondeo del 10 % estén en las tareas de documentación.
  ```
  ```
  /opsx:update call-quality-integration
  Aplicá estas correcciones de la revisión:

  1. D1: mantené el orden actual del hilo. Primero peer_state (reception reports y RR) y se suelta. Después local_stats, con el clon y now_ntp() en el mismo momento, para que el NTP y los contadores del SR correspondan al mismo instante (RFC 3550). Nunca dos locks a la vez. Si rtcp_reports no lo permite con una sola firma, separala en dos funciones puras (una para el RR y otra para el SR) y actualizá D1, las tasks y los tests de soporte.
  2. Tests de soporte del refactor: uno con entradas fijas que compare todos los campos del RR y del SR (packet_count, octet_count, rtp_timestamp, versión, padding, length, report_count y cada bloque) o sus bytes contra un paquete esperado armado a mano como lo arma hoy el hilo. Otro que verifique el orden eventos → RR → SR. El filtro is_active queda en el hilo y se revisa en el diff.
  3. calidad_4_1: además del nivel a los 5 s, que verifique que llega a "Buena" antes de t = 5 s.
  4. calidad_4_2: que verifique la fila "Envío video" de alice y la fila "Recepción video" de bob, no solo el nivel combinado. Y que al volver la red limpia vuelva a "Buena" al tercer reporte. Ajustá el criterio 4.2 en test_aceptacion_calidad.md y su scenario.
  5. Prueba manual: un grupo de tasks con checkbox para cada perfil de red (clean, 4g-bad, extreme, clean), cerrar un cliente sin colgar, nueva llamada, W1, S3 y la vuelta a la lista de usuarios. Que el verify las controle antes del archive.
  6. Agregá una task que cambie "Hitos 1 a 3" por "Hitos 1 a 4" en los Criterios globales de test_aceptacion_calidad.md.
  7. Sacá el MODIFIED de "Envío periódico de RR y SR": el comportamiento no cambia.
  8. Sumá "solo video en la integración: los slots de audio quedan en Sin datos" a la task 3.2 y a D6.
  9. El comentario del arnés no tiene que contener el texto Instant::now(), para que el grep de la 1.4 no lo marque.

  Después corré openspec validate call-quality-integration --strict, contá los caracteres de cada requisito del delta (todos por debajo de 500) y decime la cuenta esperada de tests al terminar.
  ```
  ```
  Registrá en la bitácora las etapas proponer y revisar con los hallazgos de la revisión y cómo se resolvió cada uno (D1 separado en rtcp_rr / rtcp_sr / rtcp_outputs para mantener el orden de locks y la correspondencia NTP/contadores del SR; MODIFIED eliminado; 4.1 y 4.2 reforzados; prueba manual como tasks con checkbox).

  Restaurá test_credentials.csv si aparece modificado y commiteá en dos partes:
  1. git add openspec && git commit -m "docs: propuesta call-quality-integration"
  2. git add docs/experimento && git commit -m "docs: bitácora explore, propuesta y revisión del hito 4"
  Mostrame git log --oneline -3 y git status.
  ```
  Spec: `openspec/changes/call-quality-integration/` después del
  `/opsx:update`.
- Resultado:
  - **Hallazgos de la revisión y cómo se resolvió cada uno:**

    | # | Hallazgo | Resolución |
    |---|---|---|
    | 1 | 4.2 comparaba solo el nivel combinado, no la fila de cada sentido | El escenario y D5 miran la fila "Envío video" de alice y la fila "Recepción video" de bob (`view().rows`), y suman la vuelta a "Buena" al tercer reporte "Buena" seguido con la red limpia. La task 1.3 escribe así el criterio 4.2 |
    | 1 | La prueba manual estaba en "Workflow follow-up", sin checkbox: `/opsx:verify` no la controlaba | Grupo 5 de tasks (5.1 a 5.9): `clean`, `4g-bad`, `extreme`, vuelta a `clean`, cliente cerrado sin colgar, llamada nueva, W1, S3 y vuelta a la lista de usuarios. El follow-up exige el verify antes del archive con el grupo 5 tildado |
    | 1 | "Buena en menos de 5 s" solo en la prueba manual | 4.1 afirma que los dos llegan a "Buena" antes de t = 5 s (`primera_buena`) y siguen a los 5 s |
    | 1 | La recuperación con histéresis no tenía test de integración | Cubierta por 4.2 (ver arriba) |
    | 1 | Los Criterios globales decían "Hitos 1 a 3" | Task 3.5: pasa a "Hitos 1 a 4" |
    | 2 | Ningún test usa red, hilos ni tiempo real; `PeerInfo::new` y `RemoteRtcpStats::new` usan el reloj dentro de la lib. El comentario del arnés podía copiar la llamada al reloj y hacer saltar el grep | D3 y la task 1.4: el comentario no copia la llamada, y el grep cubre los comentarios |
    | 3 | `calidad_2_8` serializa paquetes escritos a mano y no ejercita el armado del hilo; los tests de soporte no comparaban `packet_count`, `octet_count`, `rtp_timestamp`, la cabecera ni los bloques; el orden eventos → RR → SR quedaba en el hilo | Task 2.1: `rtcp_rr_y_rtcp_sr_arman_los_paquetes_del_hilo` compara campo por campo y en bytes con paquetes armados a mano como hoy, y `rtcp_outputs_ordena_eventos_rr_y_sr` fija el orden. `is_active` y el `continue` sin peers se revisan en el diff (task 2.2) |
    | 4 | D1 invertía el orden de los locks (`local_stats` antes que `peer_state`) y el SR podía salir con contadores anteriores a su NTP (RFC 3550). Sin riesgo de deadlock nuevo: `rtp_sender_thread` toma solo `local_stats` | **D1 separado en `rtcp_rr` / `rtcp_sr` / `rtcp_outputs`**: `rtcp_rr` con el lock de `peer_state`; después `rtcp_sr` con el lock de `local_stats` y `now_ntp()` en el mismo momento, como hoy. Mismo orden de locks, nunca dos a la vez, y el NTP y los contadores del SR corresponden al mismo instante. `rtcp_outputs` (decisión de Claude) existe para poder testear el orden |
    | 5 | Ninguna task toca `src/server/`, el formato en el cable ni `calidad.yml` | Sin cambios |
    | 6 | El MODIFIED "Envío periódico de RR y SR" describía una firma, no un comportamiento, y tenía 569 caracteres (el del spec principal tiene 429): `--strict` no lo mide en MODIFIED, pero después del archive `openspec validate --specs --strict` habría fallado | **MODIFIED eliminado**: se borró `specs/rtcp-statistics/spec.md`. El proposal dice que `rtcp-statistics` no cambia |
    | 7 | La limitación "solo video en la integración" estaba solo en Non-Goals | Agregada a D6 y a la task 3.2, junto al redondeo del 10 % y la limitación de loopback |

  - Una corrección de Claude al aplicar el update: la task 2.1 decía
    `cargo test rtcp_rr_ rtcp_sr_ rtcp_outputs_`, que `cargo` no acepta
    (un solo filtro antes de `--`); quedó
    `cargo test --lib -- rtcp_rr_ rtcp_sr_ rtcp_outputs_`.
  - `openspec validate call-quality-integration --strict` →
    `Change 'call-quality-integration' is valid`. Un solo requisito en el
    delta: "Calidad de punta a punta entre dos clientes", 396 caracteres.
  - `tasks.md`: 25 tasks en 5 grupos (fase roja, implementación,
    documentación, verificación y prueba manual).
  - Tests esperados al terminar: 165 en la lib (160 + 5 de soporte de la
    task 2.1) y 3 en `tests/calidad_integracion.rs`, 168 en total;
    `cargo test calidad_ -- --list` → 37 nombres (14 + 9 + 11 + 3).
- Intervenciones: el usuario pidió la revisión, fijó cada corrección
  (orden de locks y correspondencia NTP/contadores, tests de soporte del
  refactor, 4.1 y 4.2 reforzados, prueba manual con checkbox, "Hitos 1 a
  4", sacar el MODIFIED, "solo video" en la documentación y el comentario
  del arnés) y el reparto en dos commits.
- Commit / PR: `docs: propuesta call-quality-integration` (el change) y
  `docs: bitácora explore, propuesta y revisión del hito 4` (esta entrada,
  la de proponer y la del explore). En `feat/calidad-h4-integracion`, sin
  push.

### 2026-10-29 · Paso 9 · Hito 4, tests en rojo (tasks 1.1 a 1.5)
- Pedido: hacer solo el grupo 1 del change (fase roja): los stubs de
  `rtcp_rr`, `rtcp_sr` y `rtcp_outputs`, `tests/calidad_integracion.rs`
  con `calidad_4_1` a `calidad_4_3`, los criterios 4.1 a 4.3 en
  `test_aceptacion_calidad.md` y el grep de la task 1.4, con los 160 tests
  de la lib en verde.
- Prompt o spec: dos prompts, en orden.
  ```
  /opsx:apply call-quality-integration
  Hacé solo el grupo 1 (fase roja): los stubs de rtcp_rr, rtcp_sr y rtcp_outputs que devuelven vectores vacíos, tests/calidad_integracion.rs con calidad_4_1 a calidad_4_3, el criterio 4.1 a 4.3 en test_aceptacion_calidad.md (task 1.3) y el grep de la 1.4. Los 160 tests de la lib tienen que seguir en verde. Corré cargo test --test calidad_integracion y mostrame cuáles fallan y por qué. Después pará.
  ```
  ```
  Registrá en la bitácora la etapa tests en rojo (los 3 fallos, por qué fallan y los tres ajustes que hiciste). Restaurá test_credentials.csv si hace falta y commiteá:
  git add src tests openspec docs && git commit -m "test: tests de integración del hito 4 (en rojo)"
  Mostrame git log --oneline -3.
  ```
  Spec: `openspec/changes/call-quality-integration/` (tasks 1.1 a 1.5,
  design.md D2, D3 y D5).
- Resultado:
  - **1.1**: `.claude/fase-roja` creado. `git check-ignore -v` →
    `.gitignore:27:.claude/fase-roja`. Queda hasta la task 2.3.
  - **1.2**: en `src/client/thread.rs`, después de `reception_report`, los
    stubs `rtcp_rr` (`(Vec::new(), None, Vec::new())`), `rtcp_sr` (`None`),
    el enum `RtcpOutput { Event, Packet }` y `rtcp_outputs`
    (`Vec::new()`), con los parámetros con `_`. `rtcp_sender_thread` sin
    cambios. `cargo test --lib` → `160 passed; 0 failed`.
  - **1.3**: en el Hito 4 de `docs/feature/test_aceptacion_calidad.md`, un
    Background (alice y bob en memoria, solo video, SSRC 1111 y 2222, RTP
    cada 20 ms, reportes cada 1 s por bytes, retardo de 25 ms, reloj
    simulado en pasos de 5 ms, umbrales de producción), la tabla de 4.1 a
    4.3 (cada criterio nombra su test; `grep -c "calidad_4_[123]_"` → 3),
    una nota sobre el 12,5 % en vez del 10 % y el título "**Prueba manual**"
    antes de la lista existente, que no cambió.
  - **1.4**: `tests/calidad_integracion.rs`, el primer archivo de `tests/`.
    Arnés de D3: `Lado` (mapa de peers, `LocalRtcpStats`, `QualityPanel`,
    canal propio, `primera_buena`, `ultimo_evento`, la última muestra de
    envío y las muestras por fila con `classify`), `Red` (retardo,
    descarte 1 de n, corte), la cola de paquetes en vuelo, `ntp`/`compacto`
    y `Llamada::avanzar_hasta` en pasos de 5 ms. Los reportes se arman con
    `rtcp_rr`, `rtcp_sr` y `rtcp_outputs`, viajan como bytes y se parsean
    con `SrPacket::from_bytes` / `RrPacket::from_bytes`; los eventos llegan
    al panel por `drain_engine_events`. Grep de la regla 4 sobre el archivo
    (comentarios incluidos) → sin coincidencias.
  - **1.5**: salida en
    `docs/experimento/salidas/paso-9-hito4-fase-roja.txt`.
    - `cargo test --test calidad_integracion -- --list` → 3 tests.
    - `cargo test --test calidad_integracion` →
      `test result: FAILED. 0 passed; 3 failed` (exit 101). Los tres fallan
      en su aserción de nivel, ninguno por un panic del arnés:

      | Test | Aserción | Obtenido | Esperado |
      |---|---|---|---|
      | `calidad_4_1_red_limpia_llega_a_buena` | `alice.panel.level(5 s)` ("alice a los 5 s") | `SinDatos` | `Buena` |
      | `calidad_4_2_perdida_simulada_lleva_a_mala` | fila "Envío video" de alice a los 5 s | `"Sin datos"` | `"Mala"` |
      | `calidad_4_3_reportes_cortados_sin_datos_a_los_5_s` | condición previa `alice.panel.level(3 s)`, antes del corte | `SinDatos` | `Buena` |

    - **Por qué fallan**: con los stubs, `rtcp_rr`, `rtcp_sr` y
      `rtcp_outputs` no devuelven nada, así que ningún lado manda SR ni RR
      ni emite eventos de recepción, y los paneles se quedan en "Sin
      datos". El RTP sí viaja y llena `remote_stats`, pero el nivel solo
      cambia con los reportes.
    - `cargo test -- --skip calidad_4_` → lib `160 passed; 0 failed`;
      `calidad_integracion` `3 filtered out`.
  - `cargo fmt --all -- --check` → exit 0. `cargo clippy --all-targets` →
    solo los 2 avisos de la línea base (`for_kv_map`, `unnecessary_sort_by`).
  - **Ajustes hechos en la etapa:**
    1. `RtcpOutput` quedó sin `#[derive(Debug)]`: el primer
       `cargo test --lib` falló con
       ``error[E0277]: `rtc_engine::EngineEvent` doesn't implement `std::fmt::Debug` ``,
       y agregarlo exigía tocar `rtc_engine.rs`, que no está en el plan.
    2. Un comentario del arnés decía "se parsea sin `Logger`" y el grep de
       la task 1.4 lo marcaba (línea 329); se reescribió sin esa palabra.
    3. `cargo clippy --all-targets` dio 3 avisos nuevos en el test
       (`manual implementation of .is_multiple_of()` ×2 y
       ``using `clone` on type `QualitySample` which implements the `Copy` trait``):
       se pasó a `is_multiple_of` y se quitó el `.clone()`. Después, solo
       los 2 de la línea base.
  - `test_credentials.csv` apareció modificado por los tests y se restauró
    con `git checkout`.
- Intervenciones: ninguna. El usuario acotó la etapa al grupo 1.
- Commit / PR: `test: tests de integración del hito 4 (en rojo)` (este
  commit, en `feat/calidad-h4-integracion`; sin push).

### 2026-10-29 · Paso 9 · Hito 4, implementar (tasks 2.1 a 2.3)
- Pedido: implementar `rtcp_rr`, `rtcp_sr` y `rtcp_outputs`, hacer que
  `rtcp_sender_thread` las use respetando D1, escribir los 5 tests de
  soporte de la 2.1 y borrar `.claude/fase-roja` cuando pasen los 3
  `calidad_4_` y los 165 de la lib.
- Prompt o spec: dos prompts, en orden.
  ```
  Seguí con /opsx:apply call-quality-integration, grupo 2 (implementación):
  - Implementá rtcp_rr, rtcp_sr y rtcp_outputs, y hacé que rtcp_sender_thread las use respetando D1: primero peer_state y se suelta; después local_stats con el clon y now_ntp() juntos; nunca dos locks a la vez.
  - Escribí los 5 tests de soporte de la 2.1, incluido el que compara campo por campo y en bytes contra los paquetes armados a mano y el que fija el orden eventos → RR → SR.
  - Después de cada task corré cargo test --test calidad_integracion y cargo test, y tildalas en tasks.md.
  - Cuando pasen los 3 calidad_4_ y los 165 de la lib: rm .claude/fase-roja (task 2.3).
  - En la 2.2, mostrame el diff de rtcp_sender_thread y confirmá que no cambian el orden de los locks, el filtro is_active ni el continue.
  - calidad_2_8 y los tests de rtcp/ tienen que pasar sin modificarlos.
  Después pará y mostrame el resultado.
  ```
  ```
  1. Confirmá que borraste .claude/fase-roja (task 2.3). Si sigue, borralo: ya pasan los 3 calidad_4_ y los 165 de la lib.
  2. Registrá en la bitácora la etapa implementar: el diff de rtcp_sender_thread y lo que confirmaste (locks, NTP con contadores, is_active, orden de envío), now_ntp() por peer, el comentario corregido, el aviso de clippy y que los calidad_4_ pasaron en la 2.1 porque prueban las funciones puras.
  3. Restaurá test_credentials.csv y commiteá: git add src openspec docs && git commit -m "feat: armado puro de RTCP y tests de integración (hito 4)"
  4. Seguí con el grupo 3 (documentación):
     - README: sección "Indicador de calidad de la llamada" (estados, colores, umbrales, detalle al hacer clic, claves quality_* de client.config con sus valores por defecto, cómo probarlo).
     - docs/calidad_llamada.md: de dónde sale cada métrica, sentidos, histéresis, "Sin datos", redondeo del 10 % (25 → 9,77 % → "Regular"), limitación de loopback, solo video en la integración y diagrama del flujo.
     - docs/Interfaz_UI.md: el párrafo del indicador.
     - 3.5: "Hitos 1 a 4" en los Criterios globales.
     Tildá las tasks, commiteá "docs: documentación del indicador de calidad (hito 4)" y mostrame git log --oneline -4.
  ```
  Spec: `openspec/changes/call-quality-integration/` (tasks 2.1 a 2.3,
  design.md D1).
- Resultado:
  - **2.1**: `rtcp_rr` llama `reception_report` y arma el `RtcpPacket::Rr`
    si hay bloques; `rtcp_sr` arma el `RtcpPacket::Sr` si
    `packets_sent > 0`; `rtcp_outputs` devuelve los eventos, después el RR
    y después el SR. Los campos son los que armaba el hilo (`version` 2,
    `padding` false, `length` 0, `report_count` = bloques). Tests de
    soporte en `thread.rs` (`cargo test --lib -- rtcp_rr_ rtcp_sr_ rtcp_outputs_`
    → `5 passed; 0 failed`):
    - `rtcp_rr_y_rtcp_sr_arman_los_paquetes_del_hilo`: bob con 100
      esperados y 90 recibidos, SR recibido a los 10 s y armado a los
      11,5 s; compara cabecera, `ssrc`, `ntp_timestamp`, `rtp_timestamp`,
      `packet_count`, `octet_count` y cada campo del bloque
      (`fraction_lost` 25, `dlsr` 98 304) con un `RrPacket` y un `SrPacket`
      escritos a mano como los armaba el hilo, y además los bytes de
      `to_bytes()`.
    - `rtcp_sr_solo_envio_arma_sr_con_report_count_0`,
      `rtcp_sr_sin_envio_no_arma_sr` y
      `rtcp_rr_devuelve_los_eventos_de_recepcion`.
    - `rtcp_outputs_ordena_eventos_rr_y_sr`: con RR,
      `Event, Event, Packet(Rr), Packet(Sr)`; sin RR, `Event, Packet(Sr)`.
  - **Los `calidad_4_` pasaron en la 2.1, antes de tocar el hilo**:
    `cargo test --test calidad_integracion` → `3 passed; 0 failed` con
    solo la 2.1 hecha. El arnés llama a las funciones puras directamente,
    así que los tests de integración prueban esas funciones y no el hilo.
    El hilo lo cubren los tests de soporte (contenido y orden) y la
    revisión del diff.
  - **2.2**: diff de `rtcp_sender_thread` (resumido en el bucle del final):
    ```diff
    -        let reports: Vec<(SocketAddr, Vec<ReceptionReportBlock>, Vec<EngineEvent>)> = {
    +        // El RR no depende de las estadísticas locales: se arma con el lock de `peer_state`.
    +        let reports: Vec<_> = {
                 let mut state = secure_lock(&peer_state);
                 state.peers.values_mut()
                     .filter(|p| p.is_active)
                     .map(|peer| {
    -                    let (blocks, events) = reception_report(peer, now);
    -                    (peer.remote_addr, blocks, events)
    +                    let (blocks, rr, events) = rtcp_rr(peer, local_ssrc, now);
    +                    (peer.remote_addr, blocks, rr, events)
                     })
                     .collect()
             };
             if reports.is_empty() { continue; }
    +        // El SR toma los contadores y el NTP con el mismo lock, en el mismo instante (RFC 3550).
             let stats = secure_lock(&local_stats);
    -        for (remote_addr, report_blocks, events) in reports {
    -            ... eventos; RrPacket { .. } si hay bloques; SrPacket { ntp_timestamp: now_ntp(), .. } si packets_sent > 0
    +        for (remote_addr, blocks, rr, events) in reports {
    +            let sr = rtcp_sr(local_ssrc, blocks, &stats, now_ntp());
    +            // Los eventos, después el RR y después el SR.
    +            for output in rtcp_outputs(events, rr, sr) {
    +                match output {
    +                    RtcpOutput::Event(event) => { let _ = event_tx.send(event); }
    +                    RtcpOutput::Packet(packet) => { let _ = sender_tx.send((remote_addr, NetworkPacket::Rtcp(packet))); }
    +                }
    +            }
             }
    ```
    Lo que se confirmó con el diff:
    - **Locks**: el orden es el de antes, `peer_state` (se suelta al
      cerrar el bloque `let reports = { … }`) y después `local_stats`.
      Nunca hay dos tomados a la vez.
    - **NTP con contadores**: `rtcp_sr` lee `stats` y `now_ntp()` con el
      lock de `local_stats` tomado, como antes: el NTP y los contadores del
      SR son del mismo instante.
    - **`is_active` y `continue`**: las mismas líneas, sin cambios.
    - **Orden de envío** por peer: eventos, RR y SR, como antes, y con el
      lock de `local_stats` tomado durante los envíos, como antes.
    - **`now_ntp()` por peer**: se sigue llamando una vez por peer, pero
      ahora también cuando no se envía SR (antes, solo dentro del
      `if packets_sent > 0`). Es una lectura del reloj sin efectos.
    - **Comentario corregido**: el comentario viejo "Los eventos salen
      después de soltar el lock, como en rtcp_handler_thread" no era
      cierto (salían con `local_stats` tomado). Se reemplazó por el que
      describe el orden.
    - `cargo build` → `Finished`, sin avisos.
      `calidad_2_8_rr_y_sr_con_bytes_de_la_linea_base` → ok y
      `cargo test --lib -- calidad_2_8 client::rtcp` → `12 passed`, sin
      editarlos. `git diff --stat -- src/client/rtcp/` vacío.
  - **Aviso de clippy**: con la 2.2, `cargo clippy --all-targets` dio uno
    nuevo, `unnecessary closure used with bool::then`
    (`unnecessary_lazy_evaluations`) en `rtcp_sr`, que usaba
    `(local.packets_sent > 0).then(|| …)`. Se pasó a un `if` con
    `return None`, sin `#[allow]`. Después, solo los 2 avisos de la línea
    base. `cargo fmt --all -- --check` → exit 0.
  - **2.3**: `.claude/fase-roja` borrado (`ls` → "No existe el archivo o
    el directorio"). `cargo test` → lib `165 passed; 0 failed`,
    `calidad_integracion` `3 passed; 0 failed`.
  - `test_credentials.csv` apareció modificado por los tests y se restauró
    con `git checkout`.
  - Progreso del change: 8 de 25 tasks.
- Intervenciones: ninguna. El usuario acotó la etapa al grupo 2 y pidió
  ver el diff del hilo.
- Commit / PR: `feat: armado puro de RTCP y tests de integración (hito 4)`
  (este commit, en `feat/calidad-h4-integracion`; sin push).

### 2026-10-29 · Paso 9 · Hito 4, documentación (tasks 3.1 a 3.5)
- Pedido: el punto 4 del segundo prompt de la entrada anterior: sección
  del README, `docs/calidad_llamada.md`, el párrafo de
  `docs/Interfaz_UI.md` y "Hitos 1 a 4" en los Criterios globales, con las
  tasks tildadas y el commit.
- Prompt o spec: el segundo prompt de la entrada anterior (punto 4). Esta
  entrada la disparó un mensaje en el que el usuario pegó, sin instrucción
  adicional, el resumen que Claude había dado de la etapa; Claude lo tomó
  como pedido de resolver el primer pendiente de ese resumen (esta
  entrada). Ese mensaje, textual:
  ```
  El único renglón que cambió es "Hitos 1 a 3", que pasa a "Hitos 1 a 4"; lo demás son agregados. Tildo las tasks 3.1 a 3.5 y commiteo.

    Ran 1 shell command

  Hice los cuatro puntos: el grupo 3 quedó completo, con 13 de 25 tasks tildadas, en dos commits y sin push.

  1277275 docs: documentación del indicador de calidad (hito 4)
  31e42db feat: armado puro de RTCP y tests de integración (hito 4)
  f8092cd test: tests de integración del hito 4 (en rojo)
  84bf0f8 docs: bitácora explore, propuesta y revisión del hito 4

  1. .claude/fase-roja. Ya estaba borrado desde la task 2.3; lo confirmé con ls.

  2. Bitácora. Agregué la entrada Paso 9 · Hito 4, implementar (tasks 2.1 a 2.3), con los dos prompts textuales y todo lo que pediste:
  - El diff de rtcp_sender_thread y lo que confirmé: los locks, el NTP leído junto con los contadores, el filtro is_active, el continue y el orden de envío.
  - Que now_ntp() ahora se llama una vez por cada peer.
  - El comentario corregido.
  - El aviso unnecessary_lazy_evaluations, que resolví con un if en lugar de #[allow].
  - Que los calidad_4_ pasaron ya en la 2.1, porque prueban las funciones puras y no el hilo.

  3. Commit 31e42db. test_credentials.csv no tenía cambios.

  4. Documentación (commit 1277275):
  - 3.1, README. Sección "Indicador de calidad de la llamada": tabla de estados con colores y umbrales, la combinación como el peor nivel, la histéresis, el detalle al hacer clic, una tabla con las 8 claves quality_* y su valor por defecto, qué pasa si una clave es inválida y cómo probarlo. Corrí cargo test calidad_ tal como está escrito: 34 tests en la lib y 3 de integración.
  - 3.2, docs/calidad_llamada.md (nuevo). Tiene:
    - el diagrama del flujo;
    - los sentidos de envío y recepción, y por qué el RTT solo existe en el de envío;
    - de dónde sale cada métrica;
    - el redondeo del 10 % (25 → 9,77 % → "Regular");
    - la histéresis y "Sin datos";
    - las limitaciones: loopback, integración solo con video, el test prueba el armado puro y no el hilo, y el RTT depende del video;
    - una tabla de valores observados, en "pendiente" hasta la prueba manual.

    Comprobé con grep que cada función o archivo que menciona existe.
  - 3.3, docs/Interfaz_UI.md. Agregué la subsección "Indicador de calidad" dentro de video_screen.rs. El archivo no hablaba de la ventana de estadísticas crudas, así que no había nada que sacar.
  - 3.4. La prueba manual ya incluía S3 y la vuelta a la lista de usuarios. Agregué W1 como ítem propio y una nota de dónde viene cada uno. Los ítems que ya estaban no cambiaron.
  - 3.5. "Hitos 1 a 3" pasó a "Hitos 1 a 4". Según el diff, es la única línea del documento que se modificó.

  Una corrección mía en calidad_llamada.md. Mi primer borrador decía que sin cámara no sale el SR, y eso es falso: packets_sent también cuenta los paquetes de audio (thread.rs:224). Lo que pasa realmente es esto:
  - El SR viaja con el SSRC de video.
  - El par solo guarda el LSR si ya tiene estadísticas de ese SSRC (thread.rs:495).
  - Por eso, sin video, el RTT de envío queda sin dato, y las filas de audio siempre muestran "RTT —".

  Lo dejé corregido así.

  Pendiente: la entrada de la bitácora para esta etapa de documentación, que no está escrita. Después siguen el grupo 4 (verificación: reglas de CLAUDE.md, alcance, valgrind de la lib y de calidad_integracion, y validate) y el grupo 5, la prueba manual, que hacés vos.
  ```
  Spec: `openspec/changes/call-quality-integration/` (tasks 3.1 a 3.5,
  design.md D6).
- Resultado (commit `1277275`, 21:18:52; `git show --stat`: 5 archivos,
  148 inserciones y 6 borrados):
  - **3.1, `README.md`** (+42): sección "Indicador de calidad de la
    llamada", entre "Como usar" y "Como testear". Tabla de los 4 estados
    con color y condición; el peor de envío y recepción, video y audio; la
    histéresis; el detalle "Calidad de la llamada" al hacer clic; tabla de
    las 8 claves `quality_*` con su valor por defecto (los de
    `config/client.config` y las constantes `QUALITY_*`); qué pasa con una
    clave inválida (se loguea y se usan todos los valores por defecto,
    `from_config_or_default`); cómo probarlo (`cargo test calidad_` y los
    perfiles de `test_network.sh`, con su pérdida y delay leídos del
    script). Verificación: `cargo test calidad_` como está escrito → lib
    `34 passed`, `calidad_integracion` `3 passed`.
  - **3.2, `docs/calidad_llamada.md`** (nuevo, 91 líneas): diagrama ASCII
    del flujo; tabla de los dos sentidos (el RTT solo en envío); tabla de
    las métricas (pérdida por intervalo, jitter con el reloj de cada
    medio, RTT con LSR y DLSR) y la validación de la muestra; el redondeo
    del 10 % (`fraction_lost` 25 → 9,77 % → "Regular", "Mala" desde 26 =
    10,16 %); clasificación, histéresis, "Sin datos" y nivel de la llamada;
    limitaciones (loopback en los dos sentidos, integración solo con
    video, el test prueba el armado puro y no el hilo, el RTT depende del
    video); tabla de valores observados en "pendiente" hasta las tasks 5.1
    a 5.4. Verificación: `grep -rn "fn <nombre>\b" src` encuentra cada una
    de las 19 funciones citadas y `pub struct` cada uno de los 3 tipos;
    los archivos citados existen.
  - **Corrección de Claude en 3.2**: el primer borrador decía que sin
    cámara no sale el SR. Es falso: `rtp_sender_thread` suma a
    `packets_sent` también los paquetes de audio (`thread.rs:224`). Lo
    correcto: el SR sale con el SSRC de video y el par solo guarda su LSR
    si ya tiene estadísticas de ese SSRC (`thread.rs:495`), así que sin
    video el RTT de envío queda sin dato, y las filas de audio siempre
    muestran "RTT —". Quedó así en el documento.
  - **3.3, `docs/Interfaz_UI.md`** (+6): subsección "Indicador de calidad"
    en `video_screen.rs`. El archivo no mencionaba la ventana de
    estadísticas crudas; `grep -i "estadísticas"` solo encuentra el
    párrafo nuevo, que la menciona como reemplazada.
  - **3.4, `docs/feature/test_aceptacion_calidad.md`**: la prueba manual
    ya tenía S3 (el detalle y los controles) y la vuelta a la lista de
    usuarios; se agregó W1 como ítem ("Cuando el par cuelga (llega su
    `BYE`), la llamada se cierra, se detiene la cámara y el estado dice
    'Peer … finalizó la llamada'") y una nota sobre el origen de W1, S3 y
    la vuelta a la lista.
  - **3.5**: "Todos los tests de los Hitos 1 a 3 pasan" → "… Hitos 1 a 4
    …". `git diff` del archivo: esa es la única línea borrada.
  - Progreso del change: 13 de 25 tasks.
- Intervenciones: ninguna en la etapa. El usuario pidió la documentación
  en el mismo prompt que el registro de la implementación.
- Commit / PR: `1277275` (la documentación). Esta entrada: pendiente,
  sin commitear.

### 2026-10-29 · Paso 9 · Hito 4, prueba manual (tasks 5.1 a 5.9)
- Pedido: completar la tabla "Prueba manual (paso 9)", tildar las tasks
  5.1 a 5.9 que salieron como se esperaba (y anotar las que no), completar
  los valores observados y las limitaciones de `docs/calidad_llamada.md`
  y commitear.
- Prompt o spec: dos prompts, en orden. Entre los dos, Claude no encontró
  resultados de la prueba manual en la sesión ni en
  `docs/experimento/salidas/` y se los pidió al usuario, task por task.
  ```
  Usá la skill roomrtc-bitacora para completar la tabla "Prueba manual (paso 9)". Tildá las tasks 5.1 a 5.9 de las que salieron como se esperaba (y anotá las que no), completá la tabla de valores observados de docs/calidad_llamada.md y las limitaciones. Restaurá test_credentials.csv y commiteá "docs: prueba manual del hito 4".
  ```
  ```
  respecto a las preguntas de la tabla, indicar que todo ocurrió de la manera esperada. Respecto a si corrí los dos clientes en la misma maquina, es correcto
  ```
  Spec: `openspec/changes/call-quality-integration/` (grupo 5 de
  `tasks.md`, prueba manual de `docs/feature/test_aceptacion_calidad.md`).
- Resultado:
  - **Resultados, informados por el usuario**: las 9 tasks salieron como
    se esperaba, con dos clientes y el servidor en la misma máquina.
    Ninguna falló. Detalle en la tabla "Prueba manual (paso 9)".
  - **Evidencia de los logs** (`logs/`, que no está versionado), de dos
    llamadas entre las 21:37 y las 21:47 (00:37 a 00:47 UTC):
    - Primera llamada: `logs/4_client.txt` → `[RTCP] BYE recibido desde
      192.168.0.15:33608` y `[VideoScreen] Recibido BYE de 659712311`
      (00:40:12).
    - Segunda llamada: `logs/5_client.txt` → `[RTCP] Enviando Bye a:
      192.168.0.15:37859` (00:47:03); `logs/6_client.txt` →
      `[RTCP] BYE recibido`, `[VideoScreen] Recibido BYE de 2210347253` y
      `[THREAD] thread camara finalizado` (00:47:03 a 00:47:04). Respalda
      W1 (task 5.7). El nivel del indicador, los valores del detalle, el
      texto del estado y la vuelta a la lista no se loguean: para eso solo
      está lo informado por el usuario.
  - **Interfaz**: los clientes se conectaron por `192.168.0.15` (IP de la
    LAN), no por `127.0.0.1`. `ip route get 192.168.0.15` →
    `local 192.168.0.15 dev lo src 192.168.0.15`: el tráfico entre los dos
    clientes pasó por `lo`, así que `netem` sobre `lo`
    (`test_network.sh`, `INTERFACE="lo"`) se aplicó en los dos sentidos y
    a los dos clientes.
  - **Tasks 5.1 a 5.9 tildadas**: progreso del change 22 de 25 (quedan
    4.1 a 4.3). Salvedad: 5.2 y 5.3 piden anotar pérdida, jitter y RTT
    del detalle, y la tabla de 5.1 a 5.4 también, y esos valores no se
    registraron. Se tildaron porque el comportamiento fue el esperado,
    según el pedido del usuario. Los valores quedan como "no registrados"
    y `/opsx:verify` puede señalarlo.
  - **`docs/calidad_llamada.md`**: la tabla de valores observados tiene
    los niveles y "no registrado" en pérdida, jitter y RTT. La limitación
    de loopback suma que vale aunque los clientes usen la IP de la LAN
    (con la salida de `ip route get`) y que la prueba en una máquina no
    distingue envío de recepción. Queda para una prueba en dos máquinas.
  - `test_credentials.csv` apareció **borrado** (no modificado) después de
    la prueba manual y se restauró con `git checkout`. `credentials.csv`,
    creado por los clientes, está ignorado (`.gitignore:21`) y no se tocó.
- Intervenciones: el usuario informó los resultados de la prueba manual,
  que hizo a mano, y que los dos clientes corrían en la misma máquina.
  No informó los valores del detalle, cuál cliente era A y cuál B, ni si
  en la 5.5 cortó la red o mató el proceso.
- Commit / PR: `docs: prueba manual del hito 4` (este commit, con la
  entrada de documentación anterior; en `feat/calidad-h4-integracion`,
  sin push).

### 2026-10-29 · Paso 9 (aclaración) · Hito 4, prueba manual con valores (VirtualBox), investigación y limitaciones
- Pedido: cargar los valores de la prueba manual repetida en VirtualBox,
  investigar en solo lectura el jitter inflado, la "Sin datos" de
  Recepción video del cliente A y la cámara de A, y con las conclusiones
  confirmadas registrar resultados, tasks y limitaciones. Esta entrada
  corrige la entrada anterior ("Hito 4, prueba manual (tasks 5.1 a
  5.9)"), que daba 5.1 y 5.4 por cumplidas.
- Prompt o spec: tres prompts, en orden.
  ```
  Valores de la prueba manual repetida (VirtualBox; no se repite la prueba).

  4g-bad
  - Cliente A: Envío video Sin datos | Envío audio Mala, pérdida 5,5 %, jitter 4770 ms, RTT — | Recepción video Sin datos | Recepción audio Mala, 8,2 %, 5498 ms, RTT —
  - Cliente B: Envío video Mala, 0,0 %, 345 ms, RTT 375 ms | Envío audio Mala, 2,3 %, 3994 ms, RTT — | Recepción video Sin datos | Recepción audio Mala, 0,0 %, 3386 ms, RTT —
  extreme
  - A: Envío video Sin datos | Envío audio Mala, 18,4 %, 3273 ms, — | Recepción video Sin datos | Recepción audio Mala, 25,4 %, 4413 ms, —
  - B: Envío video Mala, 0,0 %, 345 ms, RTT 424 ms | Envío audio Mala, 16,8 %, 3775 ms, — | Recepción video Sin datos | Recepción audio Mala, 18,0 %, 4540 ms, —
  clean
  - A: Envío video Sin datos | Envío audio Mala, 0,0 %, 946 ms, — | Recepción video Sin datos | Recepción audio Mala, 0,0 %, 946 ms, —
  - B: Envío video Mala, 0,0 %, 345 ms, RTT 2 ms | Envío audio Mala, 0,0 %, 948 ms, — | Recepción video Sin datos | Recepción audio Mala, 0,0 %, 947 ms, —

  Hacé lo siguiente, sin repetir la prueba manual:

  1. Investigación (solo lectura, sin tocar código todavía):
     a. Jitter: explicá desde el código por qué con la red limpia el jitter da unos 345 ms en video y unos 946 ms en audio. Confirmá o descartá que sea el defecto de advance_timestamp (timestamps ~90 veces de más) y estimá cuánto aporta la VM.
     b. Recepción video de A en "Sin datos": B manda video y A lo reporta en su RR (B ve su Envío video con datos), pero el panel de A no muestra la recepción de video. Rastreá el camino del evento de recepción de video en la app real (video_threads.rs → remote_stats → reception_report → CallQuality → QualityPanel) y comparalo con el arnés. Decime si es un error de lo implementado en los hitos 2 a 4, o una consecuencia del entorno (por ejemplo, que A no tenga cámara).
     c. Confirmá que el cliente A no envía video porque no pudo abrir la cámara (hay una sola webcam en la VM).
     Mostrame las conclusiones antes de cambiar nada.

  2. Registro (después de que confirme las conclusiones):
     - Cargá los valores tal cual en la tabla "Prueba manual (paso 9)" y en docs/calidad_llamada.md, con la nota de que se midieron en VirtualBox.
     - Tasks del grupo 5: tildá las que se ejecutaron, cada una con su resultado real. Pasos 1 y 4 (clean → "Buena"): no cumplidos por el jitter inflado. Si el texto de las tasks pide que se cumplan, corregilo con /opsx:update para que pida ejecutar y registrar el resultado.
     - Limitaciones en docs/calidad_llamada.md:
       - jitter inflado por advance_timestamp, por lo que el indicador muestra "Mala" aun con la red limpia;
       - RTT mayor al esperado por la VM (375 ms contra unos 240 ms con 4g-bad);
       - una sola cámara para dos clientes en la misma VM;
       - RTT de audio siempre "—", por diseño.
       Corregí la frase del RTT con los valores medidos.
     - En la bitácora, una entrada "Cambio de plan: Hito 5 propuesto": corregir advance_timestamp (fuera del alcance de esta feature, porque cambia el RTP en el cable, R13), con la evidencia de esta prueba. No se implementa ahora.
     - Si 1b resulta ser un error de lo implementado, decímelo antes de decidir si se corrige en esta rama (con su test) o va también al Hito 5.

  3. Después: tildá 4.1, 4.2, corré valgrind (4.3), restaurá test_credentials.csv, commiteá "docs: prueba manual del hito 4 y limitaciones" y volvé a correr /opsx:verify call-quality-integration.
  ```
  ```
  1. Cámara OFF en B: no la apreté.
  2. De acuerdo: 1b no se corrige en esta rama. Va al Hito 5, junto con advance_timestamp, como "diagnosticar por qué el receptor deja de contar el RTP de video del par". Incluí la evidencia (bloque de video congelado en 0,0 % / 345 ms mientras el audio sí cambia, stop_camera en el log de B, frames negros que se siguen enviando) y la instrumentación propuesta (log por segundo de packets_received y highest_seq por SSRC remoto, o un test que reproduzca "Cámara OFF" del par).
  3. RTT: redactalo como propusiste. Es una sola muestra por perfil, y la diferencia se atribuye a la VM y al jitter de netem.

  Ahora seguí con el punto 2 (registro) y el 3 (tildar 4.1 y 4.2, valgrind 4.3, commit y /opsx:verify) del mensaje anterior. En la entrada "Cambio de plan: Hito 5 propuesto", dejá dos objetivos:
   a) corregir advance_timestamp (video ×90, audio ×48; cambia el RTP que viaja por la red, por eso queda fuera de esta feature);
   b) diagnosticar el congelamiento de la recepción de video.
  Para cada uno: la evidencia, el impacto en el indicador (con la red limpia muestra "Mala") y cómo se verificaría.
  ```
  Spec: `openspec/changes/call-quality-integration/` (grupo 5 de
  `tasks.md`, revisado con `/opsx:update`).
- Resultado:
  - **Investigación (1a, jitter)**: confirmado el defecto de
    `advance_timestamp`. `RtpSession::advance_timestamp(duration_ms)`
    (`src/client/packets/rtp.rs:222`) calcula
    `clock_rate × duration_ms / 1000`, pero recibe ticks:
    - Video: `advance_timestamp(cfg.rtp_timestamp_step())`
      (`video_threads.rs:206`), con `rtp_timestamp_step()` = 90 000 / 30 =
      3000 (`camera.rs:49`). Avanza 270 000 por frame en lugar de 3000
      (×90).
    - Audio: `advance_timestamp(FRAME_SAMPLES)` (`audio_threads.rs:222`,
      `FRAME_SAMPLES = 960`). Avanza 46 080 por paquete en lugar de 960
      (×48).
    - Con RFC 3550 A.8 (`packet.rs:172-184`), en audio `|D| ≈ 45 120` es
      constante y J tiende a unos **940 ms**; se midieron 946 a 948 ms con
      `clean`, así que la VM aporta unos **6 a 8 ms**. En video J vale
      unos `267 000 / k` (k = paquetes por frame); 345 ms son 31 050 ticks
      y corresponden a k ≈ 8,6. La parte de la VM no se puede separar.
  - **Investigación (1c, cámara)**: confirmado. `logs/5_client.txt`
    (cliente A), 00:42:06 UTC: `No se pudo abrir cámara Index(0) en
    fallback: OpenStreamError("Device or resource busy (os error 16)")`
    y `[CAMERA ERROR] no se pudo abrir ninguna camara`.
    `logs/6_client.txt` (cliente B): `Cámara Index(0) abierta con formato
    MJPEG` en el mismo segundo.
  - **Investigación (1b, Recepción video de A)**: no es un error de lo
    implementado en los Hitos 2 a 4, pero la causa no se identificó.
    - El bloque de video que A manda en sus RR está congelado: el Envío
      video de B da 0,0 % / 345 ms en `clean`, `4g-bad` y `extreme`,
      mientras su Envío audio da 2,3 % y 16,8 % de pérdida por la misma
      red. El RTT sí cambia (2, 375 y 424 ms) porque el LSR lo actualiza
      el SR de B.
    - Con `packets_received` sin cambios, `reception_report` no emite
      eventos de recepción (criterio 2.5) y la fila pasa a "Sin datos";
      el RR repite el bloque. Las funciones de los hitos y el panel hacen
      lo que dice la spec. El arnés no lo reproduce porque ahí cada
      paquete entregado suma.
    - El camino de la app (`video_threads.rs:243-256`) actualiza
      `remote_stats` antes del SRTP con cada paquete. A tiene un solo peer
      y ningún error de SRTP de video, y registró 88 `[JITTER] Decoder
      lleno, frame descartado` hasta las 00:47:03, así que siguió
      recibiendo video. En `6_client` aparece `[CAMERA] apagada`
      (`stop_camera`) a las 00:42:12, y con la cámara apagada el loop
      sigue mandando frames negros (`camera.rs:346-351`). El usuario
      informó que no apretó "Cámara OFF". El código no muestra por qué
      esos paquetes no suman.
    - El usuario decidió no corregirlo en esta rama: va al Hito 5 (entrada
      siguiente).
  - **Tasks del grupo 5** (`/opsx:update`): el encabezado y las tasks
    pedían que el resultado se cumpliera. Ahora piden ejecutar y registrar
    el resultado real, con lo esperado como referencia, y cada una lleva
    su "Resultado:". 5.1 y 5.4 quedan **no cumplidas** ("Mala" con
    `clean`, por el jitter). 5.2 y 5.3 se cumplen ("Mala"). 5.5 a 5.9 se
    cumplen según el informe anterior del usuario. Se agregó el contexto
    de la ejecución (VirtualBox, una webcam, A sin cámara) y los dos
    hallazgos para el Hito 5. `openspec validate call-quality-integration --strict`
    → valid.
  - **Tabla "Prueba manual (paso 9)"**: 3 filas nuevas (`4g-bad`,
    `extreme` y `clean`, repetidas en VirtualBox), con los valores tal
    cual. La de `clean` aclara que corrige las filas de `clean` y vuelta a
    `clean` de la entrada anterior. Las filas anteriores no se tocaron.
  - **`docs/calidad_llamada.md`**:
    - La tabla de valores observados ahora tiene los valores tal cual, por
      perfil, cliente y fila del detalle, con la nota de que se midieron
      en VirtualBox.
    - Limitaciones nuevas: jitter inflado por `advance_timestamp` ("Mala"
      con la red limpia), una sola cámara para dos clientes en la VM, RTT
      de audio siempre "—" por diseño, y el congelamiento de la recepción
      de video.
    - La frase del RTT ahora dice que se esperaban unos 240 y 400 ms y que
      se midieron 375 ms (`4g-bad`), 424 ms (`extreme`) y 2 ms (`clean`),
      con una sola muestra por perfil, y atribuye la diferencia a la VM y
      al jitter de `netem` (40 y 50 ms, distribución normal, en cada
      sentido).
- Intervenciones: el usuario aportó los valores medidos, confirmó que no
  apretó "Cámara OFF", decidió llevar 1b al Hito 5 y aprobó la redacción
  del RTT. La entrada anterior registraba 5.1 a 5.4 como cumplidas según
  un informe que resultó inexacto para `clean`; esta la corrige.
- Commit / PR: `docs: prueba manual del hito 4 y limitaciones` (este
  commit; en `feat/calidad-h4-integracion`, sin push).

### 2026-10-29 · Paso 9 (aclaración) · Cambio de plan: Hito 5 propuesto
- Pedido: proponer un Hito 5 con dos objetivos que surgieron de la prueba
  manual, con evidencia, impacto en el indicador y forma de verificarlos.
  No se implementa ahora.
- Prompt o spec: los dos prompts de la entrada anterior (punto 2 del
  primero y el segundo). Todavía no hay change de OpenSpec para el Hito 5.
- Resultado:
  - **Objetivo a: corregir `advance_timestamp`.**
    - Qué: `RtpSession::advance_timestamp(duration_ms)` recibe ticks en
      lugar de milisegundos, así que el timestamp RTP avanza ×90 en video
      (270 000 por frame en lugar de 3000) y ×48 en audio (46 080 por
      paquete en lugar de 960).
    - Por qué queda fuera de esta feature: cambia los timestamps del RTP
      que viaja por la red, y R13 y la regla 3 de `CLAUDE.md` prohíben
      tocar el formato en el cable. Necesita su propio change.
    - Evidencia: con `clean` en VirtualBox, el jitter fue de 946 a 948 ms
      en audio (lo predicho por el defecto: unos 940 ms) y de 345 ms en
      video. Con `4g-bad` y `extreme`, de 3273 a 5498 ms en audio. Cálculo
      en la entrada anterior (1a).
    - Impacto en el indicador: con la red limpia muestra **"Mala"**, porque
      el jitter de audio supera el umbral de "Mala" (100 ms). Nunca puede
      llegar a "Buena" mientras haya audio, y las tasks 5.1 y 5.4 quedan no
      cumplidas.
    - Cómo se verificaría:
      - Un test de unidad del avance por paquete o frame: 3000 en video a
        30 fps y 960 en audio.
      - Un test de integración que pase timestamps reales por
        `update_remote_rtcp_stats` con llegadas regulares y espere un
        jitter cercano a 0.
      - Repetir la task 5.1: con `clean`, el indicador llega a "Buena" en
        menos de 5 s y el jitter de audio queda en pocos ms.
      - Revisar el impacto en el jitter buffer y en la sincronización, que
        hoy funcionan con los timestamps inflados.
  - **Objetivo b: diagnosticar por qué el receptor deja de contar el RTP
    de video del par.**
    - Evidencia (prueba en VirtualBox, entrada anterior, 1b):
      - El bloque de video que el cliente A manda en sus RR quedó
        congelado en 0,0 % / 345 ms en `clean`, `4g-bad` y `extreme`,
        mientras el audio, por la misma red, reflejaba la pérdida (2,3 %,
        16,8 %).
      - En `logs/6_client.txt` (B) aparece `[CAMERA] apagada`
        (`stop_camera`) a las 00:42:12 UTC, 6 s después de abrir la cámara,
        sin que el usuario apretara "Cámara OFF".
      - Con la cámara apagada, el loop sigue mandando frames negros
        (`camera.rs:346-351`), y A siguió recibiendo video (88 `Decoder
        lleno` hasta las 00:47:03).
      - El código (`video_threads.rs:243-256`) suma cada paquete en
        `remote_stats` antes del SRTP; no se encontró por qué esos no
        sumaron.
    - Impacto en el indicador: la Recepción video del receptor queda en
      "Sin datos" y el Envío video del emisor muestra valores congelados
      (pérdida 0,0 % aunque haya pérdida). Con la red limpia el indicador
      ya muestra "Mala" por el objetivo a, y este defecto además oculta la
      pérdida de video.
    - Instrumentación propuesta: un log por segundo de `packets_received`
      y `highest_seq` por SSRC remoto, o un test que reproduzca "Cámara
      OFF" del par (frames negros) y verifique que `reception_report` sigue
      emitiendo eventos de Recepción video.
    - Cómo se verificaría: con la instrumentación, repetir la llamada en la
      VM y ver si los contadores de video del par avanzan después de
      `stop_camera`. Si la causa está en el código, un test que falle antes
      de la corrección y pase después, y la Recepción video del receptor
      con datos durante toda la llamada.
  - El Hito 4 se cierra con estos dos objetivos documentados como
    limitaciones en `docs/calidad_llamada.md`.
- Intervenciones: el usuario definió los dos objetivos, la evidencia y la
  instrumentación a incluir, y decidió que 1b no se corrige en esta rama.
- Commit / PR: `docs: prueba manual del hito 4 y limitaciones` (este
  commit).

### 2026-10-29 · Paso 9 · Hito 4, verificar (tasks 4.1 a 4.3)
- Pedido: tildar 4.1 y 4.2, correr valgrind (4.3), commitear y volver a
  correr `/opsx:verify call-quality-integration`.
- Prompt o spec: el punto 3 del primer prompt de la entrada "Hito 4,
  prueba manual con valores (VirtualBox), investigación y limitaciones".
- Resultado:
  - **4.1 y 4.2** (salida: `docs/experimento/salidas/paso-9-hito4-verificacion.txt`):
    - `cargo fmt --all -- --check` → exit 0.
    - `cargo clippy --all-targets` → solo `unnecessary_sort_by` y
      `for_kv_map` (los 2 de la línea base).
    - `cargo clippy --lib --bins -- -D clippy::unwrap_used -D clippy::expect_used`
      → exit 0.
    - `Result<_, String>` o `Box<dyn` nuevos desde `05315df`: ninguno.
    - `cargo test calidad_ -- --list` → 37 nombres, 0 fuera del patrón
      (14 `calidad_1_`, 9 `calidad_2_`, 11 `calidad_3_` y 3 `calidad_4_`).
    - `git diff --stat v0.1.0-baseline -- src/server/` → vacío.
      `git diff --stat 05315df HEAD -- src .github` → solo
      `src/client/thread.rs` (+287 / −47). `src/client/rtcp/` → vacío.
    - `cargo test` → lib `165 passed`, `calidad_integracion` `3 passed`.
  - **4.3** (salida: `docs/experimento/salidas/paso-9-hito4-valgrind.txt`):
    - `cargo valgrind test --lib` →
      `test result: ok. 165 passed; 0 failed; ... finished in 21.14s`,
      exit 0, sin reportes de errores ni de fugas.
    - `cargo valgrind test --test calidad_integracion` →
      `test result: ok. 3 passed; 0 failed; ... finished in 0.97s`, exit 0,
      sin reportes.
    - `openspec validate call-quality-integration --strict` → valid.
  - Progreso del change: **25 de 25** (`state: all_done`).
  - `test_credentials.csv` apareció modificado por los tests y se restauró
    con `git checkout`.
- Intervenciones: ninguna.
- Commit / PR: `docs: prueba manual del hito 4 y limitaciones` (este
  commit). El `/opsx:verify` va en la entrada siguiente.

### 2026-10-29 · Paso 9 · Hito 4, verificar: /opsx:verify
- Pedido: volver a correr `/opsx:verify call-quality-integration` después
  de cerrar el grupo 4, y registrar el resultado.
- Prompt o spec: el punto 3 del primer prompt de la entrada "Hito 4,
  prueba manual con valores (VirtualBox), investigación y limitaciones",
  y este:
  ```
  Registrá en la bitácora la etapa verificar (0 CRITICAL, 2 WARNING que son las limitaciones del Hito 5 propuesto como trabajo futuro, 1 SUGGESTION) y commiteá "docs: verify del hito 4". Restaurá test_credentials.csv si hace falta.
  ```
  Spec: `openspec/changes/call-quality-integration/` (proposal, delta de
  `call-quality`, design D1 a D6 y tasks).
- Resultado:
  - **Antes** (primer `/opsx:verify`, entre la prueba manual y el grupo
    4): 3 CRITICAL (tasks 4.1, 4.2 y 4.3 sin tildar), 1 WARNING (5.2 y 5.3
    tildadas sin los valores que piden) y 2 SUGGESTION (el arnés repite la
    creación de `remote_stats`; el RTT "del doble del delay" sin medir).
    No se registró en su momento. El WARNING y la segunda SUGGESTION se
    resolvieron en la entrada "Hito 4, prueba manual con valores
    (VirtualBox)…", y los CRITICAL, en "Hito 4, verificar (tasks 4.1 a
    4.3)".
  - **Ahora** (segundo `/opsx:verify`):
    - Completitud: 25 de 25 tasks (`openspec instructions apply` →
      `state: all_done`). Un requisito ADDED ("Calidad de punta a punta
      entre dos clientes") con implementación.
    - Corrección: los 3 escenarios con test en verde (`calidad_4_1` a
      `calidad_4_3`). El arnés parsea con `SrPacket::from_bytes` y
      `RrPacket::from_bytes`, los mismos parsers a los que delega
      `RtcpPacket::from_bytes` en producción (`packet.rs:130-131`).
    - Coherencia: se siguen D1 a D6.
    - Evidencia: `git diff --stat f0d5638 HEAD -- src tests` vacío (el
      código no cambió desde el primer verify), más las salidas de 4.1 a
      4.3 (`paso-9-hito4-verificacion.txt` y `paso-9-hito4-valgrind.txt`).
      `openspec validate call-quality-integration --strict` → valid.
  - **Resultado: 0 CRITICAL, 2 WARNING y 1 SUGGESTION.** "Listo para
    archivar, con las mejoras indicadas."
    - WARNING 1: con la red limpia el indicador no llega a "Buena" en la
      app real (tasks 5.1 y 5.4 "no cumplido"), por el defecto de
      `advance_timestamp`. Es el objetivo a del Hito 5 propuesto, como
      trabajo futuro.
    - WARNING 2: la Recepción video del cliente sin cámara se congela
      (bloque de RR fijo en 0,0 % / 345 ms) y la causa no se identificó.
      Es el objetivo b del Hito 5 propuesto, como trabajo futuro.
    - Los dos están documentados como limitaciones en
      `docs/calidad_llamada.md` y en la entrada "Cambio de plan: Hito 5
      propuesto". No son defectos del código de este change.
    - SUGGESTION 1: el arnés repite la creación de la entrada en
      `remote_stats` del hilo de video (`tests/calidad_integracion.rs`,
      `entregar`). Es un riesgo aceptado en el design; revisarlo si el
      Hito 5 toca `video_threads.rs:243-256`.
  - El orden quedó como pedía el follow-up: `/opsx:verify` antes del
    archive. Siguen `roomrtc-verify`, `/opsx:archive`, el PR y SonarQube.
- Intervenciones: el usuario clasificó los 2 WARNING como limitaciones
  del Hito 5 propuesto, como trabajo futuro.
- Commit / PR: `docs: verify del hito 4` (este commit, en
  `feat/calidad-h4-integracion`; sin push).

### 2026-10-29 · Paso 9 · Hito 4, correcciones del code review
- Pedido: verificar contra el código cuatro hallazgos del `/code-review` de
  la rama sin tocar nada, y después aplicar los hallazgos como tasks de un
  grupo 6 de `tasks.md`, de a una. Los hallazgos 4, 6 y 8 se documentan en
  design.md. Al final: `roomrtc-verify`, valgrind de la lib y de
  `calidad_integracion`, restaurar `test_credentials.csv`, commit y esta
  entrada.
- Prompt o spec: dos prompts, en orden. El primero fue el comando, sin
  argumentos (corrió en segundo plano):
  ```
  /code-review
  ```
  ```
  Primero verificá contra el código, sin tocar nada:
  - Hallazgo 1: ¿el report_count sin tope existía en la línea base (git show 05315df:src/client/thread.rs)?
  - Hallazgo 2: ¿leer now antes de los locks lo introdujo el D1, o era igual en la línea base?
  - Hallazgo 3: ¿hay en src/client/rtcp/ un test del demux de RtcpPacket::from_bytes para RR y SR?
  - Hallazgo 5: ¿el 4.3 puede pasar aunque el panel no se comporte bien? Explicame cómo.

  Después agregá en tasks.md un grupo 6 "Hallazgos del code review" y aplicalo task por task:
  - 6.1 (hallazgo 1): tope de 31 bloques en rtcp_rr y rtcp_sr, con un test de soporte de 40 SSRC que verifique que report_count y la longitud son coherentes. Si venía de la línea base, anotalo como defecto heredado corregido.
  - 6.2 (hallazgo 2): si lo introdujo el D1, que el DLSR se calcule con el tiempo leído después de tomar los locks, como antes. Si ya venía así, solo corregí el comentario "en el mismo instante" y documentalo en design.md.
  - 6.3 (hallazgo 5): calidad_4_3 evalúa el panel frame a frame mientras avanza la simulación. Comprueba que los reportes de bob mantienen "Buena" antes del corte, que a +4,9 s sigue el nivel y que a +5 s pasa a "Sin datos", mirando la fila "Recepción video" además del nivel combinado.
  - 6.4 (hallazgo 7): eliminar el literal duplicado si es trivial, sin cambiar los bytes (calidad_2_8 y el test campo por campo tienen que seguir pasando).
  - 6.5 (hallazgo 3): si no hay test del demux, agregá uno de soporte en rtcp/ (sin Logger o con uno que no escriba archivos).
  - Hallazgos 4, 6 y 8: documentarlos en design.md (4 y 6 como riesgos aceptados; 8 rechazado como decisión de diseño de D1).

  Al final: roomrtc-verify (cuenta de tests esperada y clippy en la línea base), cargo valgrind test --lib y --test calidad_integracion, restaurá test_credentials.csv, commiteá "fix: hallazgos del code review (hito 4)" y registrá el code review en la bitácora con los 8 hallazgos y qué se hizo con cada uno.
  ```
  Spec: `openspec/changes/call-quality-integration/`:
  - `tasks.md`: grupo nuevo "6. Hallazgos del code review" (6.1 a 6.7).
    La 6.6 son los hallazgos 4, 6 y 8 y la 6.7 es la verificación.
  - `design.md`: D5 reescribe el criterio del 4.3, y la sección nueva
    "Hallazgos del code review" trata los 8 hallazgos con la numeración
    del reporte.
- Resultado:
  - **Verificación previa, sin tocar nada.**
    - Hallazgo 1: el `report_count` sin tope ya estaba en `05315df`
      (`report_count: report_blocks.len() as u8`, líneas 430 y 447) y en
      `v0.1.0-baseline` (líneas 410 y 427). Es un defecto heredado.
    - Hallazgo 2: no lo introdujo D1. En `05315df`, `let now =
      call_start.elapsed();` ya se leía antes del lock de `peer_state`.
      Viene del Hito 2 (`28b3a0e`, `git log -S`). En `v0.1.0-baseline` el
      DLSR salía de `Instant::now()` dentro de `compute_dlsr`, después de
      los dos locks.
    - Hallazgo 3: no había test. Los de `RtcpPacket::from_bytes` en
      `packet.rs` están comentados desde la línea base, y cada parser
      (`rr.rs`, `sr.rs`, `bye.rs`, `pli.rs`) se probaba por su cuenta.
    - Hallazgo 5: sí, podía pasar. `QualityPanel::level` es `&self` y no
      cambia el estado, así que consultarlo al final daba el mismo valor
      que en el frame, pero el test solo miraba el nivel combinado.
      `ultimo` (unos 4,0 s) es un evento de "Recepción video" de alice, y
      la fila "Envío video" ya vencía hacia los 8,025 s. Si los RR de bob
      se hubieran ignorado (Envío en "Sin datos"), "Recepción video" sola
      sostenía el "Buena" y el test pasaba igual. Tampoco comprobaba que
      no llegaran eventos entre `ultimo` y los 13 s.
  - **Los 8 hallazgos.**

    | # | Hallazgo | Qué se hizo |
    |---|---|---|
    | 1 | `rtcp_rr` y `rtcp_sr` ponen `report_count: blocks.len() as u8` sin tope; con 32 o más SSRC remotos el RR/SR sale mal formado (`thread.rs:631`) | Task 6.1, defecto heredado corregido: `MAX_REPORT_BLOCKS` (31) y `truncate` en las dos funciones. Test de soporte `rtcp_rr_y_rtcp_sr_con_40_ssrc_arman_31_bloques`: con 40 SSRC, en el RR y en el SR `report_count` = bloques = 31, el byte 0 lleva 31, `length` = bytes / 4 − 1 y `from_bytes` lee 31 bloques. Sin el `truncate`, falla con `left: 40, right: 31`. Que `remote_stats` crezca sin límite quedó como riesgo aceptado en design.md |
    | 2 | `now` (para el DLSR) se lee antes de los locks, así que el RTT del par suma la espera (`thread.rs:397`) | Task 6.2: venía del Hito 2, así que solo se corrigió el comentario ("El DLSR no: sale de `now`, leído antes de los dos locks, así que no cuenta su espera") y se documentó en design.md, con el origen y que la espera no se midió |
    | 3 | El test de integración no pasa por `RtcpPacket::from_bytes` (`tests/calidad_integracion.rs:712`) | Task 6.5: `Logger::sin_archivo()` en `src/logger.rs`, solo con `#[cfg(test)]` (descarta mensajes, no crea `logs/`), y test de soporte `from_bytes_despacha_rr_y_sr_por_tipo` en `packet.rs`. `logs/` siguió con 874 archivos después de correrlo. El arnés sigue con los parsers por tipo |
    | 4 | `RemoteRtcpStats::new` toma `Instant::now()` en el test (`tests/calidad_integracion.rs:705`) | Task 6.6, riesgo aceptado: `update_remote_rtcp_stats` usa solo `arrival.duration_since(first_arrival)`, así que el jitter depende del reloj simulado |
    | 5 | 4.3 consulta el pasado y solo el nivel combinado (`tests/calidad_integracion.rs:833`) | Task 6.3: antes del corte, "Envío video" y "Recepción video" de alice en "Buena". Después avanza a 6 s, comprueba que la última muestra es de "Recepción video" y luego llama a `paso()` frame a frame hasta `ultimo + 5 s`: sin eventos nuevos, nivel y fila en "Buena" antes de `+ 5 s` y en "Sin datos" en `+ 5 s`. D5 actualizado |
    | 6 | `rtcp_rr` clona los bloques aunque el SR se descarte (`thread.rs:636`) | Task 6.6, riesgo aceptado: a lo sumo 31 bloques por peer y por segundo; evitarlo cambia la firma de D1 |
    | 7 | Literal de `RtcpHeader` duplicado en `rtcp_rr` y `rtcp_sr` (`thread.rs:628`) | Task 6.4: helper `report_header(packet_type, &blocks)`. `calidad_2_8_rr_y_sr_con_bytes_de_la_linea_base` y `rtcp_rr_y_rtcp_sr_arman_los_paquetes_del_hilo` pasan sin editarse |
    | 8 | `RtcpOutput` y `rtcp_outputs` agregan un enum y un `Vec` por peer (`thread.rs:672`) | Task 6.6, rechazado: es la decisión de D1 (orden eventos → RR → SR testeable y reutilizado por el arnés) |

  - **Verificación (`roomrtc-verify`, task 6.7).** Hito 4, base `HEAD`
    `72fde85` más los cambios sin commitear. Salida:
    `docs/experimento/salidas/paso-9-hito4-code-review.txt`.
    - `cargo test` → exit 0, lib `167 passed; 0 failed; 0 ignored`
      (165 + 2 de soporte), `calidad_integracion` `3 passed`.
    - `cargo clippy --all-targets` → exit 0, solo los 2 avisos de la línea
      base (`video_jitter_buffer.rs:268:24` y `ice/agent.rs:103:9`).
    - `cargo fmt --all -- --check` → exit 0.
    - Los 107 tests de la línea base siguen (`comm` vacío); sin `#[ignore]`
      nuevos ni tests en `--ignored`. Las 4 líneas con `assert` quitadas
      son de `calidad_4_3`, reescrito en la 6.3 con aserciones más
      estrictas. Ningún test existente cambió.
    - `cargo test calidad_ -- --list` → 37 nombres, 0 fuera del patrón.
    - `openspec validate call-quality-integration --strict` → valid.
  - **Valgrind.**
    - `cargo valgrind test --test calidad_integracion` → exit 0,
      `3 passed`, sin reportes.
    - `cargo valgrind test --lib` falló en las tres primeras corridas en el
      repo por timeouts de `recv_timeout` en tests que no tocó el diff:
      `test_opus_encoder_thread` y `test_server_listener` en la primera
      (`165 passed; 2 failed`, 39,84 s), y `test_server_listener` en la
      segunda y la tercera (`166 passed; 1 failed`, unos 40 s). Los dos
      tests solos bajo valgrind pasan (`2 passed`, 11,09 s).
    - Para aislar la causa, Claude corrió el mismo comando en un `git
      worktree` del scratchpad. Con `HEAD` limpio: `165 passed` (27,00 s),
      y con los `logs/` del repo copiados, `165 passed` (28,90 s). Con el
      diff del grupo 6 aplicado: `167 passed` dos veces (30,88 s y
      24,80 s). La segunda corrida terminó con exit 127 por `leaked 304 B
      in 1 block`: es el TLS del hilo de `Logger::new` que crea un test
      existente (`stun.rs:142`) y que sigue vivo al terminar el proceso.
      Apareció en 1 de las 8 corridas y `Logger::sin_archivo` no crea
      hilos. El worktree se borró.
    - Corrida final en el repo → exit 0,
      `167 passed; 0 failed ... finished in 33.71s`, sin reportes de
      errores ni de fugas. El load average a 5 minutos al empezar era
      3,24 (`uptime`).
  - `test_credentials.csv` quedó modificado por los tests y se restauró con
    `git restore test_credentials.csv`.
  - La verificación 4.2 ("`git diff -- src/client/rtcp/` vacío") deja de
    valer: el test de la 6.5 está en `packet.rs`. Se anotó en la task 6.5.
    El formato en el cable no cambió y los tests existentes del módulo no
    se editaron.
- Intervenciones:
  - El usuario pidió verificar los hallazgos 1, 2, 3 y 5 antes de tocar
    nada, definió las tasks 6.1 a 6.5 con sus condiciones (en la 6.1 y la
    6.2 según el origen del defecto) y clasificó los hallazgos 4, 6 y 8.
  - Por su cuenta, Claude:
    - agregó la 6.6 (hallazgos 4, 6 y 8) y la 6.7 (verificación);
    - agregó `Logger::sin_archivo()` en `src/logger.rs`, un archivo de
      `src/` que el pedido no nombraba, y lo anotó en la 6.5;
    - comprobó que el test de la 6.1 falla sin el `truncate`;
    - investigó los timeouts de valgrind con un worktree.
- Commit / PR: `65c50a6` `fix: hallazgos del code review (hito 4)`. Esta
  entrada queda sin commitear. Sin push ni PR.

### 2026-10-29 · Paso 9 (aclaración) · Hito 4, alcance y valgrind tras el code review
- Pedido: actualizar la task 4.2 y su evidencia según lo que agregó el grupo
  6, y anotar las fallas intermitentes de `cargo valgrind test --lib`.
  Aclara las entradas "Hito 4, verificar (tasks 4.1 a 4.3)" y "Hito 4,
  correcciones del code review", que no se editan.
- Prompt o spec:
  ```
  1. Confirmá que Logger::sin_archivo() está bajo #[cfg(test)].
  2. Actualizá la task 4.2 (y su evidencia en la bitácora) para que diga: en src/client/rtcp/ solo se agregó un test (demux, 6.5); sin cambios en el código de producción ni en el formato en el cable; src/logger.rs suma un helper solo para tests.
  3. Anotá en la bitácora que cargo valgrind test --lib tuvo fallas intermitentes en tests que ya existían (test_server_listener, test_opus_encoder_thread por timeout y una fuga de 304 B en stun.rs:142) y que pasó en la cuarta corrida (167 tests, sin errores).
  4. Commiteá "docs: ajustes de alcance tras el code review (hito 4)".
  5. /opsx:archive call-quality-integration. Después openspec validate --specs --strict y openspec list (sin changes activos; 4 changes en archive/). Commiteá "docs: archiva call-quality-integration".
  6. Usá la skill roomrtc-bitacora para cerrar el Hito 4. Registrá el Hito 5 como "Trabajo futuro (propuesto, no planificado)", con los objetivos a y b. Commiteá "docs: bitácora del hito 4" y mostrame git status.
  ```
  Spec: `openspec/changes/call-quality-integration/tasks.md`, task 4.2.
- Resultado:
  - `Logger::sin_archivo()` está bajo `#[cfg(test)]` (`src/logger.rs:89-90`).
  - **Task 4.2, evidencia actualizada.** La entrada "Hito 4, verificar
    (tasks 4.1 a 4.3)" decía `src/client/rtcp/` → vacío y solo
    `src/client/thread.rs`. Después del grupo 6,
    `git diff --stat 05315df HEAD -- src .github` da:
    - `src/client/rtcp/packet.rs` +63: solo líneas agregadas, todas dentro
      de `mod packet_tests` (el hunk empieza en la línea 392 y el módulo en
      la 329). Es el test del demux de la 6.5. Sin cambios en el código de
      producción ni en el formato en el cable.
    - `src/logger.rs` +7: el helper `Logger::sin_archivo()`, solo para
      tests.
    - `src/client/thread.rs` +390 / −47: el único archivo de producción que
      cambia.
    - `git diff --stat v0.1.0-baseline HEAD -- src/server/` → vacío.
    - La task 4.2 de `tasks.md` dice ahora lo mismo y anota que se revisó
      después del code review.
  - **Valgrind.** `cargo valgrind test --lib` tuvo fallas intermitentes en
    tests que ya existían y que el diff no toca:
    - Timeouts de `recv_timeout`: `test_server_listener` (corridas 1, 2 y
      3) y `test_opus_encoder_thread` (corrida 1).
    - Una fuga de 304 B (`leaked 304 B in 1 block`, TLS del hilo de
      `Logger::new` creado en `stun.rs:142`), en 1 de las 8 corridas, en
      el worktree con el diff aplicado.
    - Pasó en la cuarta corrida en el repo: `167 passed; 0 failed`, exit 0,
      sin errores ni fugas. Detalle y salidas:
      `docs/experimento/salidas/paso-9-hito4-code-review.txt`.
- Intervenciones: el usuario definió el texto de la 4.2 y pidió anotar las
  fallas intermitentes. Por la regla de la bitácora, Claude no editó la
  evidencia de la entrada original: la aclaró en esta.
- Commit / PR: `docs: ajustes de alcance tras el code review (hito 4)`
  (este commit; incluye también la entrada "Hito 4, correcciones del code
  review").

### 2026-10-29 · Paso 9 · Hito 4, cierre del hito
- Pedido: archivar `call-quality-integration`, validar las specs
  principales, cerrar el Hito 4 en la bitácora con todas sus etapas y
  registrar el Hito 5 como trabajo futuro.
- Prompt o spec: los puntos 5 y 6 del prompt de la entrada anterior
  ("Hito 4, alcance y valgrind tras el code review"). Spec:
  `openspec/changes/archive/2026-10-29-call-quality-integration/`
  (archivada, con las 32 tasks tildadas), sincronizada en
  `openspec/specs/call-quality/spec.md`: un requisito ADDED, "Calidad de
  punta a punta entre dos clientes" (los dos clientes intercambian RTP, SR
  y RR cada 1 s; el indicador combina envío, con RTT, y recepción; los
  reportes se serializan y se parsean; el reloj se inyecta), con los
  escenarios `calidad_4_1` a `calidad_4_3`.
- Resultado:
  - **Archive (`/opsx:archive call-quality-integration`).**
    - `openspec status` → 4 artefactos `done`. `openspec list --json` →
      `completedTasks: 32`, `totalTasks: 32`.
    - La delta tenía un solo requisito ADDED, que no estaba en la spec
      principal. Claude sincronizó sin preguntar (opción recomendada; el
      Definition of Done pide la spec archivada): agregó el bloque al final
      de `## Requirements` con `sed`, sin transcribirlo. `diff` contra la
      delta → idéntico. `git diff --numstat` → +30 / −0. `call-quality`
      pasa de 20 a 21 requisitos. Sin encabezados de delta; título y
      `## Purpose` sin cambios.
    - El change se movió a
      `openspec/changes/archive/2026-10-29-call-quality-integration/`.
    - `openspec validate --specs --strict` → `✓ spec/call-quality`,
      `✓ spec/rtcp-statistics`, `Totals: 2 passed, 0 failed (2 items)`,
      exit 0. `openspec list` → `No active changes found.` En `archive/`
      hay 4 changes: `2026-10-26-call-quality-model`,
      `2026-10-26-call-quality-rtcp`, `2026-10-28-call-quality-ui` y
      `2026-10-29-call-quality-integration`.
    - Commit: `9b1cfff docs: archiva call-quality-integration` (23:54:23).
  - **Etapas del hito y sus commits.** El commit de cada entrada sale de
    `git log -S "<título>" -- docs/experimento/bitacora.md`, y las horas,
    de `git log --date=format:%H:%M:%S`. Las entradas originales no se
    modifican.

    | Etapa (entrada) | Commit del trabajo | Commit de la entrada |
    |---|---|---|
    | Apertura del Hito 4 | — (sin código) | `2d5b5a0` (20:21:03) |
    | Explore | — | `84bf0f8` (20:45:02) |
    | Proponer | `9ccecb7` (20:45:02) | `84bf0f8` |
    | Revisar y `/opsx:update` | `9ccecb7` (el change entró revisado) | `84bf0f8` |
    | Tests en rojo (1.1 a 1.5) | `f8092cd` (20:56:58) | `f8092cd` |
    | Implementar (2.1 a 2.3) | `31e42db` (21:12:49) | `31e42db` |
    | Documentación (3.1 a 3.5) | `1277275` (21:18:52) | `f0d5638` (22:17:31) |
    | Prueba manual (5.1 a 5.9) | `f0d5638` | `f0d5638` |
    | Prueba manual con valores (VirtualBox) y limitaciones | `1e156e2` (22:57:04) | `1e156e2` |
    | Cambio de plan: Hito 5 propuesto | — | `1e156e2` |
    | Verificar (4.1 a 4.3) | `1e156e2` | `1e156e2` |
    | Verificar: `/opsx:verify` | — | `72fde85` (23:01:09) |
    | Correcciones del code review (grupo 6) | `65c50a6` (23:47:03) | `2754697` (23:53:14) |
    | Alcance y valgrind tras el code review | `2754697` | `2754697` |
    | Archive | `9b1cfff` (23:54:23) | esta entrada |
    | Cierre del hito | — | `docs: bitácora del hito 4` (este commit) |

  - **Estado final del hito**:
    - Tests: lib `167 passed; 0 failed` (160 del Hito 3 + 5 de soporte de
      la 2.1 + 2 de soporte del grupo 6) y `calidad_integracion`
      `3 passed`.
    - `cargo test calidad_ -- --list` → 37 nombres (14 + 9 + 11 + 3), todos
      con el patrón.
    - Clippy: los 2 avisos de la línea base. `cargo fmt`: exit 0.
    - `src/server/`: sin cambios desde `v0.1.0-baseline`. Código de
      producción cambiado en el hito: solo `src/client/thread.rs`.
      `src/client/rtcp/packet.rs` y `src/logger.rs` suman solo código de
      tests (task 4.2 revisada). `git diff --shortstat 05315df HEAD` → 20
      archivos, +3240 / −48.
    - `cargo valgrind test --lib`: `167 passed`, sin errores ni fugas, en
      la cuarta corrida después de fallas intermitentes en tests que ya
      existían (entrada anterior). `cargo valgrind test --test
      calidad_integracion`: `3 passed`, sin reportes.
    - Specs: 2 passed. Change archivado y sin changes activos.
    - Inicio del hito: 20:21:47 (explore, entrada "Hito 4, proponer").
      Último commit de trabajo: `9b1cfff`, a las 23:54:23.
  - **Prueba manual**: con la red limpia el indicador no llega a "Buena"
    en la app real (tasks 5.1 y 5.4 "no cumplido"). Las causas son las dos
    limitaciones de abajo, documentadas en `docs/calidad_llamada.md`. Los
    criterios automatizados 4.1 a 4.3 pasan.
  - **Trabajo futuro (propuesto, no planificado): Hito 5.** No tiene change
    de OpenSpec, fecha ni prioridad asignadas. Detalle y evidencia en la
    entrada "Cambio de plan: Hito 5 propuesto".
    - **Objetivo a: corregir `advance_timestamp`.**
      `RtpSession::advance_timestamp` recibe ticks en lugar de
      milisegundos, y el timestamp RTP avanza ×90 en video y ×48 en audio.
      Por eso el jitter con la red limpia queda en 946 a 948 ms en audio y
      el indicador muestra "Mala". Cambia el RTP en el cable, así que
      necesita su propio change (R13 y la regla 3 de `CLAUDE.md`).
    - **Objetivo b: diagnosticar por qué el receptor deja de contar el
      RTP de video del par.** En la VM, el bloque de video de los RR del
      cliente A quedó fijo en 0,0 % / 345 ms en todos los perfiles, y su
      Recepción video en "Sin datos". La causa no se identificó. Primero
      instrumentación (contadores por SSRC remoto, o un test con la cámara
      del par apagada) y después la corrección con su test.
- Intervenciones: el usuario pidió registrar el Hito 5 como "Trabajo futuro
  (propuesto, no planificado)" con los objetivos a y b. Claude sincronizó
  la spec sin preguntar.
- Commit / PR: `65c50a6` (code review), `2754697` (alcance), `9b1cfff`
  (archive) y `docs: bitácora del hito 4` (esta entrada). La rama
  `feat/calidad-h4-integracion` no está publicada
  (`git ls-remote --heads origin feat/calidad-h4-integracion` sale vacío).
  El push y el PR hacia `feat/indicador_calidad` siguen pendientes.
- Pendientes del hito:
  - Push y PR hacia `feat/indicador_calidad`.
  - SonarQube Cloud del PR (columna "Hito 4" de la tabla de Sonar).
  - La fila "Hito 4" de "Costo por hito" (sesiones, tiempo, costo, tokens y
    líneas +/−, que salen del PR).

### 2026-10-30 · Paso 9 · Hito 4, PR #8 y mediciones
- Pedido: abrir el PR del Hito 4, leer de la API de SonarCloud el Quality
  Gate y las métricas del PR, y medir el costo del hito (explore → PR) con
  ccusage, para completar la columna "Hito 4" de la tabla de Sonar y la fila
  "Hito 4" de "Costo por hito".
- Prompt o spec: tres prompts, en orden. El tercero se mandó dos veces,
  igual:
  ```
  Creá el PR con gh pr create --base feat/indicador_calidad. En la descripción incluí "Limitaciones conocidas" (jitter inflado por advance_timestamp: con la red limpia el indicador muestra "Mala" en la app real; recepción de video congelada sin cámara; las dos quedan como trabajo futuro, Hito 5) y "Defecto heredado corregido" (report_count sin tope). Corré gh pr checks --watch y decime el número y el createdAt.
  ```
  ```
  Leé de la API de SonarCloud el Quality Gate y las métricas del PR #<n> (mismas métricas que en el Hito 3) y guardá el JSON en docs/experimento/salidas/paso-9-hito4-sonar-pr.json. Completá la columna Hito 4.
  Medí el Hito 4: inicio 2026-10-29 20:21:47 (explore), fin = createdAt del PR. Costo y tokens con ccusage, prorrateados al tramo, con IDs de sesión. Completá la fila "Hito 4" de "Costo por hito" y commiteá "docs: mediciones del hito 4".
  ```
- Resultado:
  - **PR #8**: https://github.com/Franco-Favotti/TPP-SDD-Sistema-de-Videollamadas-Rust/pull/8,
    de `feat/calidad-h4-integracion` a `feat/indicador_calidad`, `OPEN`.
    - Claude no pudo hacer el push (permiso denegado). El usuario publicó la
      rama y creó el PR.
    - `createdAt` 2026-10-30T03:05:23Z (00:05:23 hora local): es el fin del
      hito con el criterio explore → PR.
    - `gh pr view 8`: +3349 / −48, 14 commits, 20 archivos.
    - `gh pr checks 8`: `SonarCloud Code Analysis` pass, `check` pass
      (2m25s) y `sonarcloud` pass (2m37s).
    - La descripción del PR no tiene las secciones "Limitaciones conocidas"
      ni "Defecto heredado corregido" (tiene 658 caracteres). La que preparó
      Claude no se cargó.
  - **SonarCloud** (`docs/experimento/salidas/paso-9-hito4-sonar-pr.json`,
    con la estructura del de Hito 3 y las mismas 10 métricas, más el Quality
    Gate):
    - El proyecto es privado: sin token, la API responde `Project doesn't
      exist`. `SONAR_TOKEN` no estaba definida en el shell de Claude. El
      usuario corrió los dos `curl` con su token y guardó las respuestas en
      el scratchpad de la sesión, y Claude armó el JSON a partir de ellas.
      `grep -c "token\|squ_\|sqp_"` sobre el archivo da 0.
    - Quality Gate `OK`, con sus 6 condiciones en OK: los ratings de
      reliability, security y maintainability en código nuevo en 1 (A),
      `new_coverage` 94.4 (error si < 80), `new_duplicated_lines_density`
      0.0 (error si > 3) y hotspots revisados al 100.0.
    - Overall (solo los archivos del PR): issues de reliability, security y
      maintainability en 0 / 0 / 0, hotspots 0, cobertura 49.0 %,
      duplicación 1.8 %, `ncloc` 1702.
    - Código nuevo: `new_violations` 0, `new_coverage` 94.370…,
      `new_duplicated_lines_density` 0.0.
    - Se completaron 18 celdas de la columna "Hito 4". En cada fila cambió
      solo esa celda (comparado celda por celda en el diff). Las filas sin
      dato en la API (deuda técnica, complejidad cognitiva, ratings overall,
      líneas nuevas, deuda nueva y hotspots nuevos) quedan vacías, como en
      el Hito 3. Esta vez se cargaron también las filas "Líneas de código" y
      "QG: …", porque la respuesta trae esos datos.
  - **Costo** (`docs/experimento/salidas/paso-9-hito4-ccusage-session.txt`):
    - Tramo: 2026-10-29 20:21:47 a 2026-10-30 00:05:23, **3 h 43 min 36 s**.
    - Sesiones: `3fc8772d` (en el tramo de 20:21:49 a 23:03:06; la sesión
      empezó a las 20:01:40) y `228c841a` (de 23:04:59 a 23:57:07; la sesión
      sigue). `228c841a` incluye el subagente del `/code-review`
      (`subagents/agent-ab9df884462deffca.jsonl`).
    - `npx ccusage@latest session --since 20261029` → `3fc8772d` 47 688 597
      tokens, $17.51; `228c841a` 13 441 957 tokens, $6.17 (medido a las
      00:10, con la sesión abierta).
    - Tokens del tramo: los sumó un script del scratchpad (`tramo.py`) a
      partir de los `.jsonl`, deduplicados por `message.id` + `requestId`.
      Sumada sobre la sesión entera, la cuenta coincide exactamente con
      ccusage en las dos. Resultado: 504 / 295 437 / 621 001 / 56 417 472,
      total 57 334 414 (96,62 % de `3fc8772d` y 83,75 % de `228c841a`).
    - Costo: **≈ 22,08 USD** (16,92 + 5,16), prorrateado por tokens sobre el
      costo de ccusage de cada sesión. Quedan afuera ≈ 0,59 de `3fc8772d`
      antes del explore y ≈ 1,00 de `228c841a` después del PR.
    - Comparado con los hitos anteriores: Hito 1 2 h 27 min y ≈ 12,61 USD;
      Hito 2 3 h 19 min y ≈ 19,86; Hito 3 3 h 37 min y ≈ 18,37; Hito 4
      3 h 44 min y ≈ 22,08.
  - Esto completa los pendientes de la entrada "Hito 4, cierre del hito"
    (PR, SonarQube y "Costo por hito"), que no se edita. Queda pendiente el
    merge del PR #8.
- Intervenciones: el usuario publicó la rama, creó el PR (Claude no tenía
  permiso para hacer el push) y corrió los `curl` de Sonar con su token.
- Commit / PR: `docs: mediciones del hito 4` (este commit). PR #8 abierto;
  el commit se pushea después a la misma rama.

### 2026-10-30 · Paso 10 · Controles finales, versión 0.2.0 y comparación final
- Pedido: correr los controles finales sobre `feat/indicador_calidad`,
  pasar `sonar.projectVersion` a `0.2.0-call-quality` y llevarlo a la rama
  por PR, leer de SonarCloud las métricas overall de la rama y completar la
  comparación final contra la línea base, con la Definition of Done, las
  conclusiones y el trabajo futuro.
- Prompt o spec: cuatro prompts, en orden. El tercero se mandó dos veces,
  igual:
  ```
  Paso 10, controles finales sobre feat/indicador_calidad. Corré cada uno, mostrame una tabla con "Control | Esperado | Obtenido | OK" y guardá la salida completa en docs/experimento/salidas/paso-10-controles.txt (no commitees todavía):
  - cargo test (esperado: 170 = 167 lib + 3 integración, 0 fallas)
  - cargo test calidad_ -- --list (37 = 14 + 9 + 11 + 3)
  - cargo fmt --all -- --check
  - cargo clippy --all-targets (solo los 2 avisos de base)
  - cargo valgrind test --lib y cargo valgrind test --test calidad_integracion (0 errores; si un test que ya existía falla por timeout, reintentá y anotalo)
  - cargo llvm-cov --lib --summary-only (cobertura total)
  - git diff v0.1.0-baseline -- src/server/ | wc -l (0)
  - git diff main --shortstat (todo el cambio de la feature)
  - openspec list (sin changes activos), openspec validate --specs --strict, y ls openspec/changes/archive/ (4 changes de la feature)
  - Definition of Done de test_aceptacion_calidad.md: listá cada criterio global como cumplido o no cumplido, con su evidencia. El Hito 4 va como "cumplido en los tests de integración; no cumplido en la app real por el defecto heredado de advance_timestamp (trabajo futuro, Hito 5)".
  Restaurá test_credentials.csv al terminar.
  ```
  ```
  Cambiá en sonar-project.properties la línea sonar.projectVersion a sonar.projectVersion=0.2.0-call-quality. Commiteá eso junto con docs/experimento/salidas/paso-10-controles.txt: "chore: versión 0.2.0-call-quality y controles finales". Mostrame git log --oneline -3.
  ```
  ```
  Creá el PR hacia feat/indicador_calidad con gh pr create --fill y corré gh pr checks --watch
  ```
  ```
  Leé de la API de SonarCloud (con $SONAR_TOKEN, sin mostrarlo) las métricas Overall de la rama feat/indicador_calidad: alert_status, software_quality_reliability_issues, software_quality_security_issues, software_quality_maintainability_issues, security_hotspots, sqale_index, coverage, new_coverage, duplicated_lines_density, cognitive_complexity y ncloc. Guardá el JSON en docs/experimento/salidas/paso-10-sonar-final.json.

  Completá la sección "Comparación final" de la bitácora con las columnas línea base 0.1.0, final 0.2.0 y diferencia:
  - las métricas de Sonar (deuda en minutos; complejidad cognitiva por línea = cognitive_complexity / ncloc);
  - tests (107 → 170), avisos de clippy (2 → 2) y errores de Valgrind (0 → 0), de paso-10-controles.txt;
  - costo total de los 4 hitos y tiempo total (suma de los tramos explore → PR de la tabla "Costo por hito"), con una fila Total en esa tabla: ≈ USD 72,92 y ≈ 13 h 06 min, verificalo contra la tabla;
  - líneas agregadas/borradas (git diff main --shortstat).

  Agregá la entrada del paso 10 con:
  - la Definition of Done criterio por criterio;
  - las conclusiones: qué aportó SDD, defectos encontrados (heredados y nuevos), costo real contra lo estimado (10 a 11,5 h y $65 a $77) y limitaciones;
  - el trabajo futuro (Hito 5: advance_timestamp y el congelamiento de la recepción de video; los 4 issues heredados de Sonar).

  Restaurá test_credentials.csv y commiteá "docs: comparación final (paso 10)".
  ```
- Resultado:
  - **Controles** (`docs/experimento/salidas/paso-10-controles.txt`, HEAD
    `3a82721`, rustc 1.97.0):
    - `cargo test`: 167 de la lib + 3 de `calidad_integracion` = 170, 0
      fallas.
    - `cargo test calidad_ -- --list`: 37 = 14 + 9 + 11 + 3; los 37 cumplen
      `calidad_[0-9]+_[0-9]+_[a-z0-9_]+`.
    - `cargo fmt --all -- --check`: exit 0.
    - `cargo clippy --all-targets`: los 2 avisos de la línea base
      (`video_jitter_buffer.rs:268` `for_kv_map` y `ice/agent.rs:103`
      `unnecessary_sort_by`), ninguno nuevo.
    - `cargo valgrind test --lib`: 167 passed, exit 0.
      `cargo valgrind test --test calidad_integracion`: 3 passed, exit 0.
      Sin errores ni fugas, y sin reintentos (ningún test falló por
      timeout).
    - `cargo llvm-cov --lib --summary-only`: líneas 48,58 % (10 413, 5354
      sin cubrir), regiones 50,82 %, funciones 60,13 %. `quality.rs`
      99,78 % y `quality_panel.rs` 98,70 % de líneas.
    - `git diff v0.1.0-baseline -- src/server/ | wc -l`: 0.
    - `git diff main --shortstat` (antes del commit `76c74b8`): 135
      archivos, +32 415 / −475. Contra `v0.1.0-baseline`: 118 archivos,
      +21 499 / −475; solo `src/` y `tests/`: 16 archivos, +3532 / −474.
    - `openspec list`: `No active changes found.`
      `openspec validate --specs --strict`: `call-quality` y
      `rtcp-statistics`, 2 passed. En `openspec/changes/archive/`, los 4
      changes: `2026-10-26-call-quality-model`,
      `2026-10-26-call-quality-rtcp`, `2026-10-28-call-quality-ui` y
      `2026-10-29-call-quality-integration`.
    - Las palabras prohibidas por la regla 4 de `CLAUDE.md` (`UdpSocket`,
      `TcpStream`, `CameraController`, `nokhwa`, `thread::sleep`,
      `Instant::now`, `SystemTime::now`, `Config::load`) dan 0 coincidencias
      en `quality.rs`, `quality_panel.rs`, `tests/calidad_integracion.rs` y
      los tests `calidad_2_*`.
  - **Versión 0.2.0**: commit `76c74b8` (`sonar.projectVersion=0.2.0-call-quality`
    y la salida de los controles). Como el commit estaba en
    `feat/indicador_calidad` y un PR no puede ir de una rama a sí misma,
    se sacó en `chore/calidad-cierre`. PR #9
    (https://github.com/Franco-Favotti/TPP-SDD-Sistema-de-Videollamadas-Rust/pull/9),
    con `check` pass (2m52s), `sonarcloud` pass (2m27s) y `SonarCloud Code
    Analysis` pass. Mergeado a las 03:54:59Z (merge `beba37d`).
  - **SonarCloud de la rama** (`docs/experimento/salidas/paso-10-sonar-final.json`):
    - Análisis del 2026-10-30T03:57:22Z, `projectVersion`
      `0.2.0-call-quality`, revisión `beba37d`. El código nuevo es
      `previous_version` desde 2026-10-25T19:59:52Z (el análisis de la
      línea base), así que abarca toda la feature.
    - `SONAR_TOKEN` estaba definida en el shell de Claude (40 caracteres)
      y no se mostró. `grep -c "squ_\|sqp_"` sobre el JSON da 0.
    - Quality Gate `OK`, con las 6 condiciones en OK: ratings de
      reliability, security y maintainability en código nuevo en 1 (A),
      `new_coverage` 93,4 (93,428…), `new_duplicated_lines_density` 0,2 y
      hotspots revisados 100,0.
    - Overall: issues de reliability, security y maintainability 0 / 0 /
      4, hotspots 0, `sqale_index` 20 min, cobertura 49,0 %, duplicación
      1,8 %, `cognitive_complexity` 2470, `ncloc` 13 348.
    - Los 4 issues abiertos (guardados en el JSON, `issues_abiertos`) son
      los 2 avisos de clippy de la línea base, cada uno reportado dos veces
      (lib y lib test): `external_clippy:for_kv_map` en
      `video_jitter_buffer.rs:268` y `external_clippy:unnecessary_sort_by`
      en `ice/agent.rs:103`, 5 min cada uno, creados en 2025. La feature
      no agregó ninguno.
  - **Comparación final**: completada en Mediciones, junto con la fila
    Total de "Costo por hito" y la columna "0.2.0 final" de la tabla de
    SonarQube Cloud. El total verificado contra la tabla: 12,61 + 19,86 +
    18,37 + 22,08 = **72,92 USD**; los tramos explore → PR de cada fila
    (2:26:31 + 3:18:50 + 3:37:17 + 3:43:36) suman **13 h 06 min 14 s**
    (con los tiempos redondeados de la columna, 13 h 06 min 36 s).
  - **Definition of Done** (`docs/feature/test_aceptacion_calidad.md`):

    | Criterio global | Estado | Evidencia |
    |---|---|---|
    | Todos los tests de los Hitos 1 a 4 pasan, con su nombre `calidad_<N>_<M>_...` | Cumplido en los tests de integración; no cumplido en la app real por el defecto heredado de `advance_timestamp` (trabajo futuro, Hito 5) | 37 tests `calidad_`, uno por criterio (14 + 9 + 11 + 3), todos en verde, también bajo Valgrind. En la prueba manual en VirtualBox, con `clean` el indicador muestra "Mala" (jitter de audio de 946 a 948 ms), así que las tasks 5.1 y 5.4 no se cumplen |
    | Ningún test existente se rompe; resultado igual o mejor que la línea base | Cumplido | 170 tests en verde frente a 107; clippy con los mismos 2 avisos; fmt limpio; Valgrind 0 errores |
    | Ningún test de calidad depende de red real, cámara, tiempo real ni archivos de configuración | Cumplido | 0 coincidencias de las palabras prohibidas por la regla 4 en los archivos de los tests `calidad_`. El `Instant::now()` de `RemoteRtcpStats::new` en el test de integración es un riesgo aceptado del code review del Hito 4 (hallazgo 4): el jitter sale del reloj simulado |
    | Sin cambios en `servidor.rs`, `protocol.rs` ni en el formato de RTCP en el cable | Cumplido | `git diff v0.1.0-baseline -- src/server/` vacío; `calidad_2_8_*` (bytes idénticos a la línea base) pasa |
    | Quality Gate de SonarQube Cloud aprobado, con cobertura del código nuevo ≥ 80 % | Cumplido | Rama `feat/indicador_calidad`, versión `0.2.0-call-quality`: QG `OK`, `new_coverage` 93,4 %, 0 issues nuevos. También aprobado en los PR #3, #5, #7 y #8 |
    | `openspec/specs/` contiene la spec de calidad de la llamada archivada | Cumplido | `openspec/specs/call-quality` y `rtcp-statistics`, válidas con `--strict`; 4 changes archivados y ninguno activo |

  - **Conclusiones**:
    - **Qué aportó SDD**:
      - La spec y los tests de aceptación convirtieron cada criterio en un
        test con nombre fijo (37), escrito y visto en rojo antes de
        implementar. Los 4 hitos cerraron con 0 issues nuevos en Sonar y
        con cobertura del código nuevo entre 91,1 % y 99,7 %.
      - El checklist previo y la spec obligaron a mirar el flujo de RTCP
        antes de escribir código, y así aparecieron tres defectos heredados
        que se corrigieron dentro de la feature (R8, R9, R14).
      - Las reglas explícitas (no tocar el formato del cable, R13 y la
        regla 3) frenaron la corrección rápida de `advance_timestamp`, que
        cambia el RTP en el cable: quedó documentada y separada como
        Hito 5, en lugar de mezclarse en la feature.
      - El ciclo propose → revisar → `/opsx:update` → tests en rojo →
        implementar → code review → verify → archive dejó, por hito, un
        change con su design y sus riesgos aceptados, y al final dos specs
        vigentes en `openspec/specs/`.
      - El costo es la documentación: de las +33 600 líneas de
        `git diff main`, el código de `src/` y `tests/` son +3532 (alrededor
        del 10 %). El resto son specs, changes archivados, bitácora y
        salidas.
    - **Defectos encontrados**:
      - Heredados de la línea base y corregidos en la feature: el RR del
        par creaba una entrada con nuestro SSRC en `remote_stats` (R9,
        Hito 2); `fraction_lost` acumulada desde el inicio en vez de por
        intervalo (R8, Hito 2); el jitter informado por el par dividido
        siempre por 90 kHz, también en audio (R14, Hito 2), y
        `report_count` sin tope, que con 32 o más SSRC arma un RR o SR mal
        formado (code review del Hito 4, `MAX_REPORT_BLOCKS` = 31).
      - Heredados y no corregidos: `advance_timestamp` avanza en ticks en
        vez de milisegundos (×90 en video, ×48 en audio) e infla el jitter,
        y la recepción de video del par se congela después de
        `stop_camera` (sin diagnóstico). Además, la carrera de
        `Logger::new` al crear `logs/` (2 tests fallaban en la línea base;
        se evita con `mkdir -p logs`), los tests que modifican
        `test_credentials.csv` (se restaura a mano, con aviso en
        `roomrtc-verify`) y los 2 avisos de clippy.
      - Nuevos, introducidos durante la feature y encontrados en los code
        reviews antes del merge, sin que ninguno llegara a Sonar: en el
        Hito 1, el rechazo de RTT apenas negativos por el redondeo del
        DLSR, el `RttNegativo` en lugar de `RttFueraDeRango` con
        diferencias de 0x8000_0000 o más, y `last_report` que podía
        retroceder; en el Hito 2, el evento de recepción emitido sin RTP
        nuevo (R7 nunca llevaba a "Sin datos"), el DLSR distinto de 0 sin
        SR previo y el log del SR perdido; en el Hito 3, un tercer aviso
        de clippy (`too_many_arguments`) evitado con `CallChannels` y un
        test que no seguía su task; en el Hito 4, el test de integración
        que no pasaba por `from_bytes`, un 4.3 débil y el encabezado RTCP
        duplicado.
    - **Costo real contra lo estimado**: lo estimado era de 10 a 11,5 h y
      de 65 a 77 USD. El tiempo real fue de 13 h 06 min, 1 h 36 min (14 %)
      por encima del máximo; los Hitos 2 a 4 tardaron entre 3 h 19 min y
      3 h 44 min cada uno, frente a las 2 h 27 min del Hito 1. El costo
      real, ≈ 72,92 USD, quedó dentro del rango, 4,08 USD por debajo del
      máximo. En tokens: 176 966 358 en total, el 98,1 % de lectura de
      caché.
    - **Limitaciones**:
      - Los tests de integración en memoria no reproducen la app real: el
        Hito 4 pasa en los tests y falla en la prueba manual por
        `advance_timestamp`, que los tests no ejercitan porque arman el RTP
        sin pasar por `RtpSession`.
      - La prueba manual se hizo en una sola máquina y en VirtualBox, con
        una webcam; en loopback el delay se aplica en los dos sentidos, y
        en la primera pasada no se anotaron los valores del detalle.
      - El costo y los tokens son estimaciones de ccusage prorrateadas por
        tokens al tramo explore → PR; la sesión del Hito 1 se cortó por la
        VM, y el rango estimado no está registrado en el repositorio (se
        tomó del prompt).
      - Las métricas overall de Sonar por PR solo cubren los archivos del
        PR y no se comparan con la línea base; la comparación válida es la
        del análisis final de la rama.
      - Es un solo desarrollador, una sola feature y una sola corrida, sin
        grupo de control sin SDD.
  - **Trabajo futuro**:
    - **Hito 5, objetivo a**: corregir `advance_timestamp` para que el
      timestamp RTP avance 3000 por frame en video a 30 fps y 960 por
      paquete en audio, con su propio change (cambia el RTP en el cable),
      revisando el impacto en el jitter buffer y la sincronización. Se
      verifica repitiendo la task 5.1: con `clean`, "Buena" en menos de
      5 s.
    - **Hito 5, objetivo b**: instrumentar y diagnosticar por qué el
      receptor deja de contar el RTP de video del par después de
      `stop_camera` (bloque de video congelado en 0,0 % / 345 ms), con un
      test que falle antes de la corrección.
    - **Los 4 issues heredados de Sonar**: los 2 avisos de clippy,
      contados dos veces (`for_kv_map` en `video_jitter_buffer.rs:268` y
      `unnecessary_sort_by` en `ice/agent.rs:103`), 20 min de deuda. Su
      corrección dejaría la deuda en 0 y `cargo clippy -- -D warnings` sin
      errores.
- Intervenciones: Claude no pudo crear y pushear `chore/calidad-cierre`
  (permiso denegado tres veces); preguntó cómo seguir, el usuario eligió la
  rama `chore/calidad-cierre`, la publicó él y después Claude creó el PR
  #9. El usuario mergeó el PR #9.
- Commit / PR: `76c74b8` (`chore: versión 0.2.0-call-quality y controles
  finales`), PR #9 mergeado (`beba37d`). `docs: comparación final (paso
  10)` (este commit), sin push.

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
| Bugs (Reliability issues) | 0 | 0 (PR #3, overall) | 0 (PR #5, overall; cargado a mano desde la interfaz de Sonar (paso 7, aclaración del 2026-10-28)) | 0 (PR #7, API de Sonar; `salidas/paso-8-hito3-sonar-pr.json`, overall) | 0 (PR #8, API de Sonar; `salidas/paso-9-hito4-sonar-pr.json`, overall) | 0 (`salidas/paso-10-sonar-final.json`, rama `feat/indicador_calidad`, overall) |
| Vulnerabilidades (Security issues) | 0 | 0 (PR #3, overall) | 0 (PR #5, overall; cargado a mano desde la interfaz de Sonar (paso 7, aclaración del 2026-10-28)) | 0 (PR #7, API de Sonar; `salidas/paso-8-hito3-sonar-pr.json`, overall) | 0 (PR #8, API de Sonar; `salidas/paso-9-hito4-sonar-pr.json`, overall) | 0 (`salidas/paso-10-sonar-final.json`, rama `feat/indicador_calidad`, overall) |
| Security hotspots | 0 | 0 (PR #3, overall) | 0 (PR #5, cargado a mano desde la interfaz de Sonar (paso 7, aclaración del 2026-10-28)) | 0 (PR #7, API de Sonar; `salidas/paso-8-hito3-sonar-pr.json`, overall) | 0 (PR #8, API de Sonar; `salidas/paso-9-hito4-sonar-pr.json`, overall) | 0 (`salidas/paso-10-sonar-final.json`, rama `feat/indicador_calidad`, overall) |
| Code smells (Maintainability issues) | 4 | 0 (PR #3, overall) | 4 (PR #5, overall; cargado a mano desde la interfaz de Sonar (paso 7, aclaración del 2026-10-28)) | 0 (PR #7, API de Sonar; `salidas/paso-8-hito3-sonar-pr.json`, overall) | 0 (PR #8, API de Sonar; `salidas/paso-9-hito4-sonar-pr.json`, overall) | 4 (`salidas/paso-10-sonar-final.json`, rama `feat/indicador_calidad`, overall): los 2 avisos de clippy de la línea base, cada uno contado en lib y lib test |
| Deuda técnica | 20 min | 0 min (PR #3, overall; `sqale_index` 0) | | | | 20 min (`sqale_index` 20) (`salidas/paso-10-sonar-final.json`, rama `feat/indicador_calidad`, overall) |
| Cobertura | 35.4 % | 37.7 % (PR #3, overall) | 42.2 % (PR #5, overall; cargado a mano desde la interfaz de Sonar (paso 7, aclaración del 2026-10-28)) | 46.9 % (PR #7, API de Sonar; `salidas/paso-8-hito3-sonar-pr.json`, overall: solo archivos del PR) | 49.0 % (PR #8, API de Sonar; `salidas/paso-9-hito4-sonar-pr.json`, overall: solo archivos del PR) | 49.0 % (`salidas/paso-10-sonar-final.json`, rama `feat/indicador_calidad`, overall) |
| Duplicación | 2.7 % | 2.6 % (PR #3, overall) | 2.0 % (PR #5, overall; cargado a mano desde la interfaz de Sonar (paso 7, aclaración del 2026-10-28)) | 1.9 % (PR #7, API de Sonar; `salidas/paso-8-hito3-sonar-pr.json`, overall) | 1.8 % (PR #8, API de Sonar; `salidas/paso-9-hito4-sonar-pr.json`, overall) | 1.8 % (`salidas/paso-10-sonar-final.json`, rama `feat/indicador_calidad`, overall) |
| Complejidad cognitiva | 2429 | 49 (PR #3, overall: solo archivos del PR) | | | | 2470 (`salidas/paso-10-sonar-final.json`, rama `feat/indicador_calidad`, overall) |
| Líneas de código | 11213 | 615 (PR #3, overall: solo archivos del PR) | | | 1702 (PR #8, API de Sonar; `salidas/paso-9-hito4-sonar-pr.json`, `ncloc`, overall: solo archivos del PR) | 13348 (`ncloc`) (`salidas/paso-10-sonar-final.json`, rama `feat/indicador_calidad`, overall) |
| Quality Gate (Sonar way) | Not computed (primer análisis, sin código nuevo) | OK (aprobado), PR #3 | Passed (aprobado), PR #5 (informado por el usuario) | OK (aprobado), PR #7 (API de Sonar) | OK (aprobado), PR #8 (API de Sonar) | OK (aprobado), rama `feat/indicador_calidad`, versión `0.2.0-call-quality` (API de Sonar) |
| Issues totales (overall) | no registrado | 0 (`violations`) | 4 (PR #5; suma de 0 / 0 / 4, cargado a mano desde la interfaz de Sonar (paso 7, aclaración del 2026-10-28)) | 0 (PR #7; suma de 0 / 0 / 0 de `software_quality_*_issues`) | 0 (PR #8; suma de 0 / 0 / 0 de `software_quality_*_issues`) | 4 (suma de 0 / 0 / 4 de `software_quality_*_issues`) |
| Rating de Reliability / Security / Maintainability / Security review (overall) | no registrado | A / A / A / A (1.0 en los cuatro) | | | | |
| Código nuevo: issues nuevos | no registrado | 0 (`new_violations`) | 0 (PR #5; suma de los 0 / 0 / 0 informados por el usuario; confirmado por el usuario (paso 7, aclaración del 2026-10-28): el 0 / 0 / 4 es el total, no el código nuevo) | 0 (PR #7, `new_violations`) | 0 (PR #8, `new_violations`) | |
| Código nuevo: issues de Reliability / Security / Maintainability | no registrado | no disponible / no disponible / no disponible (la API no devolvió esas métricas; `new_code_smells` tampoco disponible) · deducido: 0 / 0 / 0, porque `new_violations` = 0 (paso 6, aclaración) | 0 / 0 / 0 (PR #5, informado por el usuario; confirmado por el usuario (paso 7, aclaración del 2026-10-28): es el código nuevo; el total es 0 / 0 / 4) | | | |
| Código nuevo: cobertura | no registrado | 99.69 % (`new_coverage` 99.68652…) | 91.1 % (PR #5, cargado a mano desde la interfaz de Sonar (paso 7, aclaración del 2026-10-28); el 42.2 % que estaba acá es la cobertura overall) | 94.9 % (PR #7, `new_coverage` 94.935…) | 94.4 % (PR #8, `new_coverage` 94.370…) | 93.4 % (`new_coverage` 93.428…; código nuevo desde la versión 0.1.0-baseline) |
| Código nuevo: duplicación | no registrado | 0.0 % | 0.5 % (PR #5, cargado a mano desde la interfaz de Sonar (paso 7, aclaración del 2026-10-28); el 2.0 % que estaba acá es la duplicación overall) | 0.0 % (PR #7, `new_duplicated_lines_density`) | 0.0 % (PR #8, `new_duplicated_lines_density`) | 0.2 % (condición `new_duplicated_lines_density` del QG) |
| Código nuevo: líneas nuevas | no registrado | 550 | | | | |
| Código nuevo: deuda nueva | no registrado | 0 min (`new_technical_debt` 0) | | | | |
| Código nuevo: hotspots nuevos | no registrado | 0 | 0 (PR #5, informado por el usuario) | | | |
| QG: Reliability rating en código nuevo (error si > 1) | no registrado | OK · 1 (A) | | | OK · 1 (A) (PR #8) | OK · 1 (A) |
| QG: Security rating en código nuevo (error si > 1) | no registrado | OK · 1 (A) | | | OK · 1 (A) (PR #8) | OK · 1 (A) |
| QG: Maintainability rating en código nuevo (error si > 1) | no registrado | OK · 1 (A) | | | OK · 1 (A) (PR #8) | OK · 1 (A) |
| QG: cobertura en código nuevo (error si < 80) | no registrado | OK · 99.7 | | | OK · 94.4 (PR #8) | OK · 93.4 |
| QG: duplicación en código nuevo (error si > 3) | no registrado | OK · 0.0 | | | OK · 0.0 (PR #8) | OK · 0.2 |
| QG: hotspots revisados en código nuevo (error si < 100) | no registrado | OK · 100.0 | | | OK · 100.0 (PR #8) | OK · 100.0 |

### Costo por hito (pasos 6 a 9)
| Hito | Sesiones | Tiempo de sesión | Tiempo total | Costo (USD) | Tokens | Input | Output | Cache write | Cache read | Total tokens | Modelo | Líneas +/- |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Hito 1 (paso 6) | 2: `949db29a` (cortada por la VM) y `8fe1408a` | tramo del hito en `949db29a`: 1 h 34 min 48 s (23:31:55 a 01:06:43) · en `8fe1408a`: 48 min 4 s (01:09:07 a 01:57:11) (paso 6, aclaración del 2026-10-28) · antes: sesión 1: 1 h 41 min 37 s (23:25:08 a 01:06:45, según su `.jsonl`; `ccusage session` no informa duración) · sesión 2: 51 min 59 s de reloj (`/usage`) | 2 h 27 min (23:31:55 a 01:58:26, de `/opsx:explore` a la creación del PR #3) (paso 6, aclaración del 2026-10-28) · antes: 1 h 50 min (23:25 a 01:15; informado por el usuario) | ≈ 12,61 (ccusage, tramo 23:31:55 a 01:58:26: 6,88 + 5,73, estimación prorrateada por tokens con error de hasta 0,12) · referencia: sesiones completas 15,08 según ccusage (7,46 + 7,62) (paso 6, aclaración del 2026-10-28) · antes: 13,91 (sesión 1: 7,46 según `ccusage`; sesión 2: 6,45 según `/usage`; `ccusage` da 6,09 para la sesión 2) · oficial: 6,45 de `/usage` para la sesión 2; la sesión 1 solo tiene `ccusage` y es una estimación que puede quedar por debajo (paso 6, cierre del hito) | tramo 23:31:55 a 01:58:26, sumado de los `.jsonl` de las dos sesiones (con la sesión entera coincide con ccusage) (paso 6, aclaración del 2026-10-28) · antes: sesión 1 (`ccusage`): 200 de entrada y 103 522 de salida (más 229 824 de escritura y 17 772 721 de lectura de caché; total 18 106 267) · sesión 2 (`/usage`, Opus): 27,1k de entrada, 76,5k de salida, 13,5M de lectura de caché y 288,4k de escritura de caché | 338 | 175 084 | 435 525 | 28 697 226 | 29 308 173 | claude-opus-5-5 | +3669 / −2 (PR #3, `gh pr list`) |
| Hito 2 (paso 7) | 2: `0c101b00` y `7edc576d` | tramo del hito en `0c101b00`: 2 h 19 min 49 s (08:37:19 a 10:57:08; la sesión va de 08:26:30 a 10:57:14) · en `7edc576d`: 56 min 16 s (10:58:32 a 11:54:48; la sesión sigue hasta las 13:26:23) | 3 h 19 min (08:37:19 a 11:56:09, de `/opsx:explore` a la creación del PR #5; antes 2 h 40 min, de 08:20 a 11:00) (paso 7, aclaración del 2026-10-28) | ≈ 19,86 (ccusage, tramo 08:37:19 a 11:56:09: 12,42 + 7,44, estimación prorrateada por tokens con error de hasta 0,12; antes 16) · referencia: sesiones completas 21,94 según ccusage y ≈ 24 según `/usage` (paso 7, aclaración del 2026-10-28) | tramo 08:37:19 a 11:56:09, sumado de los `.jsonl` de las dos sesiones (con la sesión entera coincide con ccusage) (paso 7, aclaración del 2026-10-28) | 442 | 270 761 | 627 323 | 48 304 479 | 49 203 005 | claude-opus-5-5 | +3828 / −357 (PR #5, `gh pr view 5`) |
| Hito 3 (paso 8) | 2: `a4e9fd82` y `b2473da9` | tramo del hito en `a4e9fd82`: 1 h 56 min 50 s (21:25:29 a 23:22:19; la sesión va de 21:06:43 a 23:22:20) · en `b2473da9`: 1 h 38 min 26 s (23:24:17 a 01:02:43; la sesión sigue hasta las 01:08:27) | 3 h 37 min (21:25:29 a 01:02:46, de `/opsx:explore` a la creación del PR #7) | ≈ 18,37 (ccusage, tramo 21:25:29 a 01:02:46: 12,12 + 6,25, estimación prorrateada por tokens) · referencia: sesiones completas 19,36 según ccusage (12,94 + 6,42) (`salidas/paso-8-hito3-ccusage-session.txt`) | tramo 21:25:29 a 01:02:46, sumado de los `.jsonl` de las dos sesiones (con la sesión entera coincide con ccusage) | 416 | 234 441 | 722 244 | 40 163 665 | 41 120 766 | claude-opus-5-5 | +4026 / −160 (PR #7, `gh pr view 7`) |
| Hito 4 (paso 9) | 2: `3fc8772d` y `228c841a` | tramo del hito en `3fc8772d`: 2 h 41 min 17 s (20:21:49 a 23:03:06; la sesión va de 20:01:40 a 23:03:08) · en `228c841a`: 52 min 8 s (23:04:59 a 23:57:07; la sesión sigue después del PR) | 3 h 43 min 36 s (2026-10-29 20:21:47 a 2026-10-30 00:05:23, de `/opsx:explore` a la creación del PR #8) | ≈ 22,08 (ccusage, tramo 20:21:47 a 00:05:23: 16,92 + 5,16, estimación prorrateada por tokens) · referencia: sesiones completas 23,67 según ccusage (17,51 + 6,17; la de `228c841a` medida a las 00:10, con la sesión abierta) (`salidas/paso-9-hito4-ccusage-session.txt`) | tramo 20:21:47 a 00:05:23, sumado de los `.jsonl` de las dos sesiones y del subagente del `/code-review` (con la sesión entera coincide con ccusage) | 504 | 295 437 | 621 001 | 56 417 472 | 57 334 414 | claude-opus-5-5 | +3349 / −48 (PR #8, `gh pr view 8`) |
| **Total (pasos 6 a 9)** | 8 (2 por hito) | — | ≈ 13 h 06 min (13 h 06 min 14 s: suma de los tramos explore → PR de cada hito, 2:26:31 + 3:18:50 + 3:37:17 + 3:43:36; con los tiempos redondeados de la columna, 13 h 06 min 36 s) (paso 10) | ≈ 72,92 (12,61 + 19,86 + 18,37 + 22,08, suma de las estimaciones de cada hito) (paso 10) | suma de las cuatro filas | 1 700 | 975 723 | 2 406 093 | 173 582 842 | 176 966 358 | claude-opus-5-5 | +14 872 / −567 (suma de los PR #3, #5, #7 y #8) |

### Prueba manual (paso 9)
| Perfil de red | Cliente A | Cliente B | Observaciones |
|---|---|---|---|
| `clean` (task 5.1) | "Buena" en menos de 5 s | "Buena" en menos de 5 s | Como se esperaba (informado por el usuario). Pérdida, jitter y RTT del detalle: no registrados |
| `4g-bad`, 8 % / 120 ms / 40 ms (task 5.2) | "Regular" o "Mala" | "Regular" o "Mala" | Como se esperaba (informado por el usuario); no se anotó cuál de los dos niveles. Valores del detalle: no registrados |
| `extreme`, 20 % / 200 ms / 50 ms (task 5.3) | "Mala" | "Mala" | Como se esperaba (informado por el usuario). Valores del detalle: no registrados |
| vuelta a `clean` (task 5.4) | "Buena" después de 3 reportes | "Buena" después de 3 reportes | Como se esperaba (informado por el usuario) |
| cliente cerrado sin colgar (task 5.5) | — | "Sin datos" a los 5 s | Como se esperaba (informado por el usuario). No se indicó si se cortó la red o se mató el proceso, ni qué cliente se cerró |
| llamada nueva (task 5.6) | "Sin datos" al arrancar | "Sin datos" al arrancar | Como se esperaba (informado por el usuario) |
| BYE del par, W1 (task 5.7) | cuelga | se cierra la llamada, se detiene la cámara, estado "Peer … finalizó la llamada" | Como se esperaba (informado por el usuario). Logs: `logs/5_client.txt` `[RTCP] Enviando Bye` (00:47:03 UTC); `logs/6_client.txt` `[VideoScreen] Recibido BYE de 2210347253` y `thread camara finalizado` (00:47:04 UTC) |
| detalle y controles, S3 (task 5.8) | el detalle no llega a los controles; controles OK | ídem | Como se esperaba (informado por el usuario), también al achicar la ventana |
| vuelta a la lista de usuarios (task 5.9) | por "Finalizar llamada" | por BYE del par | Como se esperaba (informado por el usuario) |
| `4g-bad`, repetida en VirtualBox (task 5.2; aclaración del 2026-10-29) | Envío video Sin datos · Envío audio Mala, 5,5 %, 4770 ms, RTT — · Recepción video Sin datos · Recepción audio Mala, 8,2 %, 5498 ms, RTT — | Envío video Mala, 0,0 %, 345 ms, RTT 375 ms · Envío audio Mala, 2,3 %, 3994 ms, RTT — · Recepción video Sin datos · Recepción audio Mala, 0,0 %, 3386 ms, RTT — | Medido en VirtualBox, una sola webcam (A sin cámara). "Mala": dentro de lo esperado ("Regular" o "Mala") |
| `extreme`, repetida en VirtualBox (task 5.3; aclaración del 2026-10-29) | Envío video Sin datos · Envío audio Mala, 18,4 %, 3273 ms, — · Recepción video Sin datos · Recepción audio Mala, 25,4 %, 4413 ms, — | Envío video Mala, 0,0 %, 345 ms, RTT 424 ms · Envío audio Mala, 16,8 %, 3775 ms, — · Recepción video Sin datos · Recepción audio Mala, 18,0 %, 4540 ms, — | Medido en VirtualBox. "Mala": como se esperaba |
| `clean`, repetida en VirtualBox (tasks 5.1 y 5.4; aclaración del 2026-10-29) | Envío video Sin datos · Envío audio Mala, 0,0 %, 946 ms, — · Recepción video Sin datos · Recepción audio Mala, 0,0 %, 946 ms, — | Envío video Mala, 0,0 %, 345 ms, RTT 2 ms · Envío audio Mala, 0,0 %, 948 ms, — · Recepción video Sin datos · Recepción audio Mala, 0,0 %, 947 ms, — | Medido en VirtualBox. **No cumplido**: "Mala" en vez de "Buena", por el jitter inflado por `advance_timestamp`. Corrige las filas de `clean` y de vuelta a `clean` de arriba |

### Comparación final (paso 10)
| Métrica | Línea base 0.1.0 | Final 0.2.0 | Diferencia | Fuente |
|---|---|---|---|---|
| Quality Gate (Sonar way) | Not computed (primer análisis, sin código nuevo) | OK (6 condiciones en OK) | aprobado | `salidas/paso-10-sonar-final.json` |
| Reliability issues | 0 | 0 | 0 | ídem |
| Security issues | 0 | 0 | 0 | ídem |
| Maintainability issues | 4 | 4 | 0 (los mismos 4: los 2 avisos de clippy de la línea base, contados en lib y lib test) | ídem (`issues_abiertos`) |
| Security hotspots | 0 | 0 | 0 | ídem |
| Deuda técnica (min) | 20 | 20 | 0 | ídem (`sqale_index`) |
| Cobertura (Sonar, overall) | 35.4 % | 49.0 % | +13.6 pp | ídem |
| Cobertura del código nuevo | — | 93.4 % | — (umbral del QG: 80 %) | ídem (`new_coverage` 93.428…) |
| Duplicación | 2.7 % | 1.8 % | −0.9 pp | ídem |
| Complejidad cognitiva | 2429 | 2470 | +41 (+1,7 %) | ídem |
| Líneas de código (`ncloc`) | 11 213 | 13 348 | +2135 (+19,0 %) | ídem |
| Complejidad cognitiva por línea (`cognitive_complexity` / `ncloc`) | 0,2166 (2429 / 11 213) | 0,1850 (2470 / 13 348) | −0,0316 (−14,6 %) | calculado |
| Tests (`cargo test`) | 107 | 170 (167 lib + 3 integración) | +63 (37 de ellos son `calidad_`) | `salidas/linea_base/02b-cargo-test-reintento.txt` y `salidas/paso-10-controles.txt` |
| Avisos de `cargo clippy --all-targets` | 2 | 2 (los mismos) | 0 | `salidas/linea_base/04-cargo-clippy.txt` y `salidas/paso-10-controles.txt` |
| Errores de Valgrind | 0 | 0 (lib y `calidad_integracion`) | 0 | `salidas/linea_base/07-cargo-valgrind-test-lib.txt` y `salidas/paso-10-controles.txt` |
| Cobertura de líneas local (`cargo llvm-cov --lib`) | 34.99 % | 48.58 % | +13.59 pp | `salidas/linea_base/08-cargo-llvm-cov-lib.txt` y `salidas/paso-10-controles.txt` |
| Costo total de los 4 hitos (USD) | — (estimado: 65 a 77) | ≈ 72,92 | dentro del rango, 4,08 por debajo del máximo | fila Total de "Costo por hito" |
| Tiempo total, explore → PR | — (estimado: 10 a 11,5 h) | ≈ 13 h 06 min (13 h 06 min 14 s) | 1 h 36 min (14 %) por encima del máximo | ídem |
| Líneas agregadas / borradas (`git diff main --shortstat`) | — | 136 archivos, +33 600 / −475 (antes de este commit) | solo `src/` y `tests/` contra `v0.1.0-baseline`: 16 archivos, +3532 / −474 | `git diff main --shortstat` y `salidas/paso-10-controles.txt` |
