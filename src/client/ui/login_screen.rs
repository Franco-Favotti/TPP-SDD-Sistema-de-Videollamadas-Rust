use eframe::{NativeOptions, egui};
use std::sync::{Arc, Mutex};
use std::fs::{File, OpenOptions};
use std::io::{BufReader, BufRead, Write};
use std::path::Path;

const CREDENTIALS_FILE: &str = "credentials.csv";

#[derive(Default, PartialEq)]
enum LoginMode {
    #[default]
    Selection,
    Register,
    Login,
}

#[derive(Default)]
pub struct LoginWindow {
    username: String,
    password: String,
    accepted: bool,
    mode: LoginMode,
    error_message: String,
}

impl LoginWindow {
    pub fn new() -> Self {
        Self {
            username: String::new(),
            password: String::new(),
            accepted: false,
            mode: LoginMode::Selection,
            error_message: String::new(),
        }
    }

    pub fn username(&self) -> String {
        self.username.clone()
    }

    pub fn accepted(&self) -> bool {
        self.accepted
    }

    fn save_credentials(&self) -> Result<(), String> {
        let file_exists = Path::new(CREDENTIALS_FILE).exists();
        
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(CREDENTIALS_FILE)
            .map_err(|e| format!("Error al abrir archivo: {}", e))?;

        if !file_exists {
            writeln!(file, "username,password")
                .map_err(|e| format!("Error escribiendo encabezado: {}", e))?;
        }

        writeln!(file, "{},{}", self.username, self.password)
            .map_err(|e| format!("Error guardando credenciales: {}", e))?;

        Ok(())
    }

    fn check_credentials_exist(&self) -> bool {
        if !Path::new(CREDENTIALS_FILE).exists() {
            return false;
        }

        let file = match File::open(CREDENTIALS_FILE) {
            Ok(f) => f,
            Err(_) => return false,
        };

        let reader = BufReader::new(file);
        
        for line in reader.lines().skip(1) {
            if let Ok(line_content) = line {
                let parts: Vec<&str> = line_content.split(',').collect();
                if parts.len() == 2 && parts[0] == self.username {
                    return true;
                }
            }
        }

        false
    }

    fn validate_credentials(&self) -> bool {
        if !Path::new(CREDENTIALS_FILE).exists() {
            return false;
        }

        let file = match File::open(CREDENTIALS_FILE) {
            Ok(f) => f,
            Err(_) => return false,
        };

        let reader = BufReader::new(file);
        
        for line in reader.lines().skip(1) {
            if let Ok(line_content) = line {
                let parts: Vec<&str> = line_content.split(',').collect();
                if parts.len() == 2 && parts[0] == self.username && parts[1] == self.password {
                    return true;
                }
            }
        }

        false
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

                match s.mode {
                    LoginMode::Selection => {
                        ui.label("Seleccione una opción:");
                        ui.add_space(20.0);

                        if ui.button("Registrarse").clicked() {
                            s.mode = LoginMode::Register;
                            s.error_message.clear();
                            s.username.clear();
                            s.password.clear();
                        }

                        ui.add_space(10.0);

                        if ui.button("Iniciar Sesión").clicked() {
                            s.mode = LoginMode::Login;
                            s.error_message.clear();
                            s.username.clear();
                            s.password.clear();
                        }

                        ui.add_space(20.0);

                        if ui.button("Cancelar").clicked() {
                            std::process::exit(0);
                        }
                    }

                    LoginMode::Register => {
                        ui.label("Registro de nueva cuenta");
                        ui.add_space(10.0);

                        ui.label("Nombre de usuario:");
                        ui.add(
                            egui::TextEdit::singleline(&mut s.username)
                                .hint_text("Ingrese su usuario")
                                .desired_width(200.0),
                        );

                        ui.add_space(5.0);

                        ui.label("Contraseña:");
                        ui.add(
                            egui::TextEdit::singleline(&mut s.password)
                                .password(true)
                                .hint_text("Ingrese su contraseña")
                                .desired_width(200.0),
                        );

                        ui.add_space(10.0);

                        if !s.error_message.is_empty() {
                            ui.colored_label(egui::Color32::RED, &s.error_message);
                            ui.add_space(5.0);
                        }

                        ui.horizontal(|ui| {
                            ui.allocate_space(egui::vec2((ui.available_width() - 200.0) / 2.0, 0.0));
                            
                            if ui.button("Registrar").clicked() {
                                if s.username.trim().is_empty() || s.password.trim().is_empty() {
                                    s.error_message = "Usuario y contraseña no pueden estar vacíos".to_string();
                                } else if s.check_credentials_exist() {
                                    s.error_message = "El usuario ya existe. Por favor, elija otro nombre".to_string();
                                } else {
                                    match s.save_credentials() {
                                        Ok(_) => {
                                            s.error_message = "¡Registro exitoso! Ahora puede iniciar sesión".to_string();
                                            s.mode = LoginMode::Selection;
                                            s.username.clear();
                                            s.password.clear();
                                        }
                                        Err(e) => {
                                            s.error_message = format!("Error al registrar: {}", e);
                                        }
                                    }
                                }
                            }

                            if ui.button("Volver").clicked() {
                                s.mode = LoginMode::Selection;
                                s.error_message.clear();
                                s.username.clear();
                                s.password.clear();
                            }
                        });
                    }

                    LoginMode::Login => {
                        ui.label("Iniciar Sesión");
                        ui.add_space(10.0);

                        ui.label("Nombre de usuario:");
                        ui.add(
                            egui::TextEdit::singleline(&mut s.username)
                                .hint_text("Ingrese su usuario")
                                .desired_width(200.0),
                        );

                        ui.add_space(5.0);

                        ui.label("Contraseña:");
                        ui.add(
                            egui::TextEdit::singleline(&mut s.password)
                                .password(true)
                                .hint_text("Ingrese su contraseña")
                                .desired_width(200.0),
                        );

                        ui.add_space(10.0);

                        if !s.error_message.is_empty() {
                            ui.colored_label(egui::Color32::RED, &s.error_message);
                            ui.add_space(5.0);
                        }

                        ui.horizontal(|ui| {
                            ui.allocate_space(egui::vec2((ui.available_width() - 200.0) / 2.0, 0.0));
                            
                            if ui.button("Ingresar").clicked() {
                                if s.username.trim().is_empty() || s.password.trim().is_empty() {
                                    s.error_message = "Usuario y contraseña no pueden estar vacíos".to_string();
                                } else if s.validate_credentials() {
                                    s.accepted = true;
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                } else {
                                    s.error_message = "Los datos ingresados no coinciden con ninguna cuenta. Por favor, inténtelo de nuevo".to_string();
                                }
                            }

                            if ui.button("Volver").clicked() {
                                s.mode = LoginMode::Selection;
                                s.error_message.clear();
                                s.username.clear();
                                s.password.clear();
                            }
                        });
                    }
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