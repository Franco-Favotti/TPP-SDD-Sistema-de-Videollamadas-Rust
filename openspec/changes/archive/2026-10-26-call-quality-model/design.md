# Design

## Context

Ver `proposal.md` (Why). Estado actual relevante (ver también `openspec/specs/rtcp-statistics/`):

- `src/client/call/` tiene `call_session.rs`, `rtc_engine.rs` y los jitter buffers; no hay nada
  de calidad.
- `src/client/rtcp/packet.rs` tiene `calc_fraction_lost` (pérdida acumulada desde el inicio),
  `compute_dlsr` y `build_reception_reports`. `RemoteRtcpStats` (`rtcp/rr.rs`) no guarda
  contadores del intervalo anterior.
- Errores: `src/errors.rs` define un `enum Error` con `Display` e `impl std::error::Error`.
- Restricciones de `CLAUDE.md`: sin `unwrap`/`expect` fuera de tests, errores con `enum` propio, y
  los tests `calidad_` no usan `Instant::now`, `SystemTime::now`, red, cámara ni configuración.

## Goals / Non-Goals

**Goals:**
- Toda la lógica del Hito 1 en funciones y tipos puros, con reloj y umbrales como parámetros.
- Una API que el Hito 2 (eventos desde RTCP) y el Hito 3 (`QualityPanel`) usen sin cambiarla.

**Non-Goals:**
- Conectar `interval_fraction_lost` a `build_reception_reports`, agregar `expected_prior` y
  `received_prior` a `RemoteRtcpStats`, o tocar `thread.rs` (Hito 2).
- `EngineEvent::CallQuality`, `QualityPanel` y la UI (Hitos 2 y 3).
- Corregir `advance_timestamp` (fuera del alcance de la feature).

## Decisions

### D1. Ubicación y API pública

```
src/client/call/quality.rs
  QualityError         RttNegativo(f64) | RttFueraDeRango(f64) | JitterFueraDeRango(f64)
                       | PerdidaFueraDeRango(f64) | ClockRateInvalido
                       derive(Debug, Clone, PartialEq); Display; std::error::Error
  QualityLevel         SinDatos < Buena < Regular < Mala   derive(.., PartialOrd, Ord)
                       fn peor(self, otro) -> Self          // max; SinDatos es neutro
  QUALITY_LOSS_PCT: [f64; 2] = [2.0, 10.0]
  QUALITY_JITTER_MS: [f64; 2] = [30.0, 100.0]
  QUALITY_RTT_MS: [f64; 2] = [150.0, 400.0]
  QUALITY_HYSTERESIS_REPORTS: u32 = 3
  QUALITY_STALE_SECS: u64 = 5
  QualityThresholds    { loss_pct, jitter_ms, rtt_ms: [f64; 2]  // [buena <, mala >=]
                         hysteresis_reports: u32, stale_after: Duration }
                       impl Default -> constantes
  QualitySample        { loss_pct: f64, jitter_ms: f64, rtt_ms: Option<f64> } (campos privados
                       con getters)
                       fn new(loss_pct, jitter_ms, rtt_ms) -> Result<Self, QualityError>
  fn loss_percent(fraction_lost: u8) -> f64
  fn jitter_ms(ticks: u32, clock_rate: u32) -> Result<f64, QualityError>
  fn compact_rtt_ms(arrival: u32, lsr: u32, dlsr: u32) -> Option<f64>
  fn classify(sample: &QualitySample, t: &QualityThresholds) -> QualityLevel
  QualityTracker       fn new(t: QualityThresholds) -> Self
                       fn on_sample(&mut self, s: &QualitySample, now: Duration) -> QualityLevel
                       fn level(&self, now: Duration) -> QualityLevel
                       fn reset(&mut self)

src/client/rtcp/packet.rs
  fn interval_fraction_lost(expected_interval: u32, received_interval: u32) -> u8
```

`quality.rs` no depende de `rtcp/`: recibe números. Así el Hito 2 decide cómo extraerlos del
paquete, y el módulo se testea sin construir paquetes.

### D2. El reloj es `Duration`, no `Instant`

`QualityTracker` recibe `now: Duration` (tiempo desde un origen arbitrario, por ejemplo el inicio
de la llamada). La regla 4 de `CLAUDE.md` prohíbe `Instant::now` en los tests, y un `Instant` no
se puede construir de otro modo. En producción el llamador pasa `inicio.elapsed()`. Alternativas
descartadas: `Instant` (no testeable sin `Instant::now`); NTP compacto (da la vuelta cada ~18 h y
mezcla el reloj del par con el local); un trait `Clock` (más código para el mismo resultado).

### D3. La validación vive en `QualitySample::new`

`compact_rtt_ms` devuelve el RTT con signo y solo `None` cuando LSR es 0. Con
`d = arrival − lsr − dlsr` (`wrapping_sub`), si `d != 0` y `d.wrapping_neg()` no supera 60 s en
unidades compactas (3 932 160), el RTT es negativo y vale `−d.wrapping_neg()`; si no, es positivo
y vale `d` (hasta ~18 h, que cae en `RttFueraDeRango`). Con 32 bits no hay forma de distinguir un
negativo de un enorme; se usa el mismo límite de 60 s de R5, así todo lo que supera 60 s en módulo
es "fuera de rango" y `RttNegativo` queda para diferencias chicas (desfase de relojes). Después,
si `−1 ms < rtt < 0` se toma como 0: es el error de redondeo de `compute_dlsr` (trunca) y del
muestreo de los relojes en enlaces cortos (loopback, LAN). La tolerancia vive en `compact_rtt_ms`
y no en `QualitySample::new` porque es un efecto del cálculo; `QualitySample::new` sigue
rechazando todo `rtt < 0`. `QualitySample::new` aplica los rangos de R5:
RTT `< 0` → `RttNegativo`, `> 60_000` → `RttFueraDeRango`; jitter `> 10_000` →
`JitterFueraDeRango`; pérdida no finita o fuera de `0..=100` → `PerdidaFueraDeRango`. Un jitter
negativo o no finito no puede salir de `jitter_ms`, pero también se rechaza con
`JitterFueraDeRango`. Así toda muestra que exista es válida, y el Hito 2 descarta datos malos con
un solo `?`. Alternativa descartada: validar en cada conversión, que reparte R5 en tres lugares.

