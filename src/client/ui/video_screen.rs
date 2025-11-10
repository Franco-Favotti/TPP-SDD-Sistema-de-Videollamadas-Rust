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
    rgb_rx_ui: Arc<Mutex<Option<Receiver<RgbFrame>>>>,
    local_cam_texture: Option<egui::TextureHandle>,
    engine: Arc<RtcEngine>,
    event_rx: Arc<Mutex<Option<Receiver<EngineEvent>>>>,
}

impl VideoScreen {
    pub fn new(
        peer_state: SharedPeerState,
        camera_controller: Option<Arc<CameraController>>,
        running: Arc<AtomicBool>,
        connection: Arc<Connection>,
        rgb_rx_ui: Arc<Mutex<Option<Receiver<RgbFrame>>>>,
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
            rgb_rx_ui,
            local_cam_texture: None,
            engine,
            event_rx,
        }
    }

    /// Devuelve true si la UI debe volver a la pantalla SDP (llamada finalizada)
    pub fn update(&mut self, ctx: &egui::Context) -> bool {
        let mut should_go_to_sdp = false;

        // Procesar eventos del engine
        {
            let mut guard = self.event_rx.lock().unwrap();
            if let Some(rx) = guard.as_mut() {
                while let Ok(event) = rx.try_recv() {
                    match event {
                        EngineEvent::Bye(ssrc) => {
                            // Eliminar textura del peer que se desconectó
                            let key = format!("remote_{}", ssrc);
                            if self.remote_textures.remove(&key).is_some() {
                                self.status = format!("Peer {} se ha desconectado", ssrc);
                                ctx.request_repaint();
                            }
                        }
                    }
                }
            }
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Bogosoft - Videollamada");
            ui.separator();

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
                        self.running
                            .store(false, std::sync::atomic::Ordering::SeqCst);
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if ui.button("Finalizar llamada").clicked() {
                        // Detenemos la cámara primero
                        if let Some(ctrl) = &self.camera_controller {
                            ctrl.stop_camera();
                        }
                        self.engine.send_bye();
                        should_go_to_sdp = true;
                    }
                });
            }
            {
                let mut guard = self.rgb_rx_ui.lock().unwrap();
                if let Some(rx) = guard.as_mut() {
                    if let Ok(frame) = rx.try_recv() {
                        let color_image = egui::ColorImage::from_rgb(
                            [frame.width as usize, frame.height as usize],
                            &frame.buffer,
                        );

                        if let Some(ssrc) = frame.ssrc {
                            // Frame remoto
                            let key = format!("remote_{}", ssrc);
                            let entry = self.remote_textures.entry(key.clone());
                            let tex = entry.or_insert_with(|| {
                                ctx.load_texture(
                                    &key,
                                    color_image.clone(),
                                    egui::TextureOptions::LINEAR,
                                )
                            });
                            tex.set(color_image, egui::TextureOptions::LINEAR);
                        } else {
                            // Frame local (cámara)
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
                    }
                }
            }

            ui.horizontal_wrapped(|ui| {
                // Cámara local
                if let Some(tex) = &self.local_cam_texture {
                    ui.group(|ui| {
                        ui.label("Cámara local:");
                        ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(320.0, 240.0)));
                    });
                }

                // Cámaras remotas
                for (key, tex) in &self.remote_textures {
                    ui.group(|ui| {
                        ui.label(format!("Remoto ({})", key));
                        ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(320.0, 240.0)));
                    });
                }
            });

            ui.separator();
            ui.label(&self.status);
        });

        should_go_to_sdp
    }
}
