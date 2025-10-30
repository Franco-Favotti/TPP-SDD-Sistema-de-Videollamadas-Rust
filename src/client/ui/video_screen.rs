use crate::client::camera::{CameraController, SharedFrame};
use crate::client::peer::SharedPeerState;
use eframe::egui;
use std::collections::HashMap;
use std::sync::{Arc, atomic::AtomicBool};

pub struct VideoScreen {
    pub peer_state: SharedPeerState,
    pub local_frame_camera: SharedFrame,
    pub camera_controller: Option<Arc<CameraController>>,
    pub remote_textures: HashMap<String, egui::TextureHandle>,
    pub status: String,
    pub running: Arc<AtomicBool>,
}

impl VideoScreen {
    pub fn new(
        peer_state: SharedPeerState,
        local_frame_camera: SharedFrame,
        camera_controller: Option<Arc<CameraController>>,
        running: Arc<AtomicBool>,
    ) -> Self {
        Self {
            peer_state,
            local_frame_camera,
            camera_controller,
            remote_textures: HashMap::new(),
            status: "Transmisión activa".into(),
            running,
        }
    }

    pub fn update(&mut self, ctx: &egui::Context) {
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
                });
            }

            let (frame_lock, _) = &*self.local_frame_camera;
            if let Ok(frame_lock) = frame_lock.lock() {
                if let Some(frame) = &*frame_lock {
                    let (w, h) = frame.dimensions();
                    let color_image =
                        egui::ColorImage::from_rgb([w as usize, h as usize], frame.as_raw());

                    let texture = ctx.load_texture(
                        "local_cam",
                        color_image.clone(),
                        egui::TextureOptions::LINEAR,
                    );

                    ui.group(|ui| {
                        ui.label("Cámara local:");
                        ui.add(
                            egui::Image::new(&texture).fit_to_exact_size(egui::vec2(320.0, 240.0)),
                        );
                    });
                } else {
                    ui.label("Esperando frame local...");
                }
            }

            ui.separator();
            ui.heading("Cámaras remotas:");

            if let Ok(state) = self.peer_state.lock() {
                for (peer_id, shared_frame) in &state.peers_frames {
                    let (lock, _) = &**shared_frame;
                    if let Ok(frame_lock) = lock.lock()
                        && let Some(frame) = &*frame_lock
                    {
                        let (w, h) = frame.dimensions();
                        println!(
                            "Frame {}x{}, raw size: {}, expected: {}",
                            w,
                            h,
                            frame.as_raw().len(),
                            (w * h * 3) as usize
                        );

                        let color_image =
                            egui::ColorImage::from_rgb([w as usize, h as usize], frame.as_raw());
                        let peer_id_str = peer_id.0.clone();

                        let entry = self.remote_textures.entry(peer_id_str.clone());
                        let tex = entry.or_insert_with(|| {
                            ctx.load_texture(
                                &peer_id_str,
                                color_image.clone(),
                                egui::TextureOptions::LINEAR,
                            )
                        });
                        tex.set(color_image, egui::TextureOptions::LINEAR);

                        ui.group(|ui| {
                            ui.label(format!("Peer: {}", peer_id_str));
                            ui.add(
                                egui::Image::new(&*tex).fit_to_exact_size(egui::vec2(320.0, 240.0)),
                            );
                        });
                    }
                }
            }

            ui.separator();
            ui.label(&self.status);
        });
    }
}
