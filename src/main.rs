use eframe::NativeOptions;
use room_rtc::{client::camera::CameraController, logger::Logger};
use room_rtc::client::connection::Connection;
use room_rtc::client::interfaz::GuiApp;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::Duration;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let logger = Logger::new("client", true)?;
    
    logger.info("╔════════════════════════════════════════════════════╗".to_string());
    logger.info("║         Bogosoft - Cliente de Videollamadas       ║".to_string());
    logger.info("╚════════════════════════════════════════════════════╝\n".to_string());

    let args: Vec<String> = std::env::args().collect();
    let server_addr = if args.len() > 1 {
        args[1].clone()
    } else {
        "127.0.0.1:8080".to_string()
    };

    let placeholder_username = "placeholder_user".to_string();
    
    let conexion = Connection::create_connection(placeholder_username, logger.clone())
        .map_err(|e| format!("Error creando conexión: {}", e))?;

    let conexion = Arc::new(conexion);
    let running = Arc::new(AtomicBool::new(true));
    
    let camera_controller = Arc::new(CameraController::new(logger.clone()));

    logger.info("Iniciando interfaz gráfica...\n".to_string());

    let logger_clone = logger.clone();
    
    eframe::run_native(
        "Bogosoft - Videollamadas",
        NativeOptions::default(),
        Box::new(move |_cc| {
            Ok(Box::new(GuiApp::new(
                conexion.sdp_local.clone(),
                camera_controller.clone(),
                conexion.clone(),
                server_addr.clone(),
                logger_clone,
            )))
        }),
    )?;

    running.store(false, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(150));
    logger.info("\n[Main] Aplicación cerrada correctamente".to_string());
    Ok(())
}