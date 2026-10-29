use crate::client::call::quality::{QualityLevel, QualityThresholds};
use crate::client::call::rtc_engine::{CallQualityEvent, EngineEvent};
use eframe::egui::{self, Color32};
use std::sync::mpsc::Receiver;
use std::time::Duration;

/// Estado del indicador de calidad de una llamada: un tracker por sentido y por medio.
pub struct QualityPanel {
    _thresholds: QualityThresholds,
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
            _thresholds: thresholds,
        }
    }

    /// Registra un evento de calidad en `now` (tiempo desde el inicio de la llamada).
    pub fn on_event(&mut self, _ev: &CallQualityEvent, _now: Duration) {}

    /// Nivel de la llamada en `now`: el peor de los cuatro sentidos y medios.
    pub fn level(&self, _now: Duration) -> QualityLevel {
        QualityLevel::SinDatos
    }

    pub fn view(&self, _now: Duration) -> QualityView {
        QualityView {
            label: "Sin datos",
            color: Color32::GRAY,
            rows: Vec::new(),
        }
    }

    pub fn toggle_detail(&mut self) {}

    pub fn detail_open(&self) -> bool {
        false
    }
}

/// Dibuja la fila del título con el indicador a la derecha; al pulsarlo abre o cierra el detalle.
pub fn show_header(_ui: &mut egui::Ui, _panel: &mut QualityPanel, _now: Duration) {}

/// Dibuja la ventana de detalle, si está abierta.
pub fn show_detail(_ctx: &egui::Context, _panel: &QualityPanel, _now: Duration) {}

/// Vacía los eventos pendientes en orden: la calidad va al panel y cada `Bye` a `on_bye`.
pub fn drain_engine_events(
    _rx: &Receiver<EngineEvent>,
    _panel: &mut QualityPanel,
    _now: Duration,
    _on_bye: impl FnMut(u32),
) {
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
