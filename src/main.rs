use eframe::NativeOptions;
use room_rtc::client::camera::{CameraController};
use room_rtc::client::connection::Connection;
use room_rtc::client::interfaz::GuiApp;
use room_rtc::client::peer::create_peer_state;
use room_rtc::rtc_engine::RtcEngine;
use std::sync::{Arc, atomic::AtomicBool};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let conexion = Arc::new(
        Connection::new_interactive().map_err(|e| format!("Error creando conexión: {}", e))?,
    );
    let running = Arc::new(AtomicBool::new(true));
    let camera_controller = Arc::new(CameraController::new());
    let peer_state = create_peer_state(conexion.sdp_local.clone(), conexion.socket.clone());


    let (engine, receivers, rgb_receivers, event_rx) = RtcEngine::new(
        conexion.clone(),
        camera_controller.clone(),
        running.clone(),
        peer_state.clone(),
    );
    engine.spawn_threads(receivers);

    let app = GuiApp::new(
        peer_state.clone(),
        Some(camera_controller),
        running.clone(),
        conexion.username.clone(),
        conexion.clone(),
        rgb_receivers,
        Arc::new(engine),
        Some(event_rx),
    );

    eframe::run_native(
        "Bogosoft - Peer GUI",
        NativeOptions::default(),
        Box::new(|_cc| Ok(Box::new(app))),
    )?;

    Ok(())
}
