use eframe::egui;
use std::sync::{Arc, Mutex};
use std::fs::File;
use std::io::{BufReader, BufRead};
use std::path::Path;
use std::time::{Duration, Instant};

use crate::server::servidor::{ServerClient, ServerMessage, UserStatus};

const CREDENTIALS_FILE: &str = "credentials.csv";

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
            incoming_call: None,
            show_call_dialog: false,
        };

        screen.load_users_from_csv();
        screen.update_user_status();
        
        screen
    }

    fn load_users_from_csv(&mut self) {
        if !Path::new(CREDENTIALS_FILE).exists() {
            self.status_message = "No hay usuarios registrados".to_string();
            return;
        }

        let file = match File::open(CREDENTIALS_FILE) {
            Ok(f) => f,
            Err(e) => {
                self.status_message = format!("Error leyendo archivo: {}", e);
                return;
            }
        };

        let reader = BufReader::new(file);
        self.users.clear();

        for line in reader.lines().skip(1) {
            if let Ok(line_content) = line {
                let parts: Vec<&str> = line_content.split(',').collect();
                if parts.len() >= 1 {
                    let username = parts[0].to_string();
                    
                    if username != self.current_username {
                        self.users.push(UserEntry {
                            username,
                            status: UserStatus::Offline,
                        });
                    }
                }
            }
        }

        if self.users.is_empty() {
            self.status_message = "No hay otros usuarios disponibles".to_string();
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

    // Verificar si hay mensajes entrantes del servidor
    fn check_incoming_messages(&mut self) {
        let mut client_guard = match self.server_client.lock() {
            Ok(guard) => guard,
            Err(_) => return,
        };
        
        if let Some(ref mut client) = *client_guard {
            // Intentar recibir mensajes sin bloquear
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
                        ServerMessage::CallRejected { from } => {
                            println!("[UserList] Llamada rechazada por '{}'", from);
                            self.status_message = format!("{} rechazó tu llamada", from);
                        }
                        _ => {
                            println!("[UserList] Mensaje inesperado: {:?}", message);
                        }
                    }
                }
                Ok(None) => {
                    // No hay mensajes, continuar
                }
                Err(e) => {
                    eprintln!("[UserList] Error recibiendo mensaje: {}", e);
                }
            }
        }
    }

    pub fn update(&mut self, ctx: &egui::Context) -> Option<CallAction> {
        let mut action = None;

        // Verificar mensajes entrantes
        self.check_incoming_messages();

        // Actualizar periódicamente
        if self.last_update.elapsed() >= self.refresh_interval {
            self.update_user_status();
            self.last_update = Instant::now();
        }

        // Mostrar diálogo de llamada entrante si existe
        if self.show_call_dialog {
            if let Some(ref call) = self.incoming_call {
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
                }

                if reject {
                    self.reject_incoming_call();
                }

                if close_dialog {
                    self.show_call_dialog = false;
                    if accept {
                        self.incoming_call = None;
                    }
                }
            } else {
                self.show_call_dialog = false;
            }
        }

        // Panel principal de lista de usuarios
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

                // Lista de usuarios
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

    pub fn get_selected_user(&self) -> Option<String> {
        self.selected_user.clone()
    }

    pub fn initiate_call(&mut self, target_user: &str) -> Result<(), String> {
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

    pub fn accept_call(&mut self, from: &str, sdp_remote: &str, sdp_local: &str) -> Result<(), String> {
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

// Enum para las acciones que puede retornar UserListScreen
#[derive(Debug, Clone)]
pub enum CallAction {
    InitiateOutgoing(String),  
    AcceptIncoming(String, String), 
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