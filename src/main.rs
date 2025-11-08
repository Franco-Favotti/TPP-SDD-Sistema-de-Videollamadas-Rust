use eframe::NativeOptions;
use room_rtc::client::camera::{CameraController, SharedFrame};
use room_rtc::client::connection::Connection;
use room_rtc::client::interfaz::GuiApp;
use room_rtc::client::peer::create_peer_state;
use room_rtc::rtc_engine::RtcEngine;
use std::sync::{Arc, Mutex, atomic::AtomicBool};
use std::sync::{Condvar, mpsc};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let conexion = Arc::new(
        Connection::new_interactive().map_err(|e| format!("Error creando conexión: {}", e))?,
    );
    let running = Arc::new(AtomicBool::new(true));
    let camera_controller = Arc::new(CameraController::new());
    let peer_state = create_peer_state(conexion.sdp_local.clone(), conexion.socket.clone());
    let shared_frame: SharedFrame = Arc::new((Mutex::new(None), Condvar::new()));

    let (ui_tx, ui_rx) = mpsc::channel();

    let (engine, receivers, rgb_rx_ui) = RtcEngine::new(
        conexion.clone(),
        camera_controller.clone(),
        running.clone(),
        peer_state.clone(),
    );
    engine.spawn_threads(receivers, ui_rx);

    let app = GuiApp::new(
        conexion.sdp_local.clone(),
        peer_state.clone(),
        Some(camera_controller),
        shared_frame.clone(),
        running.clone(),
        conexion.username.clone(),
        conexion.clone(),
        Some(rgb_rx_ui),
        Arc::new(engine),
        ui_tx,
    );

    eframe::run_native(
        "Bogosoft - Peer GUI",
        NativeOptions::default(),
        Box::new(|_cc| Ok(Box::new(app))),
    )?;

    Ok(())
}
