use eframe::{NativeOptions, egui};
use std::sync::{Arc, Mutex};

///Estado interno de la ventana de login.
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

///Aplicación de login simple (pantalla inicial)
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

///Abre una ventana de login y devuelve el nombre de usuario ingresado (si fue aceptado)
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

#[cfg(test)]
mod login_window_tests {
    use super::*;

    ///Verifica que un LoginWindow nuevo tenga nombre vacio y no este aceptado
    #[test]
    fn test_login_window_new() {
        let window = LoginWindow::new();
        assert!(window.username().is_empty());
        assert!(!window.accepted());
    }

    ///Verifica que el constructor por defecto inicialice los valores correctamente
    #[test]
    fn test_login_window_default() {
        let window = LoginWindow::default();
        assert!(window.username().is_empty());
        assert!(!window.accepted());
    }

    ///Verifica que el getter de username devuelva el valor correcto
    #[test]
    fn test_login_window_username_getter() {
        let mut window = LoginWindow::new();
        window.username = "a".to_string();
        assert_eq!(window.username(), "a");
    }

    ///Verifica que el getter de accepted devuelva true cuando se asigna true
    #[test]
    fn test_login_window_accepted_getter() {
        let mut window = LoginWindow::new();
        window.accepted = true;
        assert!(window.accepted());
    }

    ///Verifica que el estado interno del LoginWindow pueda cambiar correctamente
    #[test]
    fn test_login_window_state_changes() {
        let mut window = LoginWindow::new();

        assert!(window.username.is_empty());
        assert!(!window.accepted);

        window.username = "testuser".to_string();
        window.accepted = true;

        assert_eq!(window.username, "testuser");
        assert!(window.accepted);
    }

    ///Verifica el caso en que el nombre de usuario es vacio
    #[test]
    fn test_login_window_empty_username() {
        let window = LoginWindow::new();
        assert_eq!(window.username(), "");
    }

    ///Verifica que se puedan manejar nombres de usuario largos
    #[test]
    fn test_login_window_long_username() {
        let mut window = LoginWindow::new();
        let long_name = "a".repeat(1000);
        window.username = long_name.clone();
        assert_eq!(window.username(), long_name);
    }

    ///Verifica que se puedan manejar caracteres especiales en el nombre
    #[test]
    fn test_login_window_special_characters() {
        let mut window = LoginWindow::new();
        window.username = "user@#$%^&*()".to_string();
        assert_eq!(window.username(), "user@#$%^&*()");
    }

    ///Verifica que se puedan manejar nombres con caracteres UTF-8
    #[test]
    fn test_login_window_utf8_username() {
        let mut window = LoginWindow::new();
        window.username = "用户名🎮".to_string();
        assert_eq!(window.username(), "用户名🎮");
    }

    ///Verifica que la propiedad accepted pueda alternarse correctamente
    #[test]
    fn test_login_window_accepted_toggle() {
        let mut window = LoginWindow::new();

        assert!(!window.accepted());
        window.accepted = true;
        assert!(window.accepted());
        window.accepted = false;
        assert!(!window.accepted());
    }
}
