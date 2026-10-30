# Spec Delta

## ADDED Requirements

### Requirement: Calidad de punta a punta entre dos clientes
Cuando dos clientes intercambian RTP y reportes RTCP (SR y RR) cada 1 s, el indicador de cada uno
SHALL reflejar el estado de la red entre ellos, combinando el sentido de envío (según el RR del
par, con RTT) y el de recepción (según su propio reporte). Los reportes SHALL procesarse tal como
viajan por el cable, serializados y parseados. El reloj de los dos lados SHALL recibirse como
parámetro.

#### Scenario: calidad_4_1_red_limpia_llega_a_buena
- **GIVEN** alice y bob en una llamada de video, con una red sin pérdida y un retardo de 25 ms
  en cada sentido
- **WHEN** intercambian RTP y reportes durante varios ciclos de 1 s
- **THEN** el indicador de alice y el de bob llegan a "Buena" antes de t = 5 s
- **AND** a los 5 s los dos siguen en "Buena"
- **AND** el RTT del sentido de envío de alice vale 50 ms, con una tolerancia de 1 ms

#### Scenario: calidad_4_2_perdida_simulada_lleva_a_mala
- **GIVEN** alice y bob en una llamada de video, con un retardo de 25 ms y una red que descarta
  1 de cada 8 paquetes RTP de alice hacia bob (12,5 %)
- **WHEN** intercambian RTP y reportes durante varios ciclos de 1 s
- **THEN** la fila "Envío video" del detalle de alice muestra "Mala"
- **AND** la fila "Recepción video" del detalle de bob muestra "Mala"
- **AND** cuando la red vuelve a estar limpia, cada una de esas filas sigue en "Mala" después de
  dos reportes "Buena" seguidos y pasa a "Buena" con el tercero

#### Scenario: calidad_4_3_reportes_cortados_sin_datos_a_los_5_s
- **GIVEN** alice y bob con el indicador en "Buena" por una red limpia
- **WHEN** bob deja de enviar RTP y reportes, y alice sigue con sus ciclos de 1 s
- **THEN** 4,9 s después del último evento de calidad de alice, su indicador conserva "Buena"
- **AND** 5 s después de ese evento muestra "Sin datos"
