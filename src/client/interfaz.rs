use eframe::egui;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, atomic::AtomicBool};

use crate::client::camera::{CameraController, RgbFrame};
use crate::client::connection::Connection;
use crate::client::packets::rtc_engine::{EngineEvent, RtcEngine};
use crate::client::peer::SharedPeerState;
use crate::client::sdp::Sdp;

use crate::client::ui::{
    user_list_screen::{UserListScreen, CallAction},
    video_screen::VideoScreen,
};
use crate::server::servidor::ServerClient;
use crate::server::servidor::ServerMessage;

pub enum UiEvent {
    Addpeer,
    StartCamera,
    StopCamera,
    EndCall,
}

#[derive(PartialEq)]
enum ScreenState {
    UserList,
    Video,
    WaitingForAcceptance, // Nuevo estado: esperando que el otro acepte
}

pub struct GuiApp {
    screen: ScreenState,
    username: Option<String>,
    sdp_local: Sdp,
    peer_state: SharedPeerState,
    camera_controller: Option<Arc<CameraController>>,
    running: Arc<AtomicBool>,
    #[allow(dead_code)]
    remote_textures: HashMap<String, egui::TextureHandle>,
    user_list_screen: Option<UserListScreen>,
    video_screen: Option<VideoScreen>,
    connection: Arc<Connection>,
    rgb_rx_ui: Option<Arc<Mutex<Option<Receiver<RgbFrame>>>>>,
    rtc_engine: Arc<RtcEngine>,
    ui_tx: Sender<UiEvent>,
    event_rx: Option<Arc<Mutex<Option<Receiver<EngineEvent>>>>>,
    server_client: Option<Arc<Mutex<Option<ServerClient>>>>,
    server_addr: String,
    
    // Para manejo de llamadas
    waiting_for_user: Option<String>,
    remote_sdp: Option<String>,
}

impl GuiApp {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        sdp_local: Sdp,
        peer_state: SharedPeerState,
        camera_controller: Option<Arc<CameraController>>,
        running: Arc<AtomicBool>,
        username: Option<String>,
        connection: Arc<Connection>,
        rgb_rx_ui: Option<Arc<Mutex<Option<Receiver<RgbFrame>>>>>,
        rtc_engine: Arc<RtcEngine>,
        ui_tx: Sender<UiEvent>,
        event_rx: Option<Arc<Mutex<Option<Receiver<EngineEvent>>>>>,
        server_addr: String,
    ) -> Self {
        let username = username.and_then(|s| {
            let t = s.trim().to_string();
            if t.is_empty() { None } else { Some(t) }
        });

        Self {
            screen: ScreenState::UserList,
            username,
            sdp_local,
            peer_state,
            camera_controller,
            running,
            remote_textures: HashMap::new(),
            user_list_screen: None,
            video_screen: None,
            connection,
            rgb_rx_ui,
            rtc_engine,
            ui_tx,
            event_rx,
            server_client: None,
            server_addr,
            waiting_for_user: None,
            remote_sdp: None,
        }
    }

    fn register_with_server_now(&mut self, username: &str) -> Result<(), String> {
        match ServerClient::connect(&self.server_addr) {
            Ok(mut client) => {
                let sdp = self.sdp_local.to_string();
                client.register(username, &sdp)
                    .map_err(|e| format!("Error registrando: {}", e))?;

                self.server_client = Some(Arc::new(Mutex::new(Some(client))));
                println!("[GUI] Registrado en el servidor como '{}'", username);
                Ok(())
            }
            Err(e) => Err(format!("Error conectando al servidor: {}", e)),
        }
    }

    fn transition_to_video(&mut self, remote_sdp: String) {
        println!("[GUI] Transicionando a pantalla de video");
        
        // Setear el SDP remoto en la conexión
        // Aquí deberías establecer la conexión WebRTC con el remote_sdp
        // Por ejemplo: self.connection.set_remote_sdp(&remote_sdp);

        let remote_sdp = match crate::client::sdp::sdp_parser::parse_sdp_from_string(&remote_sdp) {
            Ok(sdp) => sdp,
            Err(e) => {
                eprintln!("[GUI] Error parseando SDP remoto: {}", e);
                return;
            }
        };
        
        // Agregar el peer remoto al estado del peer
        {
            let mut peer_guard = self.rtc_engine.peer_state.lock().unwrap();
            match peer_guard.add_peer(&remote_sdp){
                Ok(_) => {
                    println!("[GUI] Peer remoto agregado exitosamente");
                }
                Err(e) => {
                    eprintln!("[GUI] Error agregando peer remoto: {}", e);
                    return;
                }
            }
        }

        // Iniciar cámara
        self.rtc_engine.start_camera();

        
        let local_rx: Arc<Mutex<Option<Receiver<RgbFrame>>>> = 
            Arc::new(Mutex::new(None));

        let remote_rx: Arc<Mutex<Option<Receiver<RgbFrame>>>> =
            self.rgb_rx_ui.clone()
                .unwrap_or_else(|| Arc::new(Mutex::new(None)));

        let engine_event_rx: Arc<Mutex<Option<Receiver<EngineEvent>>>> =
            self.event_rx.clone()
                .unwrap_or_else(|| Arc::new(Mutex::new(None)));

        self.video_screen = Some(VideoScreen::new(
            self.peer_state.clone(),
            self.camera_controller.clone(),
            self.running.clone(),
            self.connection.clone(),
            local_rx,
            remote_rx,
            self.rtc_engine.clone(),
            engine_event_rx,
        ));

        self.screen = ScreenState::Video;
        self.remote_sdp = None;
        self.waiting_for_user = None;
    }

    fn check_for_call_acceptance(&mut self) {
    let maybe_message = if let Some(ref server_client) = self.server_client {
        if let Ok(mut client_guard) = server_client.lock() {
            if let Some(ref mut client) = *client_guard {
                client.try_receive_message().ok().flatten()
            } else { None }
        } else { None }
    } else { None };

    if let Some(message) = maybe_message {
        match message {
            ServerMessage::CallAccepted { from, sdp } => {
                println!("[GUI] Llamada aceptada por '{}'", from);

                // Ahora sí mutamos self fuera del scope del MutexGuard
                self.remote_sdp = Some(sdp.clone());

                // Transicionar a video
                self.transition_to_video(sdp);
            }
            ServerMessage::CallRejected { from } => {
                println!("[GUI] Llamada rechazada por '{}'", from);
                self.waiting_for_user = None;
                self.screen = ScreenState::UserList;
            }
            _ => {
                println!("[GUI] Mensaje inesperado: {:?}", message);
            }
        }
    }
}

}

