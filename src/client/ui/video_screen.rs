use crate::client::call::rtc_engine::{EngineEvent, RtcEngine, RtcpSource, RtcpStats};
use crate::client::camera::CameraController;
use crate::client::camera::RgbFrame;
use crate::client::peer::SharedPeerState;
use crate::logger::Logger;
use eframe::egui;
use std::{
    sync::{mpsc::Receiver, Arc},
    time::Instant,
};

pub struct VideoScreen {
    peer_state: SharedPeerState,

    camera_controller: Arc<CameraController>,
    status: String,
    local_rx: Receiver<RgbFrame>,
    remote_rx: Receiver<RgbFrame>,

    local_texture: Option<egui::TextureHandle>,
    remote_texture: Option<egui::TextureHandle>,

    event_rx: Receiver<EngineEvent>,
    last_notification: Option<(String, Instant)>,

    engine: Arc<RtcEngine>,
    is_muted: bool,

    close_requested: bool,
    logger: Logger,
    sr_stats: Option<RtcpStats>,
    rr_stats: Option<RtcpStats>,
}

impl VideoScreen {
    pub fn new(
        peer_state: SharedPeerState,
        camera_controller: Arc<CameraController>,
        local_rx: Receiver<RgbFrame>,
        remote_rx: Receiver<RgbFrame>,
        event_rx: Receiver<EngineEvent>,
        engine: Arc<RtcEngine>,
        logger: Logger,
    ) -> Self {
        Self {
            peer_state,
            camera_controller,
            status: "Transmisión activa".into(),

            local_rx,
            remote_rx,
            local_texture: None,
            remote_texture: None,

            event_rx,
            last_notification: None,

            engine,
            is_muted: false,

            close_requested: false,
            logger,
            sr_stats: None,
            rr_stats: None,
        }
    }

