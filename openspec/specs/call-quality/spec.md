# call-quality Specification

## Purpose

Define cómo el cliente mide, valida y clasifica la calidad de una videollamada a partir de los
datos de RTCP (pérdida, jitter y RTT), y cómo evoluciona en el tiempo el nivel que muestra el
indicador de calidad. Cada escenario corresponde a un test `calidad_<hito>_<n>_<descripcion>`.

## Requirements

### Requirement: Pérdida en porcentaje
El cliente SHALL convertir el `fraction_lost` de un bloque de reporte (0 a 255) a porcentaje como
`fraction_lost × 100 / 256`, sin redondear (R3).

#### Scenario: calidad_1_1_convierte_fraction_lost_a_porcentaje
- **GIVEN** valores de `fraction_lost` 0, 26 y 255
- **WHEN** se convierten a porcentaje
- **THEN** valen 0 %, 10,16 % y 99,61 % respectivamente (10,15625 y 99,609375 con tolerancia de 0,01)

### Requirement: Jitter en milisegundos según el reloj del medio
El cliente SHALL convertir el jitter, expresado en ticks del reloj RTP, a milisegundos como
`ticks × 1000 / clock_rate`, usando el reloj del medio al que se refiere: 90 kHz para video y
48 kHz para audio (R14). Un `clock_rate` de 0 SHALL rechazarse con un error identificable.

#### Scenario: calidad_1_2_convierte_jitter_a_ms_segun_reloj
- **GIVEN** un jitter de 4050 ticks con reloj de 90 kHz y otro de 2160 ticks con reloj de 48 kHz
- **WHEN** se convierten a milisegundos
- **THEN** ambos valen 45 ms

### Requirement: RTT desde LSR y DLSR
El cliente SHALL calcular el RTT como llegada − LSR − DLSR, los tres en NTP compacto (1/65536 s),
y expresarlo en milisegundos (R4), tolerando la vuelta del contador de 32 bits. Un RTT negativo
de menos de 1 ms SHALL tomarse como 0 ms (redondeo de DLSR); uno de 1 ms o más se rechaza al
validar la muestra. Con LSR igual a 0 no hay dato de RTT, y su ausencia no SHALL empeorar el
nivel.

#### Scenario: calidad_1_4_calcula_rtt_desde_lsr_y_dlsr
- **GIVEN** LSR `0x0001_0000` (1 s), DLSR `0x0000_8000` (0,5 s) y llegada `0x0001_C000` (1,75 s)
- **WHEN** se calcula el RTT
- **THEN** vale 250 ms
- **AND** con llegada = LSR + DLSR − 32 unidades (≈ −0,49 ms), el RTT vale 0 ms
- **AND** con llegada = LSR + DLSR − 66 unidades (≈ −1,01 ms), el RTT sigue siendo negativo

#### Scenario: calidad_1_5_lsr_cero_sin_rtt_no_baja_nivel
- **GIVEN** LSR igual a 0
- **WHEN** se calcula el RTT
- **THEN** el resultado es "sin dato"
- **AND** una muestra con pérdida 1 %, jitter 20 ms y RTT "sin dato" se clasifica "Buena"

### Requirement: Validación de la muestra
El cliente SHALL rechazar, con un error tipado que identifique la causa y sin entrar en pánico,
toda muestra con RTT negativo o mayor a 60 s, jitter mayor a 10 s, o pérdida fuera de 0 a 100 %
o no numérica (R5). Los valores en el límite (RTT de 60 s, jitter de 10 s) SHALL aceptarse. Un
RTT calculado cuya diferencia supere 60 s, aunque leída con signo parezca negativa, SHALL
rechazarse con el error de RTT fuera de rango, no con el de RTT negativo.

#### Scenario: calidad_1_8_rechaza_muestras_invalidas
- **GIVEN** una muestra con RTT negativo, otra con RTT de 61 s y otra con jitter de 11 s
- **WHEN** se valida cada muestra
- **THEN** cada una se rechaza con su error identificable (RTT negativo, RTT fuera de rango,
  jitter fuera de rango) y sin panic
- **AND** una muestra con pérdida de 101 % y otra con pérdida no numérica (NaN) se rechazan con
  el error de pérdida fuera de rango
- **AND** la conversión de jitter con `clock_rate` 0 se rechaza con el error de reloj inválido
- **AND** una muestra con RTT de 60 s y otra con jitter de 10 s, con el resto de las métricas
  válidas, se aceptan
- **AND** un RTT calculado con diferencia `0x8000_0000` (≈ 32768 s) y otro con `0xFF00_0000`
  (≈ −256 s leído con signo) se rechazan con el error de RTT fuera de rango, no con el de RTT
  negativo

### Requirement: Clasificación por la peor métrica
El cliente SHALL clasificar una muestra válida como "Mala" si alguna métrica es mayor o igual a su
umbral de "Mala", como "Buena" si todas las métricas presentes son estrictamente menores que su
umbral de "Buena", y como "Regular" en otro caso (R1, R2). Los umbrales SHALL recibirse como
parámetro.

