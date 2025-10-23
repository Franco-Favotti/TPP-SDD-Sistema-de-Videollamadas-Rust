use crate::client::camera::{CameraController, SharedFrame};
use crate::client::peer::SharedPeerState;
use crate::client::sdp::Sdp;
use crate::client::sdp::sdp_parser::parse_sdp_from_string;
use arboard::Clipboard;
use eframe::egui;
use std::sync::{Arc, atomic::AtomicBool};

pub struct GuiApp {
    local_sdp: String,
    remote_sdp: String,
    peer_state: SharedPeerState,
    local_frame_camera: SharedFrame,
    camera_controller: Option<Arc<CameraController>>,
    texture_handle: Option<egui::TextureHandle>,
    status: String,
    running: Arc<AtomicBool>,
}

impl GuiApp {
    pub fn new(
        sdp: Sdp,
        peer_state: SharedPeerState,
        camera_controller: Option<Arc<CameraController>>,
        local_frame_camera: SharedFrame,
        running: Arc<AtomicBool>,
    ) -> Self {
        let local_sdp = sdp.to_string();
        Self {
            local_sdp: local_sdp.clone(),
            remote_sdp: String::new(),
            peer_state,
            local_frame_camera,
            camera_controller,
            texture_handle: None,
            status: "Listo".to_string(),
            running,
        }
    }

    fn copy_local_sdp_to_clipboard(&mut self) -> Result<(), String> {
        let mut clip = Clipboard::new().map_err(|e| format!("Clipboard init: {}", e))?;
        clip.set_text(self.local_sdp.clone())
            .map_err(|e| format!("Clipboard set: {}", e))?;
        self.status = "SDP copiado al portapapeles".to_string();
        Ok(())
    }

    fn paste_remote_sdp_from_clipboard_and_add(&mut self) -> Result<(), String> {
        let mut clip = Clipboard::new().map_err(|e| format!("Clipboard init: {}", e))?;
        let txt = clip
            .get_text()
            .map_err(|e| format!("Clipboard get: {}", e))?;
        if txt.trim().is_empty() {
            return Err("Portapapeles vacío".to_string());
        }
        self.remote_sdp = txt.clone();
        self.parse_and_add_sdp(&txt)
    }

    fn parse_and_add_sdp(&mut self, sdp_text: &str) -> Result<(), String> {
        let remote_sdp =
            parse_sdp_from_string(sdp_text).map_err(|e| format!("Error parseando SDP: {}", e))?;

        {
            let mut state = self
                .peer_state
                .lock()
                .map_err(|_| "Lock poisoned".to_string())?;
            let id = state
                .add_peer(&remote_sdp)
                .map_err(|e| format!("Add peer: {}", e))?;
            state.mark_active(&id);
            id
        };

        self.status = format!("Peer '{}' agregado", remote_sdp.ice_ufrag);
        println!("[GUI] Estado: {}", self.status);
        Ok(())
    }
}

impl eframe::App for GuiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Bogosoft - Interfaz WebRTC");

            ui.horizontal(|ui| {
                if ui.button("Copiar SDP local al portapapeles").clicked() {
                    let _ = self.copy_local_sdp_to_clipboard();
                }
                if ui
                    .button("Pegar SDP remoto desde portapapeles y agregar")
                    .clicked()
                {
                    let _ = self.paste_remote_sdp_from_clipboard_and_add();
                }
            });

            ui.separator();
            ui.label("SDP local:");
            egui::ScrollArea::vertical()
                .max_height(160.0)
                .show(ui, |ui| {
                    ui.code(&self.local_sdp);
                });

            ui.add(egui::TextEdit::multiline(&mut self.remote_sdp).desired_rows(8));

            ui.horizontal(|ui| {
                if let Some(ctrl) = &self.camera_controller {
                    if ui.button("Camara ON").clicked() {
                        ctrl.start_camera();
                        self.status = "Camara: ON".to_string();
                    }
                    if ui.button("Camara OFF").clicked() {
                        ctrl.stop_camera();
                        self.status = "Camara: OFF".to_string();
                    }
                } else {
                    ui.label("Camara no inicializada");
                }

                if ui.button("Cerrar programa").clicked() {
                    self.running
                        .store(false, std::sync::atomic::Ordering::SeqCst);
                    self.status = "Cerrando...".to_string();
                }
            });
            
            if let Ok(frame_lock) = self.local_frame_camera.lock() {
                if let Some(frame) = &*frame_lock {
                    let (w, h) = frame.dimensions();
                    let color_image = egui::ColorImage::from_rgb(
                        [w as usize, h as usize],
                        frame.as_raw(),
                    );

                    // Creamos o actualizamos la textura
                    if self.texture_handle.is_none() {
                        self.texture_handle = Some(ctx.load_texture(
                            "cam_preview",
                            color_image.clone(),
                            egui::TextureOptions::LINEAR,
                        ));
                    } else if let Some(tex) = self.texture_handle.as_mut(){ 
                        tex.set(color_image,egui::TextureOptions::LINEAR);
                    }

                    if let Some(tex) = &self.texture_handle {
                        ui.add(
                            egui::Image::new(tex)
                                .fit_to_exact_size(egui::vec2(320.0, 240.0))
                        );
                    }
                } else {
                    ui.label("Esperando frame...");
                }
            }

            ui.separator();
            ui.label(format!("Estado: {}", self.status));


        });

        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}
