use crate::client::call::quality::{
    QualityLevel, QualitySample, QualityThresholds, QualityTracker,
};
use crate::client::call::rtc_engine::{
    CallQualityEvent, EngineEvent, QualityDirection, RtcpMediaKind,
};
use eframe::egui::{self, Color32};
use std::sync::mpsc::Receiver;
use std::time::Duration;

/// Estado del indicador de calidad de una llamada: un tracker por sentido y por medio.
pub struct QualityPanel {
    slots: [Slot; 4],
    detail_open: bool,
}

/// Nivel y última muestra de un sentido y medio.
struct Slot {
    tracker: QualityTracker,
    last: Option<QualitySample>,
}

/// Altura máxima de la ventana de detalle, en puntos: el título y las 4 filas.
const DETAIL_MAX_HEIGHT: f32 = 160.0;

/// Títulos de las filas del detalle, en el orden de los slots.
const SLOT_TITLES: [&str; 4] = [
    "Envío video",
    "Envío audio",
    "Recepción video",
    "Recepción audio",
];

fn level_label(level: QualityLevel) -> &'static str {
    match level {
        QualityLevel::SinDatos => "Sin datos",
        QualityLevel::Buena => "Buena",
        QualityLevel::Regular => "Regular",
        QualityLevel::Mala => "Mala",
    }
}

fn level_color(level: QualityLevel) -> Color32 {
    match level {
        QualityLevel::SinDatos => Color32::GRAY,
        QualityLevel::Buena => Color32::GREEN,
        QualityLevel::Regular => Color32::YELLOW,
        QualityLevel::Mala => Color32::RED,
    }
}

/// Pérdida con un decimal y coma decimal, como "Pérdida 10,2 %".
fn format_loss(pct: f64) -> String {
    format!("Pérdida {} %", format!("{pct:.1}").replace('.', ","))
}

fn format_jitter(ms: f64) -> String {
    format!("Jitter {ms:.0} ms")
}

/// RTT en ms, o "RTT —" si no hay dato.
fn format_rtt(ms: Option<f64>) -> String {
    match ms {
        Some(ms) => format!("RTT {ms:.0} ms"),
        None => "RTT —".to_string(),
    }
}

/// Índice del slot: Envío video, Envío audio, Recepción video y Recepción audio, en ese orden.
fn slot_index(direction: QualityDirection, media: &RtcpMediaKind) -> usize {
    match (direction, media) {
        (QualityDirection::Envio, RtcpMediaKind::Video) => 0,
        (QualityDirection::Envio, RtcpMediaKind::Audio) => 1,
        (QualityDirection::Recepcion, RtcpMediaKind::Video) => 2,
        (QualityDirection::Recepcion, RtcpMediaKind::Audio) => 3,
    }
}

/// Lo que dibuja el indicador en un instante: nivel combinado y filas del detalle.
pub struct QualityView {
    pub label: &'static str,
    pub color: Color32,
    pub rows: Vec<DetailRow>,
}

/// Una fila del detalle (sentido y medio). `values` es `None` si la fila está en "Sin datos".
pub struct DetailRow {
    pub title: &'static str,
    pub level_label: &'static str,
    pub color: Color32,
    pub values: Option<[String; 3]>,
}

impl Default for QualityPanel {
    fn default() -> Self {
        Self::new(QualityThresholds::default())
    }
}

impl QualityPanel {
    pub fn new(thresholds: QualityThresholds) -> Self {
        Self {
            slots: std::array::from_fn(|_| Slot {
                tracker: QualityTracker::new(thresholds.clone()),
                last: None,
            }),
            detail_open: false,
        }
    }

    /// Registra un evento de calidad en `now` (tiempo desde el inicio de la llamada).
    pub fn on_event(&mut self, ev: &CallQualityEvent, now: Duration) {
        let slot = &mut self.slots[slot_index(ev.direction, &ev.media)];
        slot.tracker.on_sample(&ev.sample, now);
        slot.last = Some(ev.sample);
    }

