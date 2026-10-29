# Spec Delta

## ADDED Requirements

### Requirement: Indicador de calidad en la pantalla de video
La pantalla de video SHALL mostrar un indicador con el nivel de la llamada: el peor entre los
niveles de cada sentido (envío y recepción) y cada medio (video y audio), donde "Sin datos" no
empeora a los demás (R1). El indicador SHALL acompañar el color con el texto del nivel: "Buena"
en verde, "Regular" en amarillo, "Mala" en rojo y "Sin datos" en gris (R10). En cada frame se
SHALL procesar todos los eventos de calidad pendientes, en orden.

#### Scenario: calidad_3_1_sin_eventos_muestra_sin_datos_gris
- **GIVEN** una llamada recién iniciada, sin eventos de calidad
- **WHEN** se dibuja la pantalla
- **THEN** el indicador muestra "Sin datos" en gris
- **AND** el render no falla

#### Scenario: calidad_3_2_tres_buenas_muestran_buena_verde
- **GIVEN** una llamada recién iniciada
- **WHEN** se procesan tres eventos de calidad "Buena"
- **THEN** el indicador muestra "Buena" en verde

#### Scenario: calidad_3_6_frame_con_eventos_pendientes_termina_en_mala
- **GIVEN** tres eventos de calidad "Buena" seguidos de uno "Mala", pendientes en el canal de eventos
- **WHEN** se procesan en un solo frame
- **THEN** el indicador termina en "Mala", porque el último evento empeora el nivel de inmediato

### Requirement: Detalle de calidad en unidades legibles
Al pulsar el indicador, la pantalla SHALL abrir o cerrar un detalle con una fila por sentido y
medio (Envío video, Envío audio, Recepción video y Recepción audio). Cada fila SHALL mostrar su
nivel, la pérdida en % con un decimal y coma decimal, el jitter en ms y el RTT en ms, o "RTT —"
sin dato. Una fila en "Sin datos" no SHALL mostrar valores viejos. Ningún valor crudo de RTCP
(como `fraction_lost` de 0 a 255) SHALL aparecer en pantalla (R10).

#### Scenario: calidad_3_3_detalle_en_unidades_legibles
- **GIVEN** un evento de calidad de envío de video con `fraction_lost` 26, jitter 45 ms y RTT 250 ms
- **WHEN** se abre el detalle
- **THEN** se lee "Pérdida 10,2 %", "Jitter 45 ms" y "RTT 250 ms"
- **AND** no aparece ningún valor crudo de 0 a 255 ni la ventana "Estadísticas de Red (RTCP)"

#### Scenario: calidad_3_4_rtt_sin_dato_muestra_guion
- **GIVEN** un evento de calidad con RTT "sin dato"
- **WHEN** se abre el detalle
- **THEN** se lee "RTT —"
- **AND** el render no falla

### Requirement: Indicador sin datos por falta de eventos
El indicador SHALL pasar a "Sin datos" cuando pasó al menos el tiempo sin datos (5 s en
producción) desde el último evento de calidad de cada sentido y medio (R7). El reloj SHALL ser el
tiempo transcurrido desde el inicio de la llamada y recibirse como parámetro.

#### Scenario: calidad_3_5_cinco_segundos_sin_eventos_sin_datos
- **GIVEN** el indicador en "Buena" por un evento en t = 0 s
- **WHEN** se dibuja en t = 4,9 s
- **THEN** muestra "Buena"
- **AND** en t = 5 s, sin eventos nuevos, muestra "Sin datos"

### Requirement: Indicador propio de cada llamada
Cada llamada SHALL empezar con el indicador en "Sin datos", con su propio estado y su propio
canal de eventos. Los eventos de calidad de una llamada anterior no SHALL mostrarse en la
siguiente (R11).

#### Scenario: calidad_3_7_llamada_nueva_arranca_sin_datos
- **GIVEN** el indicador de una llamada con datos ("Buena")
- **WHEN** empieza una llamada nueva, con su propio indicador y su propio canal de eventos
- **THEN** el indicador de la llamada nueva muestra "Sin datos"
- **AND** un evento de calidad enviado por el canal de la llamada anterior no se muestra en la nueva

#### Scenario: calidad_3_8_eventos_rezagados_no_llegan_a_la_llamada_nueva
- **GIVEN** 2 eventos de calidad de la llamada anterior que llegan después de cortar
- **WHEN** empieza una llamada nueva y se procesan sus eventos
- **THEN** no hay panic
- **AND** el indicador de la llamada nueva sigue en "Sin datos"

### Requirement: Controles de la pantalla de video sin cambios
El indicador y su detalle SHALL ubicarse sin tapar los controles existentes (Cámara ON/OFF,
Mute, Enviar archivo y Finalizar llamada), que SHALL conservar sus textos y su comportamiento de
la línea base. El manejo de BYE y PLI no SHALL cambiar (R12).

#### Scenario: calidad_3_9_controles_y_tests_existentes_intactos
- **GIVEN** la pantalla de video con el indicador
- **WHEN** se dibuja sin ventana
- **THEN** siguen dibujados los botones "Camara ON", "Camara OFF", "Mute", el de archivo ("⏳ Esperando conexión..." sin canal SCTP) y "Finalizar llamada"
- **AND** el indicador está en la fila del título y no en la de controles
- **AND** los tests existentes del proyecto pasan sin cambiar su semántica

### Requirement: Umbrales desde configuración
El cliente SHALL leer de su archivo de configuración, como enteros, los umbrales, la histéresis y
el tiempo sin datos, y SHALL usar el valor de producción para cada clave ausente. Un valor no
numérico o negativo, un umbral de "Buena" mayor que el de "Mala", histéresis 0 o tiempo sin datos
0 SHALL rechazarse con un error identificable y sin panic; en ese caso el cliente SHALL usar
todos los umbrales de producción.

#### Scenario: calidad_3_10_umbrales_desde_config_con_valores_de_produccion_por_defecto
- **GIVEN** una configuración que solo trae `quality_loss_good_pct: 3`
- **WHEN** se leen los umbrales
- **THEN** la pérdida vale 3/10 % y el resto toma los valores de producción
- **AND** una configuración sin claves `quality_*` da exactamente los umbrales de producción

#### Scenario: calidad_3_11_umbrales_invalidos_se_rechazan_y_se_usan_los_de_produccion
- **GIVEN** configuraciones con `quality_jitter_good_ms: -5`, con `quality_rtt_bad_ms: abc`, con `quality_loss_good_pct: 20` y `quality_loss_bad_pct: 10`, con `quality_hysteresis_reports: 0` y con `quality_stale_secs: 0`
- **WHEN** se leen los umbrales
- **THEN** cada una da un error identificable que nombra la clave, sin panic, y los umbrales efectivos son los de producción
- **AND** unos umbrales armados con NaN también se rechazan (hallazgo 6 del Hito 1)
