use eframe::egui;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::server::protocol::{ServerMessage, UserStatus};
use crate::client::server_client::ServerClient;
// Importamos el nuevo módulo de almacenamiento
use crate::client::storage;

const CALL_TIMEOUT_SECS: u64 = 20; // Tiempo de espera máximo para una llamada

// Nuevo estado interno para la pantalla de lista de usuarios
#[derive(Clone, Debug, PartialEq)]
pub enum UserListScreenState {
    List,
    WaitingForAcceptance(String, Instant),
}

#[derive(Clone, Debug)]
pub struct UserEntry {
    pub username: String,
    pub status: UserStatus,
}

#[derive(Clone, Debug)]
pub struct IncomingCall {
    pub from: String,
    pub sdp: String,
    pub received_at: Instant,
}

pub struct UserListScreen {
    users: Vec<UserEntry>,
    current_username: String,
    selected_user: Option<String>,
    status_message: String,
    last_update: Instant,
    server_client: Arc<Mutex<Option<ServerClient>>>,
    refresh_interval: Duration,
    server_addr: String,
    
    // Estado interno
    state: UserListScreenState,
    
    // Nueva funcionalidad para llamadas entrantes
    incoming_call: Option<IncomingCall>,
    show_call_dialog: bool,
}

impl UserListScreen {
    pub fn new(
        current_username: String,
        server_addr: &str,
        server_client: Arc<Mutex<Option<ServerClient>>>,
    ) -> Self {
        let mut screen = Self {
            users: Vec::new(),
            current_username,
            selected_user: None,
            status_message: "Cargando usuarios...".to_string(),
            last_update: Instant::now(),
            server_client,
            refresh_interval: Duration::from_secs(2),
            server_addr: server_addr.to_string(),
            
            state: UserListScreenState::List,
            
            incoming_call: None,
            show_call_dialog: false,
        };

        // Usamos el nuevo método limpio
        screen.load_users_from_storage();
        screen.update_user_status();
        
        screen
    }
    
    // Helper para revertir el estado si la transición a video falla
    pub fn revert_state_on_transition_failure(&mut self) {
        if let UserListScreenState::WaitingForAcceptance(_, _) = self.state {
             self.status_message = "Fallo al iniciar video".to_string();
             self.state = UserListScreenState::List;
        }
    }
    
    // *** MÉTODO REFACTORIZADO ***
    // Ya no toca archivos, solo pide la lista al módulo storage
    fn load_users_from_storage(&mut self) {
        let all_usernames = storage::get_all_usernames();
        
        self.users.clear();

        for username in all_usernames {
            // Filtramos para no mostrarnos a nosotros mismos
            if username != self.current_username {
                self.users.push(UserEntry {
                    username,
                    status: UserStatus::Offline, // Estado inicial
                });
            }
        }

        if self.users.is_empty() {
            self.status_message = "No hay otros usuarios registrados".to_string();
        } else {
            self.status_message = format!("{} usuarios encontrados", self.users.len());
        }
    }

    fn update_user_status(&mut self) {
        let mut client_guard = match self.server_client.lock() {
            Ok(guard) => guard,
            Err(_) => {
                self.status_message = "Error bloqueando cliente".to_string();
                return;
            }
        };
        
        if let Some(ref mut client) = *client_guard {
            match client.get_user_list() {
                Ok(user_list) => {
                    for user in &mut self.users {
                        if let Some((_, status)) = user_list.iter()
                            .find(|(name, _)| name == &user.username)
                        {
                            user.status = status.clone();
                        }
                    }
                    self.status_message = "Estados actualizados".to_string();
                }
                Err(e) => {
                    eprintln!("[UserList] Error obteniendo lista: {}", e);
                    self.status_message = "Error actualizando estados".to_string();
                    drop(client_guard);
                    self.reconnect_to_server();
                }
            }
        } else {
            for user in &mut self.users {
                user.status = UserStatus::Offline;
            }
            self.status_message = "Sin conexión al servidor".to_string();
        }
    }
    
    fn reconnect_to_server(&mut self) {
        println!("[UserList] Intentando reconectar al servidor...");
        
        match ServerClient::connect(&self.server_addr) {
            Ok(client) => {
                *self.server_client.lock().unwrap() = Some(client);
                println!("[UserList] Reconectado al servidor");
                self.status_message = "Reconectado al servidor".to_string();
            }
            Err(e) => {
                eprintln!("[UserList] Error reconectando: {}", e);
                self.status_message = format!("Error de conexión: {}", e);
            }
        }
    }