impl eframe::App for GuiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        match self.screen {
            ScreenState::UserList => {
                if self.username.is_none() {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.heading("Error");
                            ui.label("No hay usuario logueado");
                            ui.label("Cerrando aplicación...");
                        });
                    });
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }

                // Registrar con el servidor si no lo hemos hecho
                if self.server_client.is_none() {
                    let username = self.username.as_ref().unwrap().clone();
                    match self.register_with_server_now(&username) {
                        Ok(_) => {
                            println!("[GUI] Registrado exitosamente");
                        }
                        Err(e) => {
                            eprintln!("[GUI] Error registrando: {}", e);
                            self.server_client = Some(Arc::new(Mutex::new(None)));
                        }
                    }
                }

                // Crear UserListScreen si no existe
                if self.user_list_screen.is_none() {
                    let username = self.username.as_ref().unwrap().clone();
                    let server_client = self.server_client.clone()
                        .unwrap_or_else(|| Arc::new(Mutex::new(None)));
                    
                    self.user_list_screen = Some(UserListScreen::new(
                        username,
                        &self.server_addr,
                        server_client,
                    ));
                }

                // Actualizar UserListScreen y procesar acciones
                if let Some(user_list_screen) = &mut self.user_list_screen {
                    if let Some(action) = user_list_screen.update(ctx) {
                        match action {
                            CallAction::InitiateOutgoing(target_user) => {
                                let target_user_cloned = target_user.clone(); // Clonamos para usar después

                                println!("[GUI] Iniciando llamada saliente a '{}'", target_user_cloned);

                                match user_list_screen.initiate_call(&target_user_cloned) {
                                    Ok(_) => {
                                        self.waiting_for_user = Some(target_user_cloned); // mutable borrow seguro
                                        self.screen = ScreenState::WaitingForAcceptance;
                                    }
                                    Err(e) => {
                                        eprintln!("[GUI] Error iniciando llamada: {}", e);
                                    }
                                }
                            }
                            
                            CallAction::AcceptIncoming(from, remote_sdp) => {
                                println!("[GUI] Aceptando llamada entrante de '{}'", from);
                                
                                // Enviar aceptación al servidor con nuestro SDP
                                let local_sdp = self.sdp_local.to_string();
                                match user_list_screen.accept_call(&from, &remote_sdp, &local_sdp) {
                                    Ok(_) => {
                                        // Transicionar a video con el SDP remoto
                                        self.transition_to_video(remote_sdp);
                                    }
                                    Err(e) => {
                                        eprintln!("[GUI] Error aceptando llamada: {}", e);
                                    }
                                }
                            }
                        }
                    }
                }
            }

            ScreenState::WaitingForAcceptance => {
                // Verificar si el otro usuario aceptó
                self.check_for_call_acceptance();

                // Mostrar pantalla de espera
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(100.0);
                        ui.heading("Esperando respuesta...");
                        ui.add_space(20.0);
                        
                        if let Some(ref waiting_for) = self.waiting_for_user {
                            ui.label(format!("Llamando a: {}", waiting_for));
                        }
                        
                        ui.add_space(20.0);
                        ui.spinner();
                        ui.add_space(40.0);
                        
                        if ui.button("Cancelar").clicked() {
                            // Volver a UserList y cancelar llamada
                            self.waiting_for_user = None;
                            self.screen = ScreenState::UserList;
                            
                            // Notificar al servidor que cancelamos
                            if let Some(username) = &self.username {
                                if let Some(ref server_client) = self.server_client {
                                    if let Ok(mut client_guard) = server_client.lock() {
                                        if let Some(ref mut client) = *client_guard {
                                            let _ = client.end_call(username);
                                        }
                                    }
                                }
                            }
                        }
                    });
                });
            }

            ScreenState::Video => {
                if let Some(video_screen) = &mut self.video_screen {
                    if video_screen.update(ctx) {
                        // Finalizar llamada
                        if let Some(ref server_client) = self.server_client {
                            if let Ok(mut client_guard) = server_client.lock() {
                                if let Some(ref mut client) = *client_guard {
                                    if let Some(username) = &self.username {
                                        let _ = client.end_call(username);
                                    }
                                }
                            }
                        }

                        // Recrear UserListScreen
                        if let Some(u) = &self.username {
                            let server_client = self.server_client.clone()
                                .unwrap_or_else(|| Arc::new(Mutex::new(None)));
                            
                            self.user_list_screen = Some(UserListScreen::new(
                                u.clone(),
                                &self.server_addr,
                                server_client,
                            ));
                        }

                        self.video_screen = None;
                        self.screen = ScreenState::UserList;
                    } 
                } else {
                    self.screen = ScreenState::UserList;
                }
            }
        }

        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }
}