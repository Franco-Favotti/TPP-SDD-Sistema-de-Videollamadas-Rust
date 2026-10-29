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
    let view = panel.view(now);
    ui.horizontal(|ui| {
        ui.heading("Bogosoft - Videollamada");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let badge = egui::RichText::new(format!("● {}", view.label)).color(view.color);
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
    use crate::client::call::rtc_engine::{QualityDirection, RtcpMediaKind};
    use crate::client::ui::video_screen::{draw_controls, ControlsState};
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

    /// Dibuja la cabecera, los controles y el detalle en un `Context` sin ventana y devuelve los
    /// textos del último frame. Corre dos frames: en el primero egui mide las `Window` nuevas.
    fn render(panel: &mut QualityPanel, now: Duration) -> Vec<Texto> {
        let ctx = egui::Context::default();
        let controles = ControlsState {
            is_muted: false,
            sctp_ready: false,
        };
        let mut salida = None;
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1024.0, 768.0),
                )),
                ..Default::default()
            };
            salida = Some(ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    show_header(ui, panel, now);
                    draw_controls(ui, &controles);
                });
                show_detail(ctx, panel, now);
            }));
        }
        let mut textos = Vec::new();
        if let Some(salida) = salida {
            for clipped in &salida.shapes {
                juntar_textos(&clipped.shape, &mut textos);
            }
        }
        textos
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
}
