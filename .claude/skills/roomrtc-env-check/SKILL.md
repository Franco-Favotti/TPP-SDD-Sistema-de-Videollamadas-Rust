---
name: roomrtc-env-check
description: Verifica que el entorno de desarrollo de RoomRTC cumpla los requisitos de docs/setup/entorno.md (paquetes del sistema, toolchain de Rust, herramientas de cargo, Node.js y OpenSpec) usando solo comandos de verificación, y reporta una tabla requisito / estado / evidencia. Usala antes de empezar a trabajar en el repo, al cambiar de máquina o cuando la compilación falle por herramientas faltantes. Nunca instala nada.
---

# Verificación del entorno de RoomRTC

## Fuente única

Los requisitos y los comandos de verificación están en `docs/setup/entorno.md`
(secciones "Requisitos" y "Verificación"). Leé ese archivo en cada ejecución y
usá exactamente los comandos de la sección "Verificación". No uses comandos
recordados de una ejecución anterior ni los copies a esta skill: si el doc
cambia, la verificación cambia con él.

## Cómo correr cada comando

Antes de cada comando cargá el entorno y desactivá la autoinstalación de
toolchains de rustup, en la misma invocación de shell:

```bash
source "$HOME/.cargo/env" ; source "$HOME/.nvm/nvm.sh" ; export RUSTUP_AUTO_INSTALL=0 ; <comando>
```

- Corré los comandos desde la raíz del repo, para que rustup respete
  `rust-toolchain.toml`.
- Si un `source` falla porque el archivo no existe, eso es evidencia (por
  ejemplo, rustup o nvm no están instalados): registralo y seguí con el resto.
- Guardá la salida real y el código de salida de cada comando.
- `cargo build` solo compila en `target/`; no instala nada y se puede correr.

## Reporte

Mostrá una tabla con una fila por requisito (R1, R2, ...) de la sección
"Requisitos" (si un requisito tiene varias partes, podés usar una fila por
parte):

| Requisito | Estado | Evidencia |
|---|---|---|

- **Estado**: ✅ cumplido, ❌ falta, ⚠️ parcial o dudoso (por ejemplo, una
  versión menor a la pedida o una salida que no prueba lo que dice).
- **Evidencia**: el comando y la parte relevante de su salida real, sin
  inventarla ni resumirla al punto de perder la versión.
- Si un requisito no tiene comando en "Verificación", marcalo ⚠️, decí que el
  doc no lo verifica y sugerí agregar un comando.
- Agregá una fila para `cargo build`, con las últimas líneas de la salida.

## Nunca instalar

Esta skill solo verifica. No corras `apt`, `rustup toolchain install`,
`rustup component add`, `cargo install`, `nvm install`, `npm install -g` ni
nada que instale o cambie la configuración (tampoco `rustup default`).

Si falta algo:
1. Indicá el comando exacto para instalarlo.
2. Preguntá si querés que lo corra antes de hacerlo.
3. Si necesita sudo (por ejemplo, los paquetes de R1), no lo corras: pedile al
   usuario que lo ejecute (puede usar `! <comando>` en el prompt).