La regla 2 de `CLAUDE.md` (test con entrada truncada) no aplica a `QualitySample::new`, porque
recibe números y no bytes; los paquetes truncados se cubren en el criterio 2.7 del Hito 2.

### D4. Orden de `QualityLevel` y combinación

Derivar `Ord` con el orden `SinDatos < Buena < Regular < Mala` hace que "el peor" sea el máximo
y que `SinDatos` sea neutro en `peor()` (cumple el escenario de 1.7). Para la histéresis, "mejor"
es "menor y distinto de `SinDatos`".

### D5. Clasificación

`classify` evalúa cada métrica presente contra `[buena, mala]`: `>= mala` → Mala, `< buena` →
Buena, si no Regular; el resultado es el máximo de las métricas. Un RTT `None` no participa. Nunca
devuelve `SinDatos`.

### D6. Histéresis y "sin datos" en el tracker

Estado: `level`, `racha: Option<(QualityLevel, u32)>`, `last_report: Option<Duration>`.

```
on_sample(s, now):
  nuevo = classify(s)
  si level(now) == SinDatos (nunca hubo muestra, o now - last_report >= stale_after):
      level = nuevo; racha = None                      # 1.9: fija directo, sin histéresis
  si no, si nuevo >= level:                            # igual o peor
      level = nuevo; racha = None                      # baja inmediata; igual reinicia
  si no:                                               # nuevo es mejor
      racha = (nuevo, n + 1) si racha es del mismo nivel, si no (nuevo, 1)
      si n + 1 >= hysteresis_reports: level = nuevo; racha = None
  last_report = max(last_report, now)                  # un evento rezagado no achica la ventana
  devuelve level

level(now): SinDatos si last_report es None o now - last_report >= stale_after; si no, level
```

`now - last_report` usa `saturating_sub`, así un reloj que retrocede no da pánico. La comparación
`>=` cumple 1.11 (en 5 s exactos ya es "Sin datos"). `reset()` vuelve al estado de `new()` (R11,
lo usa el Hito 3).

### D7. Un tracker por sentido

El Hito 3 tendrá un tracker de envío y uno de recepción, y mostrará
`envio.level(now).peor(recepcion.level(now))`. En este hito solo se entrega `peor()` y el tracker.

### D8. `interval_fraction_lost` en `rtcp/packet.rs`

Es lógica del protocolo (alimenta el RR que viaja por el cable), así que va junto a
`calc_fraction_lost`, que no cambia. Cálculo en `u64`: `lost = expected - received` solo si
`expected > received`; si `expected == 0` o no hay pérdida, 0; si no,
`min((lost << 8) / expected, 255)`. El `min` hace falta: con 0 recibidos, `lost == expected` y
el cociente da 256, que como `u8` sería 0. Sus tests `calidad_1_13` y `calidad_1_14` van en el módulo de
tests de `packet.rs`. Hoy ese archivo solo tiene tests comentados, así que se agrega un
`#[cfg(test)] mod` nuevo, sin tocar los comentados.

En este hito el cálculo queda disponible y ningún RR lo usa. El Hito 2 lo adopta con un MODIFIED
del requisito "Envío periódico de RR y SR" de `rtcp-statistics`.

Duplicados: `cumulative_lost` puede ser negativo (requisito "Pérdida acumulada" de
`rtcp-statistics`) y la fracción del intervalo se lleva a 0; las dos cosas siguen RFC 3550.

### D9. Tests

Los tests `calidad_1_1` a `calidad_1_12` van en `#[cfg(test)] mod tests` dentro de `quality.rs`.
Usan umbrales explícitos (los del Background) salvo `calidad_1_12`, que verifica las constantes y
`QualityThresholds::default()`. Las comparaciones de `f64` usan una tolerancia (`(a - b).abs() <
1e-6`, o 0,01 donde la spec da dos decimales) para no chocar con `clippy::float_cmp`.

## Risks / Trade-offs

- [El jitter de entrada está inflado por el defecto de `advance_timestamp`] → Fuera de alcance; la
  conversión es correcta y el valor real se observa en el Hito 4.
- [`f64` para porcentajes y ms] → Necesario para 9,9 % y 10,16 %; los tests usan tolerancia.
- [La API puede necesitar algo más en los Hitos 2 y 3] → Se agrega en esos changes; este hito
  evita fijar detalles de eventos o UI.
- [`calc_fraction_lost`, todavía en uso, puede desbordar si `highest_seq < base_seq`] → Pendiente
  del Hito 2, que lo reemplaza por `interval_fraction_lost` (code review, hallazgo 4).
- [La conversión de jitter a ms está duplicada en `thread.rs`, sin guarda de `clock_rate` 0] →
  Pendiente del Hito 2: usar `quality::jitter_ms` (code review, hallazgo 5).
- [`QualityThresholds` no valida que buena ≤ mala ni rechaza NaN] → Pendiente del Hito 3: validar
  los umbrales al leerlos de `config/client.config` (code review, hallazgo 6).
