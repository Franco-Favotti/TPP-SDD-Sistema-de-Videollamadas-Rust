use eframe::NativeOptions;
use room_rtc::client::camera::CameraController;
use room_rtc::client::camera::VideoConfig;
use room_rtc::client::connection::Connection;
use room_rtc::client::interfaz::GuiApp;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::Duration;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let server_addr = "127.0.0.1:8080".to_string();

    println!("╔════════════════════════════════════════════════════╗");
    println!("║         Bogosoft - Cliente de Videollamadas       ║");
    println!("╚════════════════════════════════════════════════════╝\n");
    // NOTA: El login ahora se maneja dentro de GuiApp. Se inicia sin usuario.
    let placeholder_username = "placeholder_user".to_string();
    let conexion = Connection::create_connection(placeholder_username)
        .map_err(|e| format!("Error creando conexión: {}", e))?;

    // Solo crea la conexión inicial (sin el nombre de usuario final)
    let conexion = Arc::new(conexion);
    let running = Arc::new(AtomicBool::new(true));
    let camera_controller = Arc::new(CameraController::new());

    println!("Iniciando interfaz gráfica...\n");

    eframe::run_native(
        "Bogosoft - Videollamadas",
        NativeOptions::default(),
        Box::new(move |_cc| {
            Ok(Box::new(GuiApp::new(
                conexion.sdp_local.clone(),
                camera_controller.clone(),
                conexion.clone(),
                server_addr.clone(),
            )))
        }),
    )?;

    running.store(false, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(150));
    println!("\n[Main] Aplicación cerrada correctamente");
    Ok(())
}
