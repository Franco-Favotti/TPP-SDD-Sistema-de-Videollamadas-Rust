---
name: roomrtc-bitacora
description: Registra el experimento de RoomRTC en docs/experimento/bitacora.md agregando una entrada al final de la sección Entradas (fecha, paso, título, Pedido, Prompt o spec, Resultado, Intervenciones, Commit / PR) y cargando los números medidos en las tablas de la sección Mediciones, con prompts textuales y salidas reales. Usala al terminar un paso del plan o una etapa de un hito, o cuando el usuario pida "registrá en la bitácora". Nunca borra ni reescribe entradas anteriores.
---

# Bitácora del experimento de RoomRTC

## Antes de escribir

1. Leé `docs/experimento/bitacora.md` completo. El formato lo define el
   archivo: copiá la estructura de la última entrada de la sección "Entradas"
   (encabezado, orden de los campos, estilo) y las columnas de las tablas de
   la sección "Mediciones".
2. Si el archivo no existe, o le falta la sección "Entradas" o "Mediciones",
   no lo crees ni lo reestructures por tu cuenta: avisale al usuario y
   preguntale cómo seguir.
3. Identificá qué paso del plan o qué etapa del hito se está registrando. Si
   no está claro, preguntalo.

## La entrada

Agregala al final de la sección "Entradas", después de la última entrada
existente, con estos campos en este orden:

- **Fecha**: la fecha de hoy (AAAA-MM-DD), salvo que el usuario indique otra.
- **Paso**: el identificador del paso del plan o de la etapa del hito.
- **Título**: una frase corta que describa el paso.
- **Pedido**: qué se pidió, en una o dos frases.
- **Prompt o spec**:
  - Prompts: copiá cada prompt del usuario textual, en un bloque de código,
    sin resumirlo, corregirlo, traducirlo ni reformatearlo (incluidas las
    erratas). Si hubo varios, van todos, en orden.
  - Si un prompt no está en la conversación (por ejemplo, fue de otra
    sesión), no lo reconstruyas: pedíselo al usuario y, hasta tenerlo,
    marcalo "pendiente".
  - Spec de OpenSpec: poné la ruta del change (por ejemplo,
    `openspec/changes/<change>/`) y un resumen de sus requisitos, leído de
    los archivos del change, no de memoria.
- **Resultado**: qué quedó hecho, con los datos verificados (salidas de
  comandos, tests, build). Si algo falló o quedó a medias, decilo.
- **Intervenciones**: cada vez que el usuario corrigió, rechazó o completó el
  trabajo a mano, o tuvo que aclarar algo. Si no hubo, "ninguna".
- **Commit / PR**: hash corto del commit y número o link del PR, sacados de
  `git log` / `gh`. Si todavía no hay, "pendiente".

## Mediciones

- Cada número va en la tabla de la sección "Mediciones" que corresponda,
  respetando sus columnas y unidades, y referenciando el paso de la entrada.
- Los números salen de la salida real de un comando corrido en esta sesión
  (tiempos, cobertura, cantidad de tests, warnings, etc.), nunca estimados ni
  redondeados de memoria.
- Si ninguna tabla corresponde a un número, no inventes una tabla nueva:
  preguntale al usuario.
- Las salidas largas (más de unas 20 líneas) se guardan completas en
  `docs/experimento/salidas/` con un nombre que identifique el paso y el
  comando (por ejemplo, `paso-03-cargo-llvm-cov.txt`). En la bitácora va la
  ruta del archivo y solo las líneas relevantes.

## No inventar

- Lo que no sepas o no puedas verificar se marca "pendiente" en el campo o
  en la celda correspondiente.
- Al terminar, decile al usuario qué quedó "pendiente" y qué dato hace falta
  para completarlo.

## No tocar lo anterior

- Nunca borres, reescribas, reordenes ni "corrijas" entradas o filas de
  mediciones anteriores, aunque tengan errores o datos pendientes.
- Si una entrada anterior tiene un error, o un dato pendiente que ahora se
  conoce, agregá una entrada nueva que lo aclare y referencie la original, o
  preguntale al usuario si quiere editarla él.
- Usá ediciones que solo agreguen texto (insertar después de la última
  entrada o fila); nunca reescribas el archivo entero.

## Al terminar

Mostrale al usuario la entrada agregada, las filas nuevas de Mediciones, los
archivos creados en `docs/experimento/salidas/` y la lista de "pendientes".