#### Scenario: calidad_1_3_clasifica_muestra_buena
- **GIVEN** los umbrales de test (pérdida 2/10 %, jitter 30/100 ms, RTT 150/400 ms) y una muestra
  con pérdida 1 %, jitter 20 ms y RTT 100 ms
- **WHEN** se clasifica
- **THEN** el nivel es "Buena"

#### Scenario: calidad_1_6_limites_exactos_mala_y_regular
- **GIVEN** los umbrales de test y tres muestras que superan un solo umbral cada una, con el resto
  de las métricas en "Buena": pérdida 10 %; jitter 100 ms; RTT 400 ms
- **WHEN** se clasifican
- **THEN** las tres son "Mala"
- **AND** con pérdida 9,9 %, jitter 99 ms y RTT 399 ms, en las mismas condiciones, las tres son
  "Regular"

### Requirement: Nivel de la llamada como el peor de los dos sentidos
El nivel de la llamada SHALL ser el peor entre el nivel del sentido de envío y el del sentido de
recepción (R1). Un sentido en "Sin datos" no SHALL empeorar el nivel del otro.

#### Scenario: calidad_1_7_combina_sentidos_con_el_peor
- **GIVEN** el sentido de envío en "Buena" y el de recepción en "Mala"
- **WHEN** se combinan
- **THEN** el nivel de la llamada es "Mala"
- **AND** si un sentido está en "Sin datos" y el otro en "Regular", el nivel es "Regular"

### Requirement: Cambio de nivel con histéresis
El nivel de cada sentido SHALL bajar de inmediato ante una muestra peor (R6). Para subir SHALL
hacer falta una cantidad de muestras seguidas del mismo nivel mejor igual a la histéresis (3 en
producción): una muestra de otro nivel mejor arranca su propia racha, y una igual o peor al nivel
actual la reinicia. Desde "Sin datos", la primera muestra SHALL fijar el nivel directamente.

#### Scenario: calidad_1_9_baja_inmediata_y_primera_muestra
- **GIVEN** un sentido en "Buena"
- **WHEN** llega una muestra "Mala"
- **THEN** el nivel pasa a "Mala" de inmediato
- **AND** dado un sentido en "Sin datos", la primera muestra fija su nivel de inmediato, sea
  "Buena", "Regular" o "Mala"
- **AND** dado un sentido en "Mala" cuyo último reporte fue hace al menos el tiempo sin datos, una
  muestra "Buena" fija "Buena" de inmediato, sin histéresis

#### Scenario: calidad_1_10_sube_tras_tres_muestras_seguidas
- **GIVEN** un sentido en "Mala" y una histéresis de 3 reportes
- **WHEN** llegan 2 muestras "Buena"
- **THEN** sigue en "Mala"
- **AND** cuando llega la tercera "Buena" consecutiva, pasa a "Buena"
- **AND** si la secuencia es "Buena", "Buena", "Regular", sigue en "Mala" y la racha de "Buena"
  vuelve a empezar; con dos "Regular" más, pasa a "Regular"

### Requirement: Sin datos por falta de reportes
El nivel de un sentido SHALL ser "Sin datos" al iniciar la llamada, antes de cualquier muestra, y
cuando pasó al menos el tiempo sin datos (5 s en producción) desde la última muestra (R7). El
reloj SHALL recibirse como parámetro. Una muestra con un reloj anterior a la última registrada
no SHALL acortar la ventana sin datos.

#### Scenario: calidad_1_11_sin_datos_a_los_cinco_segundos
- **GIVEN** un sentido sin muestras
- **WHEN** se consulta el nivel
- **THEN** es "Sin datos"
- **AND** dado un último reporte en t = 0 s, en t = 4,9 s conserva su nivel y en t = 5 s es
  "Sin datos"
- **AND** dado un reporte en t = 10 s y luego otro con t = 3 s, en t = 14,9 s conserva su nivel y
  en t = 15 s es "Sin datos"

### Requirement: Umbrales de producción
El cliente SHALL exponer como constantes públicas los valores de producción, y los umbrales por
defecto SHALL ser esos valores: pérdida 2/10 %, jitter 30/100 ms, RTT 150/400 ms, histéresis de 3
reportes y 5 s sin datos.

#### Scenario: calidad_1_12_constantes_de_produccion
- **GIVEN** los valores de producción
- **WHEN** se leen las constantes y los umbrales por defecto
- **THEN** valen 2/10 %, 30/100 ms, 150/400 ms, 3 reportes y 5 s

### Requirement: Pérdida por intervalo
Dados los paquetes esperados y recibidos en un intervalo, el cálculo de pérdida por intervalo
SHALL devolver la fracción perdida según RFC 3550 A.3: `perdidos × 256 / esperados` acotado a 255,
o 0 si no hubo pérdidas, si no se esperaban paquetes o si se recibieron más de los esperados
(duplicados), sin overflow ni pánico (R8).