    fn check_incoming_messages(&mut self) -> Option<CallAction> {
        let mut client_guard = match self.server_client.lock() {
            Ok(guard) => guard,
            Err(_) => return None,
        };
        
        if let Some(ref mut client) = *client_guard {
            match client.try_receive_message() {
                Ok(Some(message)) => {
                    match message {
                        ServerMessage::CallRequest { from, sdp } => {
                            println!("[UserList] Llamada entrante de '{}'", from);
                            self.incoming_call = Some(IncomingCall {
                                from: from.clone(),
                                sdp,
                                received_at: Instant::now(),
                            });
                            self.show_call_dialog = true;
                            self.status_message = format!("Llamada entrante de {}", from);
                        }
                        ServerMessage::CallAccepted { from, sdp } => {
                            println!("[UserList] Llamada aceptada por '{}'", from);
                            self.status_message = format!("Llamada aceptada por {}", from);
                            
                            if let UserListScreenState::WaitingForAcceptance(_, _) = self.state {
                                self.state = UserListScreenState::List;
                            }

                            return Some(CallAction::CallAccepted(from, sdp));
                        }
                        ServerMessage::CallRejected { from } => {
                            println!("[UserList] Llamada rechazada por '{}'", from);
                            self.status_message = format!("{} rechazó tu llamada", from);
                            
                            if let UserListScreenState::WaitingForAcceptance(_, _) = self.state {
                                self.state = UserListScreenState::List; 
                            }
                            return Some(CallAction::CallRejected(from));
                        }
                        _ => {
                           // Ignoramos otros mensajes
                        }
                    }
                }
                Ok(None) => {}
                Err(e) => eprintln!("[UserList] Error recibiendo mensaje: {}", e),
            }
        }
        None
    }


    pub fn update(&mut self, ctx: &egui::Context) -> Option<CallAction> {
        if let Some(action) = self.check_incoming_messages() {
            return Some(action);
        }

        if self.last_update.elapsed() >= self.refresh_interval {
            self.update_user_status();
            self.last_update = Instant::now();
        }
        
        let state_to_draw = self.state.clone(); 

        match state_to_draw {
            UserListScreenState::List => self.show_user_list(ctx),
            UserListScreenState::WaitingForAcceptance(target, start_time) => {
                if start_time.elapsed() >= Duration::from_secs(CALL_TIMEOUT_SECS) {
                    self.status_message = format!("Tiempo de espera excedido llamando a {}", target);
                    self.cancel_outgoing_call();
                    self.state = UserListScreenState::List;
                    
                    ctx.request_repaint(); 
                    return None;
                }
                
                self.show_waiting_screen(ctx, &target)
            },
        }
    }


