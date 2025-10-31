use crate::client::camera::{CameraController, SharedFrame};
use crate::client::peer::SharedPeerState;
use crate::client::rtp::RtpSession;
use eframe::egui;
use std::collections::HashMap;
use std::sync::{Arc, atomic::AtomicBool};
use crate::client::rtcp;

pub struct VideoScreen {
    pub peer_state: SharedPeerState,
    pub local_frame_camera: SharedFrame,
    pub camera_controller: Option<Arc<CameraController>>,
    pub remote_textures: HashMap<String, egui::TextureHandle>,
    pub status: String,
    pub running: Arc<AtomicBool>,
    pub socket: Arc<std::net::UdpSocket>,
    pub rtp_session: Arc<RtpSession>,
}

impl VideoScreen {
    pub fn new(
        peer_state: SharedPeerState,
        local_frame_camera: SharedFrame,
        camera_controller: Option<Arc<CameraController>>,
        running: Arc<AtomicBool>,
        socket: Arc<std::net::UdpSocket>,
        rtp_session: Arc<RtpSession>,
    ) -> Self {
        Self {
            peer_state,
            local_frame_camera,
            camera_controller,
            remote_textures: HashMap::new(),
            status: "Transmisión activa".into(),
            running,
            socket,
            rtp_session,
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
                    if ui.button("Finalizar llamada").clicked() {
                        // Detenemos la cámara primero
                        if let Some(ctrl) = &self.camera_controller {
                            ctrl.stop_camera();
                        }

                        // Enviamos RTCP BYE a todos los peers activos
                        if let Ok(state) = self.peer_state.lock() {
                            for peer_info in state.get_active_peers() {
                                let _ = rtcp::send_bye(
                                    &self.socket,
                                    &peer_info.remote_addr.to_string(),
                                    self.rtp_session.ssrc(),
                                    Some(format!("Cierre de sesión con {}", peer_info.id.0)),
                                );
                                println!("[RTCP] Enviado BYE a {}", peer_info.remote_addr);
                            }
                        }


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
