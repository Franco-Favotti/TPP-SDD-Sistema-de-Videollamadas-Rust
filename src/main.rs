use eframe::NativeOptions;
use room_rtc::client::{camera::CameraController, packets::rtc_engine::RtcEngine};
use room_rtc::client::connection::Connection;
use room_rtc::client::interfaz::GuiApp;
use room_rtc::client::peer::create_peer_state;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use std::time::Duration;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let server_addr = "127.0.0.1:8080".to_string();
    
    println!("╔════════════════════════════════════════════════════╗");
    println!("║         Bogosoft - Cliente de Videollamadas       ║");
    println!("╚════════════════════════════════════════════════════╝\n");

    // NOTA: El login ahora se maneja dentro de GuiApp. Se inicia sin usuario.
    let username: Option<String> = None;
    let placeholder_username = "placeholder_user".to_string();
    let conexion = Connection::create_connection(placeholder_username)
        .map_err(|e| format!("Error creando conexión: {}", e))?;
    
    // Solo crea la conexión inicial (sin el nombre de usuario final)
    let conexion = Arc::new(conexion);

    let running = Arc::new(AtomicBool::new(true));
    let camera_controller = Arc::new(CameraController::new());
    
    let peer_state = create_peer_state(
        conexion.sdp_local.clone(),
        conexion.socket.clone()
    );

    let (engine, receivers, ui_receivers, event_rx) = RtcEngine::new(
        conexion.clone(),
        camera_controller.clone(),
        running.clone(),
        peer_state.clone(),
    );

    engine.spawn_threads(receivers);

    let engine_arc = Arc::new(engine);
    let event_rx_wrapped = Arc::new(std::sync::Mutex::new(Some(event_rx)));

    println!("Iniciando interfaz gráfica...\n");

    eframe::run_native(
        "Bogosoft - Videollamadas",
        NativeOptions::default(),
        Box::new(move |_cc| {
            
            Ok(Box::new(GuiApp::new(
                conexion.sdp_local.clone(),
                peer_state.clone(),
                Some(camera_controller.clone()),
                username, // Se pasa None, GuiApp iniciará en Login
                Some(ui_receivers.local_rx.clone()),
                Some(ui_receivers.remote_rx.clone()),
                engine_arc.clone(),
                Some(event_rx_wrapped.clone()),
                server_addr.clone(),
            )))
        }),
    )?;

    running.store(false, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(150));
    println!("\n[Main] Aplicación cerrada correctamente");
    Ok(())
}