use eframe::NativeOptions;
use room_rtc::client::{camera::CameraController, packets::rtc_engine::RtcEngine};
use room_rtc::client::connection::Connection;
use room_rtc::client::interfaz::GuiApp;
use room_rtc::client::peer::create_peer_state;
use std::sync::{Arc, atomic::AtomicBool};
use room_rtc::client::ui::login_screen::pedir_username;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let server_addr = "127.0.0.1:8080".to_string();
    
    println!("╔════════════════════════════════════════════════════╗");
    println!("║         Bogosoft - Cliente de Videollamadas       ║");
    println!("╚════════════════════════════════════════════════════╝\n");

    // Pedir username ANTES de iniciar la GUI
    let username = pedir_username();  
    if username.is_none() {
        println!("El usuario canceló el inicio.");
        return Ok(());
    }
    
    let username = username.unwrap();
    println!("[Main] Usuario logueado: {}", username);

    // Crear conexión
    let conexion = Arc::new(
        Connection::create_connection(username)
            .map_err(|e| format!("Error creando conexión: {}", e))?
    );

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

    

    // Envolver event_rx
    let event_rx_wrapped = Arc::new(std::sync::Mutex::new(Some(event_rx)));

    // Clonar todo lo necesario para mover al closure
    let conexion_clone = conexion.clone();
    let peer_state_clone = peer_state.clone();
    let camera_controller_clone = camera_controller.clone();
    let running_clone = running.clone();
    let engine_arc = Arc::new(engine);
    let server_addr_clone = server_addr.clone();
    let remote_rx_clone = ui_receivers.remote_rx.clone();
    let ui_tx_clone = ui_receivers.ui_tx.clone();
    let event_rx_clone = event_rx_wrapped.clone();

    println!("Iniciando interfaz gráfica...\n");

    eframe::run_native(
        "Bogosoft - Videollamadas",
        NativeOptions::default(),
        Box::new(move |_cc| {
            Ok(Box::new(GuiApp::new(
                conexion_clone.sdp_local.clone(),
                peer_state_clone.clone(),
                Some(camera_controller_clone.clone()),
                running_clone.clone(),
                Some(conexion.username.clone()),
                conexion_clone.clone(),
                Some(remote_rx_clone.clone()),
                engine_arc.clone(),
                ui_tx_clone.clone(),
                Some(event_rx_clone.clone()),
                server_addr_clone.clone(),
            )))
        }),
    )?;

    println!("\n[Main] Aplicación cerrada correctamente");
    Ok(())
}