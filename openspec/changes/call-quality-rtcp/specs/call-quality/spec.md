# Spec Delta

## ADDED Requirements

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
