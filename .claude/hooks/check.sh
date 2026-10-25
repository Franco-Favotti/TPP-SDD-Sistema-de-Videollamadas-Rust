#!/usr/bin/env bash
# Hook Stop: no deja que Claude termine el turno con tests rotos o errores de Clippy.
input=$(cat)
# Si este turno ya continúa por el mismo hook, no volver a bloquear (evita bucles).
[ "$(echo "$input" | jq -r '.stop_hook_active')" = "true" ] && exit 0
cd "$CLAUDE_PROJECT_DIR" || exit 0
mkdir -p logs     # evita la carrera de Logger::new al crear logs/

# Fase roja de un hito: los tests calidad_ tienen que fallar, así que no se exigen.
skip=()
[ -f .claude/fase-roja ] && skip=(-- --skip calidad_)

if ! out=$(cargo test --quiet "${skip[@]}" 2>&1); then
  echo "Hay tests en rojo. Corregilos antes de terminar:" >&2
  echo "$out" | tail -40 >&2
  exit 2
fi
if ! out=$(cargo clippy --all-targets --quiet 2>&1); then
  echo "cargo clippy falló:" >&2
  echo "$out" | tail -40 >&2
  exit 2
fi
exit 0