    pub fn update(&mut self, ctx: &egui::Context) -> bool {
        self.process_engine_events(ctx);

        self.show_notifications(ctx);
        self.show_stats(ctx);
        self.process_rgb_frames(ctx);

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Bogosoft - Videollamada");
            ui.separator();

            self.show_controls(ui, ctx);

            self.show_videos(ui);
            ui.separator();
            ui.label(&self.status);
        });

        self.close_requested
    }

    fn process_engine_events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.event_rx.try_recv() {
            match event {
                EngineEvent::Bye(ssrc) => {
                    self.logger
                        .info(format!("[VideoScreen] Recibido BYE de {}", ssrc));
                    self.status = format!("Peer {} finalizó la llamada", ssrc);
                    self.close_requested = true;
                    self.camera_controller.stop_camera();
                    ctx.request_repaint();
                }
                EngineEvent::RtcpStats(stats) => match stats.source {
                    RtcpSource::Sr => self.sr_stats = Some(stats),
                    RtcpSource::Rr => self.rr_stats = Some(stats),
                },
            }
        }
    }

    fn show_notifications(&mut self, ctx: &egui::Context) {
        if let Some((msg, time)) = &self.last_notification {
            if time.elapsed().as_secs() < 5 {
                egui::Window::new("Notificación")
                    .anchor(egui::Align2::RIGHT_TOP, [-10.0, 10.0])
                    .title_bar(false)
                    .resizable(false)
                    .show(ctx, |ui| {
                        ui.label(
                            egui::RichText::new(msg)
                                .color(egui::Color32::LIGHT_RED)
                                .size(16.0)
                                .strong(),
                        );
                    });
            } else {
                self.last_notification = None;
            }
        }

        if let Ok(state) = self.peer_state.lock() {
            if let Some((msg, ts)) = &state.last_event {
                if ts.elapsed().as_secs() < 4 {
                    egui::Window::new("Evento del sistema")
                        .anchor(egui::Align2::RIGHT_TOP, [-10.0, 70.0])
                        .title_bar(false)
                        .resizable(false)
                        .show(ctx, |ui| ui.label(msg));
                }
            }
        }
    }

    fn show_controls(&mut self, ui: &mut egui::Ui, _ctx: &egui::Context) {
        ui.horizontal(|ui| {
            // -------- CAMARA ON / OFF --------
            if ui.button("Camara ON").clicked() {
                self.camera_controller.start_camera();
                self.status = "Camara: ON".to_string();
            }

            if ui.button("Camara OFF").clicked() {
                self.camera_controller.stop_camera();
                self.status = "Camara: OFF".to_string();
            }

            // -------- MUTE / UNMUTE --------
            let mute_label = if self.is_muted {
                "Unmute"
            } else {
                "Mute"
            };

            if ui.button(mute_label).clicked() {
                self.is_muted = !self.is_muted;
                self.engine.set_audio_mute(self.is_muted);

                if self.is_muted {
                    self.status = "Micrófono muteado".to_string();
                } else {
                    self.status = "Micrófono activo".to_string();
                }
            }

            if ui.button("Finalizar llamada").clicked() {
                self.close_requested = true;
            }
        });
    }



    fn process_rgb_frames(&mut self, ctx: &egui::Context) {
        // LOCAL
        if let Ok(frame) = self.local_rx.try_recv() {
            let img = egui::ColorImage::from_rgb(
                [frame.width as usize, frame.height as usize],
                &frame.buffer,
            );
            match &mut self.local_texture {
                Some(tex) => tex.set(img, egui::TextureOptions::LINEAR),
                None => {
                    let tex = ctx.load_texture("local_cam", img, egui::TextureOptions::LINEAR);
                    self.local_texture = Some(tex);
                }
            }
        }

        // REMOTO
        if let Ok(frame) = self.remote_rx.try_recv() {
            let img = egui::ColorImage::from_rgb(
                [frame.width as usize, frame.height as usize],
                &frame.buffer,
            );
            match &mut self.remote_texture {
                Some(tex) => tex.set(img, egui::TextureOptions::LINEAR),
                None => {
                    let tex = ctx.load_texture("remote_cam", img, egui::TextureOptions::LINEAR);
                    self.remote_texture = Some(tex);
                }
            }
        }
    }

    fn show_videos(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if let Some(tex) = &self.local_texture {
                ui.group(|ui| {
                    ui.label("Cámara local:");
                    ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(320.0, 240.0)));
                });
            }

            if let Some(tex) = &self.remote_texture {
                ui.group(|ui| {
                    ui.label("Remoto:");
                    ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(320.0, 240.0)));
                });
            }
        });
    }

    fn show_stats(&self, ctx: &egui::Context) {
        if self.sr_stats.is_some() || self.rr_stats.is_some() {
            egui::Window::new("Estadísticas de Red (RTCP)")
                .anchor(egui::Align2::LEFT_BOTTOM, [10.0, -10.0])
                .title_bar(true)
                .resizable(false)
                .show(ctx, |ui| {
                    if let Some(stats) = &self.sr_stats {
                        ui.strong("SR (Recepción):");
                        ui.label(format!("Jitter: {:.2} ms", stats.jitter_ms));
                        ui.label(format!("Pérdida (frac): {}", stats.fraction_lost));
                        ui.label(format!("Pérdida (acum): {}", stats.cumulative_lost));
                        ui.label(format!("Secuencia más alta: {}", stats.highest_seq));
                        ui.separator();
                    }

                    if let Some(stats) = &self.rr_stats {
                        ui.strong("RR (Transmisión):");
                        ui.label(format!("Jitter: {:.2} ms", stats.jitter_ms));
                        ui.label(format!("Pérdida (frac): {}", stats.fraction_lost));
                        ui.label(format!("Pérdida (acum): {}", stats.cumulative_lost));
                        ui.label(format!("Secuencia más alta: {}", stats.highest_seq));
                    }
                });
        }
    }
}
