use eframe::egui;
use std::sync::{Arc, Mutex};

use crate::client::call::call_session::CallSession;
use crate::client::camera::{CameraController};
use crate::client::connection::Connection;
use crate::client::sdp::{Sdp, sdp_parser::parse_sdp_from_string};
use crate::client::storage; 
use crate::client::server_client::ServerClient;

use crate::client::ui::{
    user_list_screen::{UserListScreen, CallAction}, 
    video_screen::VideoScreen,
    start_screen::{StartScreen, StartAction},
    register_screen::{RegisterScreen, RegisterAction},
    login_screen::{LoginScreen, LoginAction},
};


#[derive(PartialEq)]
enum ScreenState {
    Start,
    Register,
    Login,
    UserList,
    Video,
}

pub struct GuiApp {
    screen: ScreenState,
    username: Option<String>,
    sdp_local: Sdp,
    camera_controller: Arc<CameraController>,
    connection: Arc<Connection>,

    start_screen: Option<StartScreen>,
    register_screen: Option<RegisterScreen>,
    login_screen: Option<LoginScreen>,
    user_list_screen: Option<UserListScreen>,
    video_screen: Option<VideoScreen>,
    
    server_client: Option<Arc<Mutex<Option<ServerClient>>>>,
    server_addr: String,
    remote_sdp: Option<String>,

    current_call: Option<CallSession>
}