    fn show_waiting_screen(&mut self, ctx: &egui::Context, waiting_for: &str) -> Option<CallAction> {
        let mut action = None;
        
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(100.0);
                ui.heading("Esperando respuesta...");
                
                if let UserListScreenState::WaitingForAcceptance(_, start_time) = self.state {
                    let elapsed = start_time.elapsed().as_secs();
                    let remaining = CALL_TIMEOUT_SECS.saturating_sub(elapsed);
                    ui.label(format!("Tiempo restante: {}s", remaining));
                }

                ui.add_space(20.0);
                ui.label(format!("Llamando a: {}", waiting_for));
                ui.add_space(20.0);
                ui.spinner();
                ui.add_space(40.0);
                
                if ui.button("Cancelar").clicked() {
                    self.cancel_outgoing_call();
                    self.state = UserListScreenState::List;
                    action = Some(CallAction::CancelOutgoing(waiting_for.to_string()));
                }
            });
        });
        
        if let Some(dialog_action) = self.show_call_dialog_window(ctx) {
            action = Some(dialog_action);
        }
        
        action
    }
    
    fn show_user_list(&mut self, ctx: &egui::Context) -> Option<CallAction> {
        let mut action = None;
        
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.heading("Bogosoft - Usuarios Disponibles");
                ui.add_space(10.0);
                
                ui.label(format!("Conectado como: {}", self.current_username));
                ui.add_space(20.0);

                ui.horizontal(|ui| {
                    ui.label("Estado:");
                    ui.colored_label(
                        egui::Color32::from_rgb(100, 200, 100),
                        &self.status_message
                    );
                });

                ui.add_space(10.0);

                if ui.button("🔄 Refrescar").clicked() {
                    self.update_user_status();
                }

                ui.add_space(20.0);
                ui.separator();
                ui.add_space(10.0);

                egui::ScrollArea::vertical()
                    .max_height(400.0)
                    .show(ui, |ui| {
                        if self.users.is_empty() {
                            ui.label("No hay otros usuarios registrados");
                        } else {
                            for user in &self.users {
                                ui.horizontal(|ui| {
                                    let (color, status_text) = match user.status {
                                        UserStatus::Available => {
                                            (egui::Color32::from_rgb(50, 200, 50), "● Disponible")
                                        }
                                        UserStatus::Busy => {
                                            (egui::Color32::from_rgb(200, 50, 50), "● Ocupado")
                                        }
                                        UserStatus::Offline => {
                                            (egui::Color32::from_rgb(150, 150, 150), "○ Desconectado")
                                        }
                                    };

                                    ui.colored_label(color, status_text);
                                    ui.label(&user.username);

                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let can_call = matches!(user.status, UserStatus::Available);
                                            
                                            ui.add_enabled_ui(can_call, |ui| {
                                                if ui.button("📞 Llamar").clicked() {
                                                    self.selected_user = Some(user.username.clone());
                                                    action = Some(CallAction::InitiateOutgoing(
                                                        user.username.clone()
                                                    ));
                                                }
                                            });
                                        },
                                    );
                                });
                                ui.separator();
                            }
                        }
                    });

                ui.add_space(20.0);

                if ui.button("Cerrar Sesión").clicked() {
                    if let Ok(mut client_guard) = self.server_client.lock() {
                        if let Some(ref mut client) = *client_guard {
                            let _ = client.disconnect(&self.current_username);
                        }
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });

        if let Some(dialog_action) = self.show_call_dialog_window(ctx) {
            action = Some(dialog_action);
        }
        
        action
    }

    fn show_call_dialog_window(&mut self, ctx: &egui::Context) -> Option<CallAction> {
        let mut action = None;

        if self.show_call_dialog {
            if let Some(ref call) = self.incoming_call.clone() {
                let mut close_dialog = false;
                let mut accept = false;
                let mut reject = false;

                egui::Window::new("📞 Llamada Entrante")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(10.0);
                            ui.heading(&call.from);
                            ui.add_space(10.0);
                            ui.label("Te está llamando...");
                            ui.add_space(20.0);

                            ui.horizontal(|ui| {
                                if ui.button("✅ Aceptar").clicked() {
                                    accept = true;
                                    close_dialog = true;
                                }
                                if ui.button("❌ Rechazar").clicked() {
                                    reject = true;
                                    close_dialog = true;
                                }
                            });
                            ui.add_space(10.0);
                        });
                    });

                if accept {
                    action = Some(CallAction::AcceptIncoming(
                        call.from.clone(),
                        call.sdp.clone(),
                    ));
                    self.incoming_call = None;
                }

                if reject {
                    self.reject_incoming_call();
                }

                if close_dialog {
                    self.show_call_dialog = false;
                }
            } else {
                self.show_call_dialog = false;
            }
        }
        action
    }

    fn reject_incoming_call(&mut self) {
        if let Some(ref call) = self.incoming_call {
            let mut client_guard = match self.server_client.lock() {
                Ok(guard) => guard,
                Err(_) => return,
            };

            if let Some(ref mut client) = *client_guard {
                let _ = client.reject_call(&call.from, &self.current_username);
                println!("[UserList] Llamada rechazada de '{}'", call.from);
            }

            self.incoming_call = None;
            self.status_message = "Llamada rechazada".to_string();
        }
    }

    fn cancel_outgoing_call(&mut self) {
        let mut client_guard = match self.server_client.lock() {
            Ok(guard) => guard,
            Err(_) => return,
        };

        if let Some(ref mut client) = *client_guard {
            let _ = client.end_call(&self.current_username);
            println!("[UserList] Llamada saliente cancelada por '{}'", self.current_username);
        }
    }

    pub fn get_selected_user(&self) -> Option<String> {
        self.selected_user.clone()
    }

    pub fn on_initiate_call(&mut self, target_user: &str) -> Result<(), String> {
        let result = self.initiate_call(target_user);
        
        if result.is_ok() {
            self.state = UserListScreenState::WaitingForAcceptance(target_user.to_string(), Instant::now());
        }
        result
    }

    fn initiate_call(&mut self, target_user: &str) -> Result<(), String> {
        let mut client_guard = self.server_client.lock()
            .map_err(|_| "Error bloqueando cliente".to_string())?;

        if let Some(ref mut client) = *client_guard {
            client.request_call(&self.current_username, target_user)
                .map_err(|e| format!("Error iniciando llamada: {}", e))?;
            
            self.status_message = format!("Llamando a {}...", target_user);
            Ok(())
        } else {
            Err("No hay conexión al servidor".to_string())
        }
    }

    pub fn accept_call(&mut self, from: &str, _sdp_remote: &str, sdp_local: &str) -> Result<(), String> {
        let mut client_guard = self.server_client.lock()
            .map_err(|_| "Error bloqueando cliente".to_string())?;

        if let Some(ref mut client) = *client_guard {
            client.accept_call(from, &self.current_username, sdp_local)
                .map_err(|e| format!("Error aceptando llamada: {}", e))?;
            
            println!("[UserList] Llamada aceptada de '{}'", from);
            Ok(())
        } else {
            Err("No hay conexión al servidor".to_string())
        }
    }
}

#[derive(Debug, Clone)]
pub enum CallAction {
    InitiateOutgoing(String), 
    AcceptIncoming(String, String), 
    CallAccepted(String, String), 
    CallRejected(String), 
    CancelOutgoing(String), 
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_user_entry_creation() {
        let user = UserEntry {
            username: "test_user".to_string(),
            status: UserStatus::Available,
        };

        assert_eq!(user.username, "test_user");
        assert!(matches!(user.status, UserStatus::Available));
    }

    #[test]
    fn test_incoming_call_creation() {
        let call = IncomingCall {
            from: "alice".to_string(),
            sdp: "test_sdp".to_string(),
            received_at: Instant::now(),
        };

        assert_eq!(call.from, "alice");
        assert_eq!(call.sdp, "test_sdp");
    }
}