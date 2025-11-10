use crate::client::camera::{CameraController, RgbFrame};
use crate::client::connection::Connection;
use crate::client::peer::SharedPeerState;
use crate::rtc_engine::RtcEngine;
use eframe::egui;
use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, atomic::AtomicBool};

use crate::rtc_engine::EngineEvent;

pub struct VideoScreen {
    pub peer_state: SharedPeerState,
    pub camera_controller: Option<Arc<CameraController>>,
    pub remote_textures: HashMap<String, egui::TextureHandle>,
    pub status: String,
    pub running: Arc<AtomicBool>,
    pub connection: Arc<Connection>,
    rgb_receivers: Arc<Mutex<HashMap<Option<u32>, Receiver<RgbFrame>>>>,
    local_cam_texture: Option<egui::TextureHandle>,
    engine: Arc<RtcEngine>,
    event_rx: Arc<Mutex<Option<Receiver<EngineEvent>>>>,
    last_notification: Option<(String, std::time::Instant)>,
}

impl VideoScreen {
    pub fn new(
        peer_state: SharedPeerState,
        camera_controller: Option<Arc<CameraController>>,
        running: Arc<AtomicBool>,
        connection: Arc<Connection>,
        rgb_receivers: Arc<Mutex<HashMap<Option<u32>, Receiver<RgbFrame>>>>,
        engine: Arc<RtcEngine>,
        event_rx: Arc<Mutex<Option<Receiver<EngineEvent>>>>,
    ) -> Self {
        Self {
            peer_state,
            camera_controller,
            remote_textures: HashMap::new(),
            status: "Transmisión activa".into(),
            running,
            connection,
            rgb_receivers,
            local_cam_texture: None,
            engine,
            event_rx,
            last_notification: None,
        }
    }

    //* Punto de entrada principal de la pantalla de videollamada
    /// Devuelve true si la UI debe volver a la pantalla SDP (llamada finalizada)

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
                        let key = format!("remote_{}", ssrc);
                        if self.remote_textures.remove(&key).is_some() {
                            self.status = format!("Peer {} se ha desconectado", ssrc);
                            ctx.request_repaint();
                        }

                        // TODO: Mejorar la notificación visual
                        self.last_notification = Some((
                            format!("El usuario con SSRC {} se desconectó", ssrc),
                            std::time::Instant::now(),
                        ));
                    }
                }
            }
        }
    }

    //* Módulo 2: Mostrar notificaciones visuales
    fn show_notifications(&mut self, ctx: &egui::Context) {
        // Notificaciones RTCP (como BYE)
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
                        .show(ctx, |ui| {
                            ui.label(msg);
                        });
                }
            }
        }
    }

    //* Módulo 3: Controles superiores (botones)
    fn show_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, should_go_to_sdp: &mut bool) {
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
        let mut guard = self.rgb_receivers.lock().unwrap();

        for (origin, rx) in guard.iter_mut() {
            if let Ok(frame) = rx.try_recv() {
                let color_image = egui::ColorImage::from_rgb(
                    [frame.width as usize, frame.height as usize],
                    &frame.buffer,
                );

                // --- Local ---
                if origin.is_none() {
                    match &mut self.local_cam_texture {
                        Some(tex) => tex.set(color_image, egui::TextureOptions::LINEAR),
                        None => {
                            let tex = ctx.load_texture(
                                "local_cam",
                                color_image,
                                egui::TextureOptions::LINEAR,
                            );
                            self.local_cam_texture = Some(tex);
                        }
                    }
                }
                // --- Remoto ---
                else if let Some(ssrc) = frame.ssrc {
                    let key = format!("remote_{}", ssrc);
                    let entry = self.remote_textures.entry(key.clone());
                    let tex = entry.or_insert_with(|| {
                        ctx.load_texture(&key, color_image.clone(), egui::TextureOptions::LINEAR)
                    });
                    tex.set(color_image, egui::TextureOptions::LINEAR);
                }
            }
        }
    }


    //* Módulo 5: Mostrar cámaras
    fn show_videos(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if let Some(tex) = &self.local_cam_texture {
                ui.group(|ui| {
                    ui.label("Cámara local:");
                    ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(320.0, 240.0)));
                });
            }

            for (key, tex) in &self.remote_textures {
                ui.group(|ui| {
                    ui.label(format!("Remoto ({})", key));
                    ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(320.0, 240.0)));
                });
            }
        });
    }


}