impl GuiApp {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        sdp_local: Sdp,
        camera_controller: Arc<CameraController>,
        connection: Arc<Connection>,
        server_addr: String,
    ) -> Self {
        Self {
            screen: ScreenState::Start,
            username: None,
            sdp_local,
            camera_controller,
            connection,

            server_addr,
            
            // Pantallas
            start_screen: Some(StartScreen::new()),
            register_screen: Some(RegisterScreen::new()),
            login_screen: Some(LoginScreen::new()),
            user_list_screen: None,
            video_screen: None,

            // CallSession (NO HAY hasta que arranca una llamada)
            current_call: None,
            server_client: None,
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


    fn transition_to_video(&mut self, remote_sdp: String) -> Result<(), String> { 

        let remote_sdp_parsed = match parse_sdp_from_string(&remote_sdp){ 
            Ok(sdp) => sdp,
            Err(e) => {
                eprintln!("[GUI] Error parseando SDP remoto: {}", e);
                return Err(format!("Error parseando SDP: {}", e));
            }
        };

        let (call, ui_receivers, event_rx) =
            CallSession::new(self.connection.clone(),
                            self.camera_controller.clone(),
                            self.sdp_local.clone(),
                            remote_sdp_parsed);

        self.video_screen = Some(VideoScreen::new(
            call.peer_state.clone(),
            self.camera_controller.clone(),
            ui_receivers.local_rx,
            ui_receivers.remote_rx,
            event_rx,
        ));

        self.current_call = Some(call);
        self.screen = ScreenState::Video;
        Ok(())
    }

}

impl eframe::App for GuiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                match self.screen {
                    ScreenState::Start => {
                        if let Some(screen) = &mut self.start_screen {
                            if let Some(action) = screen.update(ui) {
                                match action {
                                    StartAction::GoToRegister => {
                                        self.screen = ScreenState::Register;
                                        if let Some(register_screen) = &mut self.register_screen { 
                                            register_screen.username.clear(); 
                                            register_screen.password.clear(); 
                                            register_screen.error_message.clear(); 
                                        }
                                    }
                                    StartAction::GoToLogin => {
                                        self.screen = ScreenState::Login;
                                        if let Some(login_screen) = &mut self.login_screen { 
                                            login_screen.username.clear(); 
                                            login_screen.password.clear(); 
                                            login_screen.error_message.clear(); 
                                        }
                                    }
                                    StartAction::Exit => {
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                    }
                                }
                            }
                        }
                    }

                    ScreenState::Register => {
                        if let Some(screen) = &mut self.register_screen {
                            if let Some(action) = screen.update(ui) {
                                match action {
                                    RegisterAction::Register(username, password) => {
                                        if storage::check_credentials_exist(&username) {
                                            screen.set_error("El usuario ya existe. Por favor, elija otro nombre");
                                        } else {
                                            // CAMBIO: Usamos storage::save_credentials
                                            match storage::save_credentials(&username, &password) {
                                                Ok(_) => {
                                                    self.screen = ScreenState::Login;
                                                    
                                                    if let Some(login_screen) = &mut self.login_screen { 
                                                        login_screen.set_error("¡Registro exitoso! Ahora puede iniciar sesión"); 
                                                        login_screen.username = username;
                                                        login_screen.password.clear(); 
                                                    }
                                                }
                                                Err(e) => {
                                                    screen.set_error(&format!("Error al registrar: {}", e));
                                                }
                                            }
                                        }
                                    }
                                    RegisterAction::GoBack => {
                                        self.screen = ScreenState::Start;
                                        screen.error_message.clear();
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                    
                    ScreenState::Login => {
                        if let Some(screen) = &mut self.login_screen {
                            if let Some(action) = screen.update(ui) {
                                match action {
                                    LoginAction::Login(username, password) => {
                                        if storage::validate_credentials(&username, &password) {
                                            self.username = Some(username.clone());
                                            self.screen = ScreenState::UserList; 
                                        } else {
                                            screen.set_error("Los datos ingresados no coinciden con ninguna cuenta. Por favor, inténtelo de nuevo");
                                        }
                                    }
                                    LoginAction::GoBack => {
                                        self.screen = ScreenState::Start;
                                        screen.error_message.clear();
                                    }
                                }
                            }
                        }
                    }

                    ScreenState::UserList => {
                        if self.username.is_none() { self.screen = ScreenState::Login; return; }
                        if self.server_client.is_none() {
                            let u = self.username.as_ref().unwrap().clone();
                            if self.register_with_server_now(&u).is_err() {
                                self.server_client = Some(Arc::new(Mutex::new(None)));
                            }
                        }
                        if self.user_list_screen.is_none() {
                            let u = self.username.as_ref().unwrap().clone();
                            let sc = self.server_client.clone().unwrap_or_else(|| Arc::new(Mutex::new(None)));
                            self.user_list_screen = Some(UserListScreen::new(u, &self.server_addr, sc));
                        }
                        
                        if let Some(screen) = &mut self.user_list_screen {
                            if let Some(action) = screen.update(ctx) {
                                match action {
                                    CallAction::InitiateOutgoing(target) => {
                                        if let Err(e) = screen.on_initiate_call(&target) {
                                            eprintln!("[GUI] Error iniciando llamada: {}", e);
                                        }
                                    }
                                    CallAction::CallAccepted(_, sdp) => {
                                        if let Err(e) = self.transition_to_video(sdp) {
                                            eprintln!("[GUI] Error video saliente: {}", e);
                                        }
                                    }
                                    CallAction::AcceptIncoming(from, sdp) => {
                                        let local_sdp = self.sdp_local.to_string();
                                        match screen.accept_call(&from, &sdp, &local_sdp) {
                                            Ok(_) => {
                                                if let Err(e) = self.transition_to_video(sdp) {
                                                    eprintln!("[GUI] Error video entrante: {}", e);
                                                }
                                            }
                                            Err(e) => eprintln!("[GUI] Error aceptando llamada: {}", e),
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                    
                    ScreenState::Video => {
                        if let Some(video_screen) = &mut self.video_screen {
                            if video_screen.update(ctx) {
                                
                                // Cortar la llamada
                                if let Some(call) = self.current_call.take() { 
                                    call.hangup();
                                }

                                // Avisar al servidor 
                                if let Some(ref server_client) = self.server_client {
                                    if let Ok(mut client_guard) = server_client.lock() {
                                        if let Some(ref mut client) = *client_guard {
                                            if let Some(username) = &self.username {
                                                let _ = client.end_call(username);
                                            }
                                        }
                                    }
                                }

                                // // Limpiar memoria WebRTC
                                // if let Ok(mut peer_guard) = self.peer_state.lock() {
                                //     peer_guard.last_event = None;                                    
                                //     peer_guard.peers.clear(); 
                                //     println!("[GuiApp] Memoria WebRTC limpiada para nueva llamada");
                                // }

                                // Recrear pantalla de lista de usuarios
                                if let Some(u) = &self.username {
                                    let server_client = self.server_client.clone()
                                        .unwrap_or_else(|| Arc::new(Mutex::new(None)));
                                    
                                    self.user_list_screen = Some(UserListScreen::new(
                                        u.clone(),
                                        &self.server_addr,
                                        server_client,
                                    ));
                                }

                                // Salir
                                self.video_screen = None;
                                self.screen = ScreenState::UserList;
                            } 
                        } else {
                            self.screen = ScreenState::UserList;
                        }
                    }
                }
            });
        });

        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }
}