    /// Nivel de la llamada en `now`: el peor de los cuatro sentidos y medios (R1).
    pub fn level(&self, now: Duration) -> QualityLevel {
        self.slots
            .iter()
            .fold(QualityLevel::SinDatos, |nivel, slot| {
                nivel.peor(slot.tracker.level(now))
            })
    }

    pub fn view(&self, now: Duration) -> QualityView {
        let level = self.level(now);
        let rows = SLOT_TITLES
            .iter()
            .zip(&self.slots)
            .map(|(title, slot)| {
                let slot_level = slot.tracker.level(now);
                // Una fila vencida no muestra sus últimos valores como si fueran actuales.
                let values = match (slot_level, slot.last) {
                    (QualityLevel::SinDatos, _) | (_, None) => None,
                    (_, Some(s)) => Some([
                        format_loss(s.loss_pct()),
                        format_jitter(s.jitter_ms()),
                        format_rtt(s.rtt_ms()),
                    ]),
                };
                DetailRow {
                    title,
                    level_label: level_label(slot_level),
                    color: level_color(slot_level),
                    values,
                }
            })
            .collect();
        QualityView {
            label: level_label(level),
            color: level_color(level),
            rows,
        }
    }

    pub fn toggle_detail(&mut self) {
        self.detail_open = !self.detail_open;
    }

    pub fn detail_open(&self) -> bool {
        self.detail_open
    }
}

/// Dibuja la fila del título con el indicador a la derecha; al pulsarlo abre o cierra el detalle.
pub fn show_header(ui: &mut egui::Ui, panel: &mut QualityPanel, now: Duration) {
    let level = panel.level(now);
    ui.horizontal(|ui| {
        ui.heading("Bogosoft - Videollamada");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let badge =
                egui::RichText::new(format!("● {}", level_label(level))).color(level_color(level));
            if ui.button(badge).clicked() {
                panel.toggle_detail();
            }
        });
    });
}

/// Dibuja la ventana de detalle, si está abierta. Anclada abajo a la izquierda, sin redimensionar
/// y con altura máxima, para que no llegue a la fila de controles.
pub fn show_detail(ctx: &egui::Context, panel: &QualityPanel, now: Duration) {
    if !panel.detail_open() {
        return;
    }
    let view = panel.view(now);
    egui::Window::new("Calidad de la llamada")
        .anchor(egui::Align2::LEFT_BOTTOM, [10.0, -10.0])
        .resizable(false)
        .collapsible(false)
        .max_height(DETAIL_MAX_HEIGHT)
        .show(ctx, |ui| {
            for row in &view.rows {
                ui.horizontal(|ui| {
                    ui.strong(row.title);
                    ui.colored_label(row.color, row.level_label);
                    if let Some([loss, jitter, rtt]) = &row.values {
                        ui.label(loss);
                        ui.label(jitter);
                        ui.label(rtt);
                    }
                });
            }
        });
}

