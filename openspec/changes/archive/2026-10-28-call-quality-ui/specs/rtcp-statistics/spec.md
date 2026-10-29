# Spec Delta

## MODIFIED Requirements

### Requirement: Entrega de eventos a la pantalla de video

Cada llamada SHALL tener su propio canal de `EngineEvent`, creado en `RtcEngine::new` y entregado
a `VideoScreen` por `CallSession::new`. En cada frame, `VideoScreen` SHALL vaciar todos los eventos
pendientes, en orden: cada `Bye` se loguea, cierra la llamada y detiene la cámara al procesarse;
`CallQuality` actualiza el indicador de calidad; `RtcpStats` se descarta.

Implementación: `drain_engine_events`, `process_engine_events` y `RtcEngine::new`.

#### Scenario: Varios eventos pendientes en un frame
- **GIVEN** tres eventos de calidad "Buena" y uno "Mala" pendientes
- **WHEN** se dibuja un frame
- **THEN** se consumen los cuatro y el indicador queda en "Mala"

#### Scenario: BYE del par
- **GIVEN** una llamada activa
- **WHEN** llega `EngineEvent::Bye(2222)`
- **THEN** la pantalla pide cerrar la llamada, se detiene la cámara y el estado dice
  "Peer 2222 finalizó la llamada"

## REMOVED Requirements

### Requirement: Ventana de estadísticas de red
**Reason**: mostraba `fraction_lost` crudo (0 a 255), la pérdida acumulada y la secuencia más
alta, valores que solo entiende quien conoce el protocolo (problema 1 de la spec de la feature,
R10). Se reemplaza por el indicador de calidad y su detalle en unidades legibles.
**Migration**: los mismos datos, convertidos a %, ms y RTT, se ven en el detalle del indicador
de calidad (requisito "Detalle de calidad en unidades legibles" de `call-quality`). El motor
sigue emitiendo `EngineEvent::RtcpStats` sin cambios, y su consumo en la UI se elimina.
