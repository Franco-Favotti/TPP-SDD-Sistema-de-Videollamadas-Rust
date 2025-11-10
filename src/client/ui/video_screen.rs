use crate::{client::camera::CameraController, rtc_engine::EngineEvent};
use crate::client::camera::RgbFrame;
use crate::client::connection::Connection;
use crate::client::peer::SharedPeerState;
use crate::rtc_engine::RtcEngine;
use eframe::egui;
use std::{
    sync::{
        Arc, Mutex,
        mpsc::Receiver,
        atomic::AtomicBool,
    },
};

pub struct VideoScreen {
    pub peer_state: SharedPeerState,
    pub camera_controller: Option<Arc<CameraController>>,
    pub status: String,
    pub running: Arc<AtomicBool>,
    pub connection: Arc<Connection>,
    pub engine: Arc<RtcEngine>,

    local_rx: Arc<Mutex<Option<Receiver<RgbFrame>>>>,
    remote_rx: Arc<Mutex<Option<Receiver<RgbFrame>>>>,

    local_texture: Option<egui::TextureHandle>,
    remote_texture: Option<egui::TextureHandle>,

    event_rx: Arc<Mutex<Option<Receiver<EngineEvent>>>>,
    last_notification: Option<(String, std::time::Instant)>,
}

impl VideoScreen {
    pub fn new(
        peer_state: SharedPeerState,
        camera_controller: Option<Arc<CameraController>>,
        running: Arc<AtomicBool>,
        connection: Arc<Connection>,
        local_rx: Arc<Mutex<Option<Receiver<RgbFrame>>>>,
        remote_rx: Arc<Mutex<Option<Receiver<RgbFrame>>>>,
        engine: Arc<RtcEngine>,
        event_rx: Arc<Mutex<Option<Receiver<EngineEvent>>>>,
    ) -> Self {
        Self {
            peer_state,
            camera_controller,
            status: "Transmisión activa".into(),
            running,
            connection,
            engine,
            local_rx,
            remote_rx,
            local_texture: None,
            remote_texture: None,
            event_rx,
            last_notification: None,
        }
    }

    pub fn update(&mut self, ctx: &egui::Context) -> bool {
        let mut should_go_to_sdp = false;

        self.process_engine_events(ctx);
        self.show_notifications(ctx);
        self.process_rgb_frames(ctx);

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Bogosoft - Videollamada");
            ui.separator();

            self.show_controls(ui, ctx, &mut should_go_to_sdp);
            self.show_videos(ui);
            ui.separator();
            ui.label(&self.status);
        });

        should_go_to_sdp
    }

    //* Módulo 1: Eventos (BYE u otros)
    fn process_engine_events(&mut self, ctx: &egui::Context) {
        let mut guard = self.event_rx.lock().unwrap();
        if let Some(rx) = guard.as_mut() {
            while let Ok(event) = rx.try_recv() {
                match event {
                    EngineEvent::Bye(ssrc) => {
                        self.status = format!("Peer {} se ha desconectado", ssrc);
                        self.remote_texture = None;
                        self.last_notification = Some((
                            format!("El usuario con SSRC {} se desconectó", ssrc),
                            std::time::Instant::now(),
                        ));
                        ctx.request_repaint();
                    }
                }
            }
        }
    }
    //* Módulo 2: Mostrar notificaciones visuales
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
        // Eventos que vienen del PeerState (como desconexiones)4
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

    //* Módulo 3: Controles superiores (botones)
    fn show_controls(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        should_go_to_sdp: &mut bool,
    ) {
        if let Some(ctrl) = &self.camera_controller {
            ui.horizontal(|ui| {
                if ui.button("Camara ON").clicked() {
                    ctrl.start_camera();
                    self.status = "Camara: ON".to_string();
                }
                if ui.button("Camara OFF").clicked() {
                    ctrl.stop_camera();
                    self.status = "Camara: OFF".to_string();
                }
                if ui.button("Cerrar programa").clicked() {
                    self.running.store(false, std::sync::atomic::Ordering::SeqCst);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                if ui.button("Finalizar llamada").clicked() {
                    if let Some(ctrl) = &self.camera_controller {
                        ctrl.stop_camera();
                    }
                    self.engine.send_bye();
                    *should_go_to_sdp = true;
                }
            });
        }
    }

    //* Módulo 4: Procesar frames RGB
    fn process_rgb_frames(&mut self, ctx: &egui::Context) {
        // Local
        if let Ok(mut guard) = self.local_rx.lock() {
            if let Some(rx) = guard.as_mut() {
                if let Ok(frame) = rx.try_recv() {
                    let img = egui::ColorImage::from_rgb(
                        [frame.width as usize, frame.height as usize],
                        &frame.buffer,
                    );
                    match &mut self.local_texture {
                        Some(tex) => tex.set(img, egui::TextureOptions::LINEAR),
                        None => {
                            let tex = ctx.load_texture(
                                "local_cam",
                                img,
                                egui::TextureOptions::LINEAR,
                            );
                            self.local_texture = Some(tex);
                        }
                    }
                }
            }
        }

        // Remoto
        if let Ok(mut guard) = self.remote_rx.lock() {
            if let Some(rx) = guard.as_mut() {
                if let Ok(frame) = rx.try_recv() {
                    let img = egui::ColorImage::from_rgb(
                        [frame.width as usize, frame.height as usize],
                        &frame.buffer,
                    );
                    match &mut self.remote_texture {
                        Some(tex) => tex.set(img, egui::TextureOptions::LINEAR),
                        None => {
                            let tex = ctx.load_texture(
                                "remote_cam",
                                img,
                                egui::TextureOptions::LINEAR,
                            );
                            self.remote_texture = Some(tex);
                        }
                    }
                }
            }
        }
    }


    //* Módulo 5: Mostrar cámaras
    fn show_videos(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if let Some(tex) = &self.local_texture {
                ui.group(|ui| {
                    ui.label("Cámara local:");
                    ui.add(
                        egui::Image::new(tex)
                            .fit_to_exact_size(egui::vec2(320.0, 240.0)),
                    );
                });
            }

            if let Some(tex) = &self.remote_texture {
                ui.group(|ui| {
                    ui.label("Remoto:");
                    ui.add(
                        egui::Image::new(tex)
                            .fit_to_exact_size(egui::vec2(320.0, 240.0)),
                    );
                });
            }
        });
    }
}
