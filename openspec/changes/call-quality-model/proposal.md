# Proposal

## Why

El indicador de calidad de la llamada (`docs/feature/spec_indicador_calidad.md`) necesita reglas
de cálculo y de clasificación que hoy no existen: la pérdida solo se ve como un número de 0 a 255,
nadie calcula el RTT y la pérdida no se mide por intervalo. Este change es el Hito 1: deja esa
lógica como código puro y testeable, sin red, hilos ni UI, para que los Hitos 2 (motor RTCP) y 3
(interfaz) solo la conecten.

## What Changes

- Nuevo módulo `src/client/call/quality.rs` con:
  - conversión de `fraction_lost` a porcentaje (R3) y de jitter en ticks RTP a ms según el reloj
    del medio (R14: 90 kHz video, 48 kHz audio);
  - cálculo de RTT desde LSR, DLSR y la llegada en NTP compacto, sin dato cuando LSR es 0 (R4),
    con tolerancia de 1 ms para negativos por redondeo;
  - validación de la muestra con un error tipado `QualityError` (R5);
  - clasificación en Buena / Regular / Mala por la peor métrica, con límites exactos (R1, R2);
  - combinación de los dos sentidos tomando el peor (R1);
  - seguimiento del nivel en el tiempo: baja inmediata, subida tras 3 muestras seguidas del mismo
    nivel mejor, y "Sin datos" a los 5 s sin reportes (R6, R7), con el reloj como parámetro;
  - umbrales inyectables (`QualityThresholds`) y constantes públicas de producción.
- En `src/client/rtcp/packet.rs`, una función pura de pérdida por intervalo (RFC 3550 A.3, R8),
  sin cambiar `calc_fraction_lost` ni el armado de los RR. Se conecta en el Hito 2.
- Tests `calidad_1_1` a `calidad_1_14`, uno por criterio del Hito 1 de
  `docs/feature/test_aceptacion_calidad.md`.

Sin cambios de comportamiento observables en la aplicación: nada llama todavía al módulo nuevo.
Hasta el Hito 2, el evento `RtcpStats` sigue convirtiendo a ms con 90 kHz el jitter que el par
informa sobre nuestro audio; R14 se aplica ahí.

## Capabilities

### New Capabilities
- `call-quality`: cómo se miden, validan y clasifican las métricas de calidad de la llamada
  (pérdida, jitter, RTT), y cómo evoluciona el nivel del indicador en el tiempo.

### Modified Capabilities
<!-- Ninguna: rtcp-statistics no cambia en este hito. El uso de la pérdida por intervalo en los RR
     y la separación de remote_stats (R8, R9) se especifican en el change del Hito 2. -->

## Impact

- Código nuevo: `src/client/call/quality.rs` y su registro en `src/client/call/mod.rs`.
- Código agregado: una función y sus tests en `src/client/rtcp/packet.rs`.
- Sin cambios en `src/server/`, en el formato de RTCP en el cable, en hilos, sockets ni UI.
- Sin dependencias nuevas.
