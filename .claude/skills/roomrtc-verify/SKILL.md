---
name: roomrtc-verify
description: Verifica un cambio de RoomRTC antes de darlo por terminado. Usar al terminar una tarea o un hito.
---

# Verificación de un cambio de RoomRTC

Esta skill solo verifica: no edita código, tests ni configuración para que algo pase.
Si algo falla, se reporta como falla.

## 0. Preparar

- Identificá el hito (N) que se está cerrando. Sale del pedido, del change activo en
  `openspec/changes/` o de los tests `calidad_` que tocó el diff. Si no está claro,
  preguntalo.
- Definí la base del diff. Para una tarea, es el commit donde empezó (si no se sabe,
  `HEAD` más los cambios sin commitear). Para un hito, el último tag o commit del hito
  anterior; si no hay, `v0.1.0-baseline`. Decí cuál usaste.
- Cada comando de cargo se corre desde la raíz del repo, así:

  ```bash
  source "$HOME/.cargo/env" ; export RUSTUP_AUTO_INSTALL=0 ; mkdir -p logs ; <comando>
  ```

  `mkdir -p logs` evita la carrera de `Logger::new` al crear `logs/`.

## 1. Comandos

Corré cada uno, guardá la salida completa y el código de salida:

```bash
cargo test
cargo clippy --all-targets
cargo fmt --all -- --check
```

- `cargo test`: tomá la línea `test result:` de cada binario de test (pasan, fallan,
  ignorados).
- `cargo clippy --all-targets`: contá los avisos y comparalos con la línea base: 2 avisos,
  `for_kv_map` en `video_jitter_buffer.rs` y `unnecessary_sort_by` en `ice/agent.rs`.
  Cualquier aviso nuevo es una falla.
- `cargo fmt --all -- --check`: pasa solo con exit 0 y sin diferencias.

## 2. Leer el diff

```bash
git diff --stat <base>
git diff <base>
git status --short
```

Leé el diff completo, incluidos los archivos nuevos sin seguimiento (leelos directamente).
Anotá qué archivos de `src/` cambian y si alguno está fuera de lo que pedía la tarea.

## 3. Tests existentes: ninguno debilitado, salteado ni borrado

Llamamos "test existente" a todo test que no se llama `calidad_*`. La lista de la línea
base son los 107 nombres de `docs/experimento/salidas/linea_base/02b-cargo-test-reintento.txt`.

1. **Borrados o renombrados:** cada nombre de la línea base sigue en
   `cargo test -- --list`.

   ```bash
   tmp=$(mktemp -d)
   grep -E '^test .* \.\.\. ok$' docs/experimento/salidas/linea_base/02b-cargo-test-reintento.txt | cut -d' ' -f2 | sort > "$tmp/base.txt"
   wc -l < "$tmp/base.txt"                    # debe dar 107
   cargo test -- --list 2>/dev/null | grep ': test$' | sed 's/: test$//' | grep -v '^calidad_\|::calidad_' | sort > "$tmp/actual.txt"
   comm -23 "$tmp/base.txt" "$tmp/actual.txt"   # faltantes: debe salir vacío
   ```
2. **Salteados:** no hay `#[ignore]` nuevo (`git diff <base> | grep -n '^+.*#\[ignore'`
   sale vacío), y `cargo test -- --list --ignored` no lista ningún test de la línea base.
3. **Debilitados:** en el diff de los módulos `#[cfg(test)]`, revisá cada línea quitada o
   cambiada de un test existente. Hay que marcar:
   - un `assert!`/`assert_eq!`/`assert_ne!` quitado;
   - un valor esperado distinto;
   - un `assert_eq!` reemplazado por un `assert!` más laxo;
   - un `#[should_panic]` agregado o quitado;
   - un `return`, un `if` o un `match` que evite la verificación;
   - un `.is_ok()`/`.is_err()` que reemplace una comparación de valor;
   - un cambio en un helper o fixture de test que cambie lo que se compara.

   Comando de partida: `git diff <base> -- src | grep -nE '^-.*(assert|#\[test\]|should_panic)'`.
   Cada cambio a un test existente se reporta con archivo y línea, aunque parezca
   inofensivo, y se explica si debilita o no.

## 4. Tests `calidad_` del hito

```bash
cargo test calidad_<N>_ -- --list
cargo test calidad_<N>_
```

- Compará contra los criterios N.M del hito en `docs/feature/test_aceptacion_calidad.md`:
  cada criterio tiene que tener un test `calidad_<N>_<M>_<descripcion>`.
- Reportá los criterios sin test, los tests sin criterio y los nombres que no siguen
  `calidad_[0-9]+_[0-9]+_[a-z0-9_]+`.
- Indicá si cada test pasa o falla, según la salida.

## 5. Reporte

Empezá con un veredicto de una línea: "listo para cerrar" solo si todo dio ✅; si no,
"no está listo" y por qué. Después:

| Verificación | Estado | Evidencia |
|---|---|---|
| `cargo test` | ✅/❌ | línea `test result:` real y exit code |
| `cargo clippy --all-targets` | ✅/❌ | cantidad de avisos y los nuevos (archivo:línea, lint) |
| `cargo fmt --all -- --check` | ✅/❌ | exit code y archivos con diferencias |
| Tests existentes borrados | ✅/❌ | salida de `comm` (vacía o nombres) |
| Tests salteados (`#[ignore]`) | ✅/❌ | salida de los greps y de `--ignored` |
| Tests debilitados | ✅/⚠️/❌ | cada cambio con archivo:línea |
| Tests `calidad_<N>_*` | ✅/❌ | lista con pasa/falla por criterio N.M |

- La evidencia se copia de la salida real, sin resumirla hasta perder los números ni
  inventarla. Si un comando no se pudo correr, el estado es ❌ y la evidencia es el error.
- Las salidas largas se resumen en la tabla y se muestran completas si el usuario las pide.
- Si la tarea se va a registrar en la bitácora, la skill `roomrtc-bitacora` puede guardar
  estas salidas en `docs/experimento/salidas/`.

## 6. `test_credentials.csv` después de los tests

Los tests de `src/server/storage.rs` borran y reescriben `test_credentials.csv`, y el
resultado depende de qué test corre último. Es un defecto preexistente de los tests del
servidor, fuera del alcance de la feature.

```bash
git status --short -- test_credentials.csv
```

- Si sale vacío, no hay nada que avisar.
- Si sale ` M` (modificado) o ` D` (borrado), agregá al final del reporte un aviso con esa
  línea y sugerí restaurarlo con `git restore test_credentials.csv`. No lo restaures vos
  (esta skill no edita archivos) y no lo cuentes como falla del cambio: el veredicto no
  cambia.