#### Scenario: calidad_1_13_perdida_por_intervalo
- **GIVEN** un intervalo con 100 paquetes esperados y 90 recibidos
- **WHEN** se calcula la pérdida del intervalo
- **THEN** `fraction_lost` vale 25
- **AND** el intervalo siguiente, con 100 esperados y 100 recibidos, vale 0

#### Scenario: calidad_1_14_duplicados_no_dan_overflow
- **GIVEN** un intervalo con 100 paquetes esperados y 105 recibidos (duplicados)
- **WHEN** se calcula la pérdida del intervalo
- **THEN** vale 0, sin overflow ni panic
- **AND** con 0 esperados vale 0, y con `u32::MAX` esperados y 0 recibidos vale 255

### Requirement: Evento de calidad del sentido envío
Por cada bloque de un RR del par que se refiere a uno de nuestros SSRC, el cliente SHALL emitir un
evento de calidad de sentido envío con el medio del SSRC (audio o video), la pérdida en % (R3), el
jitter en ms con el reloj de ese medio (R14) y el RTT en ms desde LSR, DLSR y la llegada (R4), o
"sin dato" si LSR es 0. Un bloque cuya muestra no supera la validación de R5 no emite evento.

#### Scenario: calidad_2_1_rr_del_par_emite_calidad_de_envio
- **GIVEN** un peer bob conocido y nuestros SSRC 1111 (video) y 1112 (audio)
- **AND** un RR de bob con un bloque sobre 1111 con `fraction_lost` 26, jitter 4050, LSR `0x0001_0000` y DLSR `0x0000_8000`
- **WHEN** se procesa con llegada `0x0001_C000`
- **THEN** se emite exactamente un evento de calidad, de sentido envío y medio video, con pérdida 10,16 %, jitter 45 ms y RTT 250 ms (con tolerancia)
- **AND** si el RR trae además un bloque sobre un SSRC que no es nuestro (2222), sigue habiendo exactamente un evento de calidad, y ese bloque no emite evento de calidad ni `RtcpStats`

#### Scenario: calidad_2_2_lsr_cero_rtt_sin_dato
- **GIVEN** el RR de bob del escenario anterior con LSR 0
- **WHEN** se procesa
- **THEN** el evento de calidad de sentido envío tiene RTT "sin dato" y no hay panic

#### Scenario: calidad_2_9_jitter_de_audio_con_reloj_de_48_khz
- **GIVEN** un RR de bob con un bloque sobre nuestro SSRC de audio 1112 con jitter 2160
- **WHEN** se procesa
- **THEN** el evento de calidad de sentido envío tiene medio audio y jitter 45 ms

### Requirement: Evento de calidad del sentido recepción
Al armar el reporte de recepción periódico, el cliente SHALL emitir, por cada bloque cuyo SSRC
recibió RTP nuevo desde el reporte anterior, un evento de calidad de sentido recepción con el medio
del SSRC remoto, la pérdida en % y el jitter en ms con el reloj de esas estadísticas, tomados del
mismo bloque, y RTT "sin dato". Un bloque sin RTP nuevo SHALL no emitir evento de calidad (R7).

#### Scenario: calidad_2_5_reporte_propio_emite_calidad_de_recepcion
- **GIVEN** estadísticas de recepción de bob para su SSRC de video 2222
- **WHEN** se llama a `reception_report` para bob
- **THEN** se emite un evento de calidad de sentido recepción y medio video con la pérdida y el jitter del bloque armado y RTT "sin dato"
- **AND** si se vuelve a llamar sin que llegue RTP nuevo de bob (por ejemplo, porque se cayó sin BYE), el reporte sigue teniendo el bloque de 2222 y no se emite ningún evento de calidad, así el indicador pasa a "Sin datos" a los 5 s

### Requirement: BYE y PLI sin eventos de calidad
El procesamiento de BYE y PLI SHALL seguir como en la línea base (R12): el BYE emite el evento
`Bye` y el PLI pide un keyframe. Ninguno de los dos SHALL emitir eventos de calidad.

#### Scenario: calidad_2_6_bye_y_pli_sin_cambios
- **GIVEN** un peer bob conocido con SSRC 2222
- **WHEN** se procesa un BYE de bob
- **THEN** se emite `Bye(2222)`, bob queda inactivo y no hay eventos de calidad
- **AND** al procesar un PLI se pide un keyframe y no se emite ningún evento

### Requirement: Formato de RTCP en el cable sin cambios
Los RR y SR que arma el cliente SHALL serializarse con los mismos bytes que en la línea base
`v0.1.0-baseline` (R13).

#### Scenario: calidad_2_8_rr_y_sr_con_bytes_de_la_linea_base
- **GIVEN** los RR y SR de los tests existentes de `src/client/rtcp/`
- **WHEN** se serializan
- **THEN** los bytes son idénticos a los de la línea base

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