/// Vacía los eventos pendientes en orden: la calidad va al panel y cada `Bye` a `on_bye`.
pub fn drain_engine_events(
    rx: &Receiver<EngineEvent>,
    panel: &mut QualityPanel,
    now: Duration,
    mut on_bye: impl FnMut(u32),
) {
    while let Ok(event) = rx.try_recv() {
        match event {
            EngineEvent::Bye(ssrc) => on_bye(ssrc),
            EngineEvent::CallQuality(ev) => panel.on_event(&ev, now),
            // La pantalla ya no muestra estadísticas crudas (R10).
            EngineEvent::RtcpStats(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::call::quality::{loss_percent, QualitySample};
    use crate::client::call::rtc_engine::{QualityDirection, RtcpMediaKind, RtcpSource, RtcpStats};
    use crate::client::ui::video_screen::{draw_controls, ControlAction, ControlsState};
    use std::sync::mpsc;

    fn secs(s: u64) -> Duration {
        Duration::from_secs(s)
    }

    fn evento(
        direction: QualityDirection,
        media: RtcpMediaKind,
        loss_pct: f64,
        jitter_ms: f64,
        rtt_ms: Option<f64>,
    ) -> CallQualityEvent {
        CallQualityEvent {
            direction,
            media,
            sample: QualitySample::new(loss_pct, jitter_ms, rtt_ms)
                .expect("muestra de test válida"),
        }
    }

    fn buena() -> CallQualityEvent {
        evento(
            QualityDirection::Envio,
            RtcpMediaKind::Video,
            1.0,
            20.0,
            Some(100.0),
        )
    }

    fn mala() -> CallQualityEvent {
        evento(
            QualityDirection::Envio,
            RtcpMediaKind::Video,
            20.0,
            20.0,
            Some(100.0),
        )
    }

    /// Un texto dibujado y su rectángulo en pantalla.
    struct Texto {
        text: String,
        rect: egui::Rect,
    }

    fn juntar_textos(shape: &egui::Shape, out: &mut Vec<Texto>) {
        match shape {
            egui::Shape::Text(t) => out.push(Texto {
                text: t.galley.text().to_string(),
                rect: t.galley.rect.translate(t.pos.to_vec2()),
            }),
            egui::Shape::Vec(shapes) => {
                for s in shapes {
                    juntar_textos(s, out);
                }
            }
            _ => {}
        }
    }

    /// Corre un frame sin ventana con `events` como entrada, en el orden de `VideoScreen::update`:
    /// el detalle y después la cabecera y los controles. Devuelve los textos dibujados y el botón
    /// de control pulsado.
    fn frame(
        ctx: &egui::Context,
        panel: &mut QualityPanel,
        now: Duration,
        controles: &ControlsState,
        events: Vec<egui::Event>,
    ) -> (Vec<Texto>, Option<ControlAction>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1024.0, 768.0),
            )),
            events,
            ..Default::default()
        };
        let mut accion = None;
        let salida = ctx.run(input, |ctx| {
            show_detail(ctx, panel, now);
            egui::CentralPanel::default().show(ctx, |ui| {
                show_header(ui, panel, now);
                accion = draw_controls(ui, controles);
            });
        });
        let mut textos = Vec::new();
        for clipped in &salida.shapes {
            juntar_textos(&clipped.shape, &mut textos);
        }
        (textos, accion)
    }

    /// Dibuja la cabecera, los controles y el detalle y devuelve los textos del último frame.
    /// Corre dos frames: en el primero egui mide las `Window` nuevas.
    fn render(panel: &mut QualityPanel, now: Duration) -> Vec<Texto> {
        render_con(panel, now, &controles(false, false))
    }

    fn controles(is_muted: bool, sctp_ready: bool) -> ControlsState {
        ControlsState {
            is_muted,
            sctp_ready,
        }
    }

    fn render_con(
        panel: &mut QualityPanel,
        now: Duration,
        controles: &ControlsState,
    ) -> Vec<Texto> {
        let ctx = egui::Context::default();
        frame(&ctx, panel, now, controles, Vec::new());
        frame(&ctx, panel, now, controles, Vec::new()).0
    }

    /// Simula un clic sobre el texto `texto`: lo ubica, aprieta y suelta el botón primario.
    /// Devuelve el botón de control pulsado en el frame en que se suelta.
    fn pulsar(
        ctx: &egui::Context,
        panel: &mut QualityPanel,
        controles: &ControlsState,
        texto: &str,
    ) -> Option<ControlAction> {
        let (textos, _) = frame(ctx, panel, secs(0), controles, Vec::new());
        let pos = rect_de(&textos, texto).center();
        let boton = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(
            ctx,
            panel,
            secs(0),
            controles,
            vec![egui::Event::PointerMoved(pos), boton(true)],
        );
        frame(ctx, panel, secs(0), controles, vec![boton(false)]).1
    }

    fn contiene(textos: &[Texto], buscado: &str) -> bool {
        textos.iter().any(|t| t.text == buscado)
    }

    fn rect_de<'a>(textos: &'a [Texto], buscado: &str) -> &'a egui::Rect {
        &textos
            .iter()
            .find(|t| t.text == buscado)
            .unwrap_or_else(|| panic!("no se dibujó {buscado:?}"))
            .rect
    }

    fn misma_fila(a: &egui::Rect, b: &egui::Rect) -> bool {
        a.min.y < b.max.y && b.min.y < a.max.y
    }

    #[test]
    fn calidad_3_1_sin_eventos_muestra_sin_datos_gris() {
        let mut panel = QualityPanel::default();

        let view = panel.view(secs(0));
        assert_eq!(view.label, "Sin datos");
        assert_eq!(view.color, Color32::GRAY);

        let textos = render(&mut panel, secs(0));
        assert!(contiene(&textos, "● Sin datos"), "indicador no dibujado");
    }

    #[test]
    fn calidad_3_2_tres_buenas_muestran_buena_verde() {
        let mut panel = QualityPanel::default();
        for t in 0..3 {
            panel.on_event(&buena(), secs(t));
        }

        assert_eq!(panel.level(secs(2)), QualityLevel::Buena);
        let view = panel.view(secs(2));
        assert_eq!(view.label, "Buena");
        assert_eq!(view.color, Color32::GREEN);
    }

    #[test]
    fn calidad_3_3_detalle_en_unidades_legibles() {
        let mut panel = QualityPanel::default();
        panel.on_event(
            &evento(
                QualityDirection::Envio,
                RtcpMediaKind::Video,
                loss_percent(26),
                45.0,
                Some(250.0),
            ),
            secs(0),
        );
        panel.toggle_detail();
        assert!(panel.detail_open());

        let textos = render(&mut panel, secs(0));
        for esperado in ["Pérdida 10,2 %", "Jitter 45 ms", "RTT 250 ms"] {
            assert!(contiene(&textos, esperado), "falta {esperado:?}");
        }
        assert!(
            !textos.iter().any(|t| t.text.contains("26")),
            "aparece el fraction_lost crudo"
        );
        assert!(!textos
            .iter()
            .any(|t| t.text.contains("Estadísticas de Red")));
    }

    #[test]
    fn calidad_3_4_rtt_sin_dato_muestra_guion() {
        let mut panel = QualityPanel::default();
        panel.on_event(
            &evento(
                QualityDirection::Envio,
                RtcpMediaKind::Video,
                1.0,
                20.0,
                None,
            ),
            secs(0),
        );
        panel.toggle_detail();

        let textos = render(&mut panel, secs(0));
        assert!(contiene(&textos, "RTT —"), "falta \"RTT —\"");
    }

    #[test]
    fn calidad_3_5_cinco_segundos_sin_eventos_sin_datos() {
        let mut panel = QualityPanel::default();
        panel.on_event(&buena(), secs(0));

        assert_eq!(panel.view(Duration::from_millis(4_900)).label, "Buena");
        assert_eq!(panel.view(secs(5)).label, "Sin datos");
        let textos = render(&mut panel, secs(5));
        assert!(contiene(&textos, "● Sin datos"));
    }

    #[test]
    fn calidad_3_6_frame_con_eventos_pendientes_termina_en_mala() {
        let (tx, rx) = mpsc::channel();
        for _ in 0..3 {
            tx.send(EngineEvent::CallQuality(buena()))
                .expect("canal abierto");
        }
        tx.send(EngineEvent::CallQuality(mala()))
            .expect("canal abierto");

        let mut panel = QualityPanel::default();
        drain_engine_events(&rx, &mut panel, secs(1), |_| {});

        assert_eq!(panel.level(secs(1)), QualityLevel::Mala);
        assert!(rx.try_recv().is_err(), "quedaron eventos sin procesar");
    }

    #[test]
    fn calidad_3_7_llamada_nueva_arranca_sin_datos() {
        let mut anterior = QualityPanel::default();
        anterior.on_event(&buena(), secs(0));
        assert_eq!(anterior.level(secs(0)), QualityLevel::Buena);

        // Llamada nueva: panel y canal propios, como en VideoScreen::new.
        let (tx_anterior, _rx_anterior) = mpsc::channel::<EngineEvent>();
        let (_tx_nuevo, rx_nuevo) = mpsc::channel::<EngineEvent>();
        let mut nuevo = QualityPanel::default();
        assert_eq!(nuevo.level(secs(0)), QualityLevel::SinDatos);

        tx_anterior
            .send(EngineEvent::CallQuality(buena()))
            .expect("canal anterior abierto");
        drain_engine_events(&rx_nuevo, &mut nuevo, secs(1), |_| {});
        assert_eq!(nuevo.level(secs(1)), QualityLevel::SinDatos);
    }

    #[test]
    fn calidad_3_8_eventos_rezagados_no_llegan_a_la_llamada_nueva() {
        let (tx_anterior, rx_anterior) = mpsc::channel();
        tx_anterior
            .send(EngineEvent::CallQuality(buena()))
            .expect("canal abierto");
        tx_anterior
            .send(EngineEvent::CallQuality(buena()))
            .expect("canal abierto");
        // Cortar la llamada descarta su canal.
        drop(rx_anterior);
        assert!(tx_anterior.send(EngineEvent::CallQuality(buena())).is_err());

        let (_tx_nuevo, rx_nuevo) = mpsc::channel::<EngineEvent>();
        let mut nuevo = QualityPanel::default();
        drain_engine_events(&rx_nuevo, &mut nuevo, secs(0), |_| {});
        assert_eq!(nuevo.level(secs(0)), QualityLevel::SinDatos);
    }

    #[test]
    fn calidad_3_9_controles_y_tests_existentes_intactos() {
        let mut panel = QualityPanel::default();
        let textos = render(&mut panel, secs(0));

        for boton in [
            "Camara ON",
            "Camara OFF",
            "Mute",
            "⏳ Esperando conexión...",
            "Finalizar llamada",
        ] {
            assert!(contiene(&textos, boton), "falta el botón {boton:?}");
        }

        let titulo = rect_de(&textos, "Bogosoft - Videollamada");
        let indicador = rect_de(&textos, "● Sin datos");
        let controles = rect_de(&textos, "Camara ON");
        assert!(
            misma_fila(titulo, indicador),
            "el indicador no está en la fila del título"
        );
        assert!(
            !misma_fila(controles, indicador),
            "el indicador está en la fila de controles"
        );
    }

    #[test]
    fn drain_aplica_cada_bye_en_orden() {
        let (tx, rx) = mpsc::channel();
        tx.send(EngineEvent::Bye(1)).expect("canal abierto");
        tx.send(EngineEvent::CallQuality(buena()))
            .expect("canal abierto");
        tx.send(EngineEvent::Bye(2)).expect("canal abierto");

        let mut panel = QualityPanel::default();
        let mut byes = Vec::new();
        drain_engine_events(&rx, &mut panel, secs(0), |ssrc| byes.push(ssrc));

        assert_eq!(byes, vec![1, 2]);
        assert_eq!(panel.level(secs(0)), QualityLevel::Buena);
    }

    fn valores(loss: &str, jitter: &str, rtt: &str) -> Option<[String; 3]> {
        Some([loss.to_string(), jitter.to_string(), rtt.to_string()])
    }

    #[test]
    fn panel_combina_los_cuatro_slots_y_ubica_cada_fila() {
        let mut panel = QualityPanel::default();
        let eventos = [
            (
                QualityDirection::Envio,
                RtcpMediaKind::Video,
                1.0,
                Some(100.0),
            ),
            (
                QualityDirection::Envio,
                RtcpMediaKind::Audio,
                5.0,
                Some(100.0),
            ),
            (
                QualityDirection::Recepcion,
                RtcpMediaKind::Video,
                20.0,
                None,
            ),
        ];
        // Recepción de audio queda sin eventos.
        for (direction, media, loss, rtt) in eventos {
            panel.on_event(&evento(direction, media, loss, 20.0, rtt), secs(0));
        }

        // El nivel de la llamada es el peor de los slots con datos (R1).
        assert_eq!(panel.level(secs(0)), QualityLevel::Mala);
        let view = panel.view(secs(0));
        assert_eq!((view.label, view.color), ("Mala", Color32::RED));

        let esperadas = [
            (
                "Envío video",
                "Buena",
                Color32::GREEN,
                valores("Pérdida 1,0 %", "Jitter 20 ms", "RTT 100 ms"),
            ),
            (
                "Envío audio",
                "Regular",
                Color32::YELLOW,
                valores("Pérdida 5,0 %", "Jitter 20 ms", "RTT 100 ms"),
            ),
            (
                "Recepción video",
                "Mala",
                Color32::RED,
                valores("Pérdida 20,0 %", "Jitter 20 ms", "RTT —"),
            ),
            ("Recepción audio", "Sin datos", Color32::GRAY, None),
        ];
        assert_eq!(view.rows.len(), esperadas.len());
        for (fila, (title, level_label, color, values)) in view.rows.iter().zip(esperadas) {
            assert_eq!(fila.title, title);
            assert_eq!(fila.level_label, level_label, "{title}");
            assert_eq!(fila.color, color, "{title}");
            assert_eq!(fila.values, values, "{title}");
        }

        // El slot vacío no lleva la llamada a "Sin datos": con el resto en "Buena", es "Buena".
        let mut sin_recepcion_audio = QualityPanel::default();
        for (direction, media) in [
            (QualityDirection::Envio, RtcpMediaKind::Video),
            (QualityDirection::Envio, RtcpMediaKind::Audio),
            (QualityDirection::Recepcion, RtcpMediaKind::Video),
        ] {
            sin_recepcion_audio.on_event(&evento(direction, media, 1.0, 20.0, None), secs(0));
        }
        assert_eq!(sin_recepcion_audio.level(secs(0)), QualityLevel::Buena);

        // Vencido el tiempo sin datos, ninguna fila muestra sus últimos valores.
        let vencida = panel.view(secs(5));
        assert_eq!(vencida.label, "Sin datos");
        for fila in &vencida.rows {
            assert_eq!(fila.level_label, "Sin datos", "{}", fila.title);
            assert_eq!(fila.values, None, "{}", fila.title);
        }
    }

    #[test]
    fn drain_descarta_rtcp_stats() {
        let (tx, rx) = mpsc::channel();
        tx.send(EngineEvent::RtcpStats(RtcpStats {
            fraction_lost: 26,
            cumulative_lost: 5,
            highest_seq: 900,
            jitter_ms: 45.0,
            source: RtcpSource::Rr,
            media: RtcpMediaKind::Video,
        }))
        .expect("canal abierto");

        let mut panel = QualityPanel::default();
        let mut byes = Vec::new();
        drain_engine_events(&rx, &mut panel, secs(0), |ssrc| byes.push(ssrc));

        assert!(byes.is_empty());
        assert_eq!(panel.level(secs(0)), QualityLevel::SinDatos);
        assert!(rx.try_recv().is_err(), "quedaron eventos sin procesar");
    }

    #[test]
    fn draw_controls_con_sctp_listo_y_muteado() {
        let textos = render_con(
            &mut QualityPanel::default(),
            secs(0),
            &controles(true, true),
        );

        assert!(contiene(&textos, "Unmute"));
        assert!(contiene(&textos, "📎 Enviar archivo"));
        assert!(!contiene(&textos, "Mute"));
        assert!(!contiene(&textos, "⏳ Esperando conexión..."));
    }

    #[test]
    fn draw_controls_devuelve_el_boton_pulsado() {
        let controles = controles(false, true);
        for (texto, esperada) in [
            ("Camara ON", ControlAction::CameraOn),
            ("Camara OFF", ControlAction::CameraOff),
            ("Mute", ControlAction::ToggleMute),
            ("📎 Enviar archivo", ControlAction::SendFile),
            ("Finalizar llamada", ControlAction::EndCall),
        ] {
            let ctx = egui::Context::default();
            let mut panel = QualityPanel::default();
            assert_eq!(
                frame(&ctx, &mut panel, secs(0), &controles, Vec::new()).1,
                None,
                "sin clic no hay acción"
            );
            assert_eq!(
                pulsar(&ctx, &mut panel, &controles, texto),
                Some(esperada),
                "{texto}"
            );
        }
    }

    #[test]
    fn clic_en_el_indicador_abre_y_cierra_el_detalle() {
        let controles = controles(false, false);
        let ctx = egui::Context::default();
        let mut panel = QualityPanel::default();

        assert_eq!(pulsar(&ctx, &mut panel, &controles, "● Sin datos"), None);
        assert!(panel.detail_open());
        pulsar(&ctx, &mut panel, &controles, "● Sin datos");
        assert!(!panel.detail_open());
    }
}
