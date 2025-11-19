use crate::client::packets::rtc_engine::{EngineEvent, RtcEngine};
use crate::{client::camera::CameraController};
use crate::client::camera::RgbFrame;
use crate::client::peer::SharedPeerState;
use eframe::egui;
use std::{
    sync::{Arc, Mutex, mpsc::Receiver},
    time::Instant,
};

pub struct VideoScreen {
 
    peer_state: SharedPeerState,
    engine: Arc<RtcEngine>,

    camera_controller: Option<Arc<CameraController>>,
    status: String,
    local_rx: Arc<Mutex<Option<Receiver<RgbFrame>>>>,
    remote_rx: Arc<Mutex<Option<Receiver<RgbFrame>>>>,

    local_texture: Option<egui::TextureHandle>,
    remote_texture: Option<egui::TextureHandle>,

    event_rx: Arc<Mutex<Option<Receiver<EngineEvent>>>>,
    last_notification: Option<(String, Instant)>,

    close_requested: bool,
}

impl VideoScreen {
  
    pub fn new(
        peer_state: SharedPeerState,
        camera_controller: Option<Arc<CameraController>>,
        local_rx: Arc<Mutex<Option<Receiver<RgbFrame>>>>,
        remote_rx: Arc<Mutex<Option<Receiver<RgbFrame>>>>,
        engine: Arc<RtcEngine>,
        event_rx: Arc<Mutex<Option<Receiver<EngineEvent>>>>,
    ) -> Self {
        Self {
            peer_state,
            camera_controller,
            engine,
            status: "Transmisión activa".into(),

            local_rx,
            remote_rx,
            local_texture: None,
            remote_texture: None,

            event_rx,
            last_notification: None,

            close_requested: false,
        }
    }

    pub fn update(&mut self, ctx: &egui::Context) -> bool {
        // 1. Procesar eventos (aquí detectamos si el OTRO cortó)
        self.process_engine_events(ctx);
        
        self.show_notifications(ctx);
        self.process_rgb_frames(ctx);

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Bogosoft - Videollamada");
            ui.separator();

            // 2. Mostrar controles (aquí detectamos si TÚ cortaste)
            self.show_controls(ui, ctx); 
            
            self.show_videos(ui);
            ui.separator();
            ui.label(&self.status);
        });

        // 3. Devolver true si cualquiera de los dos pidió salir
        self.close_requested
    }

    //* Módulo 1: Eventos (BYE u otros)
    fn process_engine_events(&mut self, ctx: &egui::Context) {
        let mut guard = self.event_rx.lock().unwrap();
        if let Some(rx) = guard.as_mut() {
            while let Ok(event) = rx.try_recv() {
                match event {
                    EngineEvent::Bye(ssrc) => {
                        println!("[VideoScreen] Recibido BYE de {}", ssrc);
                        self.status = format!("Peer {} finalizó la llamada", ssrc);
                        
                        // IMPORTANTE: Activamos la bandera para salir
                        self.close_requested = true; 

                        if let Some(ctrl) = &self.camera_controller {
                            ctrl.stop_camera();
                        }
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
    fn show_controls(&mut self, ui: &mut egui::Ui, _ctx: &egui::Context) {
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
                
                // BOTÓN FINALIZAR
                if ui.button("Finalizar llamada").clicked() {
                    // 1. Parar hardware
                    ctrl.stop_camera();
                    // 2. Avisar al otro
                    self.engine.send_bye();
                    // 3. IMPORTANTE: Activamos la bandera para salir
                    self.close_requested = true;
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
