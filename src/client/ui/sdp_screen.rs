/*use crate::{client::camera::CameraController, rtc_engine::RtcEngine};
use crate::client::sdp::Sdp;
use crate::client::sdp::sdp_parser::parse_sdp_from_string;
use arboard::Clipboard;
use eframe::egui;
use std::sync::{Arc, atomic::AtomicBool};

pub struct SdpScreen {
    pub local_sdp: String,
    pub remote_sdp: String,
    pub status: String,
    pub running: Arc<AtomicBool>,
    pub camera_controller: Option<Arc<CameraController>>,
    pub connected: bool,
    pub rtc_engine: Arc<RtcEngine>,
}

impl SdpScreen {
    pub fn new(
        sdp: &Sdp,
        running: Arc<AtomicBool>,
        camera_controller: Option<Arc<CameraController>>,
        rtc_engine: Arc<RtcEngine>
    ) -> Self {
        Self {
            local_sdp: sdp.to_string(),
            remote_sdp: String::new(),
            status: "Listo".into(),
            running,
            camera_controller,
            connected: false,
            rtc_engine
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
                .rtc_engine
                .peer_state
                .lock()
                .map_err(|_| "Lock poisoned".to_string())?;
            let id = state
                .add_peer(&remote_sdp)
                .map_err(|e| format!("Add peer: {}", e))?;
            state.mark_active(&id);

            if self.camera_controller.as_ref().is_some() {
                println!(
                    "[ICE] Recibido SDP remoto con {} candidatos",
                    remote_sdp.candidates.len()
                );
                // connection.ice_agent.add_remote_candidates(remote_sdp.candidates.clone());
            }

            id
        };

        self.status = format!("Peer '{}' agregado", remote_sdp.ice_ufrag);
        self.connected = true;
        Ok(())
    }

    pub fn update(&mut self, ctx: &egui::Context) -> bool {
        let mut changed_to_video = false;

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Bogosoft - Intercambio SDP");

            ui.horizontal(|ui| {
                if ui.button("Copiar SDP local").clicked() {
                    let _ = self.copy_local_sdp_to_clipboard();
                }
                if ui.button("Pegar SDP remoto y agregar").clicked() {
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
                if ui.button("Conectar").clicked() {
                    if !self.remote_sdp.is_empty() {
                        let _remote_sdp_clone = self.remote_sdp.clone();
                        if self.parse_and_add_sdp(&_remote_sdp_clone).is_ok() {
                            self.connected = true;
                            self.status = "Conectado correctamente".to_string();
                            changed_to_video = true;
                        } else {
                            self.status = "Error al conectar".to_string();
                        }
                    } else {
                        self.status = "Campo SDP remoto vacío".to_string();
                    }
                }

                if ui.button("Salir").clicked() {
                    self.running
                        .store(false, std::sync::atomic::Ordering::SeqCst);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });

            ui.separator();
            ui.label(&self.status);
        });

        changed_to_video
    }

    pub fn should_go_to_video(&self) -> bool {
        self.connected
    }
}
*/
