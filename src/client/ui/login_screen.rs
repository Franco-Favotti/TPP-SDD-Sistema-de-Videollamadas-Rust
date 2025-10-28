use eframe::{egui, NativeOptions};
use std::sync::{Arc, Mutex};

/// Estado interno de la ventana de login.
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

/// Aplicación de login simple (pantalla inicial)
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

/// Abre una ventana de login y devuelve el nombre de usuario ingresado (si fue aceptado)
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
