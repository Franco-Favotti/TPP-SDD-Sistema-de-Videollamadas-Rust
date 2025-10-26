use crate::client::camera::{CameraController, SharedFrame};
use crate::client::peer::SharedPeerState;
use crate::client::rtp::RtpPacket;
use crate::client::sdp::Sdp;
use crate::client::sdp::sdp_parser::parse_sdp_from_string;
use arboard::Clipboard;
use eframe::{NativeOptions, egui};
use std::collections::HashMap;
use std::sync::{Arc, atomic::AtomicBool};
use std::sync::{Condvar, Mutex};

#[derive(Default)]
pub struct LoginWindow {
    username: String,
    accepted: bool,
}

impl LoginWindow {
    pub fn new() -> Self {
        Self {
            username: String::new(),
            accepted: false,
        }
    }

    pub fn username(&self) -> String {
        self.username.clone()
    }

    pub fn accepted(&self) -> bool {
        self.accepted
    }
}
pub struct LoginApp {
    state: Arc<Mutex<LoginWindow>>,
}

impl LoginApp {
    pub fn new(state: Arc<Mutex<LoginWindow>>) -> Self {
        Self { state }
    }
}

impl eframe::App for LoginApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut s = self.state.lock().unwrap();

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.heading("Bienvenido a Bogosoft");
                ui.add_space(20.0);
                ui.label("Ingrese su nombre de usuario para continuar:");

                ui.add(
                    egui::TextEdit::singleline(&mut s.username)
                        .hint_text("Ejemplo: user_a")
                        .desired_width(200.0),
                );

                ui.add_space(10.0);

                if ui.button("Aceptar").clicked() && !s.username.trim().is_empty() {
                    s.accepted = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }

                ui.add_space(10.0);
                if ui.button("Cancelar").clicked() {
                    std::process::exit(0);
                }
            });
        });
    }
}

pub fn pedir_username() -> Option<String> {
    let shared = Arc::new(Mutex::new(LoginWindow::new()));
    let shared_for_app = shared.clone();

    eframe::run_native(
        "Bogosoft - Login",
        NativeOptions::default(),
        Box::new(move |_cc| {
            Ok(Box::new(LoginApp::new(shared_for_app.clone())) as Box<dyn eframe::App>)
        }),
    )
    .ok();

    let final_state = shared.lock().unwrap();
    if final_state.accepted() {
        Some(final_state.username().trim().to_string())
    } else {
        None
    }
}

pub struct GuiApp {
    local_sdp: String,
    remote_sdp: String,
    peer_state: SharedPeerState,
    local_frame_camera: SharedFrame,
    camera_controller: Option<Arc<CameraController>>,
    texture_handle: Option<egui::TextureHandle>,
    status: String,
    running: Arc<AtomicBool>,
    remote_textures: HashMap<String, egui::TextureHandle>, // ID del peer → textura
    remote_frames: HashMap<String, SharedFrame>,           // último frame decodificado
    username: String,
}

impl GuiApp {
    pub fn new(
        sdp: Sdp,
        peer_state: SharedPeerState,
        camera_controller: Option<Arc<CameraController>>,
        local_frame_camera: SharedFrame,
        running: Arc<AtomicBool>,
        username: String,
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
            remote_textures: HashMap::new(),
            remote_frames: HashMap::new(),
            username,
        }
    }

    pub fn update_remote_shared_frame_from_rtp(
        &mut self,
        peer_id: &str,
        rtp_packet: &RtpPacket,
    ) -> Result<(), String> {
        // Decodificar imagen desde el payload
        let img = image::load_from_memory(&rtp_packet.payload)
            .map_err(|e| format!("Error decodificando imagen: {}", e))?
            .to_rgb8();

        // Obtener o crear SharedFrame
        let shared = self
            .remote_frames
            .entry(peer_id.to_string())
            .or_insert_with(|| Arc::new((Mutex::new(None), Condvar::new())));

        // Actualizar el frame
        let (lock, cvar) = &**shared;
        {
            let mut frame_lock = lock.lock().map_err(|_| "Lock poisoned")?;
            *frame_lock = Some(img);
        }
        cvar.notify_all();

        Ok(())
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
            ui.horizontal(|ui| {
                ui.heading(format!("Usuario: {}", self.username));
            });
            ui.separator();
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

            // Cámara local
            let (frame_lock, _) = &*self.local_frame_camera;
            if let Ok(frame_lock) = frame_lock.lock() {
                if let Some(frame) = &*frame_lock {
                    let (w, h) = frame.dimensions();
                    let color_image =
                        egui::ColorImage::from_rgb([w as usize, h as usize], frame.as_raw());

                    if self.texture_handle.is_none() {
                        self.texture_handle = Some(ctx.load_texture(
                            "cam_preview",
                            color_image.clone(),
                            egui::TextureOptions::LINEAR,
                        ));
                    } else if let Some(tex) = self.texture_handle.as_mut() {
                        tex.set(color_image, egui::TextureOptions::LINEAR);
                    }

                    if let Some(tex) = &self.texture_handle {
                        ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(320.0, 240.0)));
                    }
                } else {
                    ui.label("Esperando frame...");
                }
            }

            ui.separator();
            ui.heading("Cámaras remotas");

            // 🔸 Leer frames directamente desde peer_state
            if let Ok(state) = self.peer_state.lock() {
                println!("[GUI DEBUG] Peers conectados: {}", state.peers_frames.len());

                if state.peers_frames.is_empty() {
                    ui.label("No hay peers conectados");
                }

                for (peer_id, shared_frame) in &state.peers_frames {
                    println!("[GUI DEBUG] Procesando peer: {}", peer_id.0);

                    let (lock, _) = &**shared_frame;
                    match lock.lock() {
                        Ok(frame_lock) => {
                            if let Some(frame) = &*frame_lock {
                                println!(
                                    "[GUI DEBUG] Frame disponible para peer {}: {}x{}",
                                    peer_id.0,
                                    frame.width(),
                                    frame.height()
                                );

                                let (w, h) = frame.dimensions();
                                let color_image = egui::ColorImage::from_rgb(
                                    [w as usize, h as usize],
                                    frame.as_raw(),
                                );

                                // Crear o actualizar textura
                                let peer_id_str = peer_id.0.clone();
                                let entry = self.remote_textures.entry(peer_id_str.clone());
                                let tex = entry.or_insert_with(|| {
                                    println!(
                                        "[GUI DEBUG] Creando nueva textura para peer {}",
                                        peer_id_str
                                    );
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
                                        egui::Image::new(&*tex)
                                            .fit_to_exact_size(egui::vec2(320.0, 240.0)),
                                    );
                                });
                            } else {
                                println!("[GUI DEBUG] Peer {} no tiene frame aún", peer_id.0);
                                ui.label(format!("Peer {}: esperando frame...", peer_id.0));
                            }
                        }
                        Err(e) => {
                            println!(
                                "[GUI DEBUG] Error obteniendo lock para peer {}: {:?}",
                                peer_id.0, e
                            );
                            ui.label(format!("Peer {}: error de lock", peer_id.0));
                        }
                    }
                }
            } else {
                println!("[GUI DEBUG] No se pudo obtener lock de peer_state");
                ui.label("Error: no se pudo acceder al estado de peers");
            }
        });

        ctx.request_repaint_after(std::time::Duration::from_millis(33)); // 30 FPS
    }
}
