#!/usr/bin/env bash
# bajar-analisis.sh <tag> [carpeta-destino]
# Espera que termine el workflow "calidad" del tag y baja sus reportes del Release.
# Destino por defecto: $CALIDAD_DEST/<tag>, o reportes-calidad/<tag> si no está definida.
# Funciona desde cualquier repo de GitHub que tenga el workflow. Requiere gh autenticado.
set -euo pipefail

TAG="${1:?uso: bajar-analisis.sh <tag> [carpeta-destino]}"
DEST="${2:-${CALIDAD_DEST:-reportes-calidad}/$TAG}"
WORKFLOW="${CALIDAD_WORKFLOW:-calidad.yml}"

# El workflow puede tardar unos segundos en aparecer después del push.
RUN_ID=""
for i in $(seq 1 12); do
  RUN_ID=$(gh run list --workflow "$WORKFLOW" --branch "$TAG" --limit 1 --json databaseId -q '.[0].databaseId' 2>/dev/null || true)
  [ -n "$RUN_ID" ] && break
  sleep 5
done
if [ -z "$RUN_ID" ]; then
  echo "No hay corrida de $WORKFLOW para $TAG (¿subiste el tag? ¿el workflow está en la rama principal?)" >&2
  exit 1
fi

echo "Esperando la corrida $RUN_ID ($(gh run view "$RUN_ID" --json url -q .url))"
ESTADO=0
gh run watch "$RUN_ID" --exit-status > /dev/null || ESTADO=$?
[ $ESTADO -eq 0 ] || echo "El workflow terminó con error. Igual bajo lo que haya."

mkdir -p "$DEST"
if ! gh release download "$TAG" --dir "$DEST" --clobber; then
  echo "No hay reportes publicados para $TAG" >&2
  exit 1
fi

echo
cat "$DEST/$TAG-resumen.txt" 2>/dev/null || true
echo
echo "Reportes en $DEST:"
ls -1 "$DEST"
exit $ESTADO
