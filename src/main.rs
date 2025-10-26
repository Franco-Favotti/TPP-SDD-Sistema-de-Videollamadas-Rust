use eframe::NativeOptions;
use room_rtc::client::camera::{CameraController, SharedFrame};
use room_rtc::client::connection::Connection;
use room_rtc::client::interfaz::GuiApp;
use room_rtc::client::peer::create_peer_state;
use std::sync::Condvar;
use std::sync::{Arc, Mutex, atomic::AtomicBool};
use std::thread;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let conexion =
        Connection::new_interactive().map_err(|e| format!("Error creando conexión: {}", e))?;
    let shared_frame: SharedFrame = Arc::new((
        Mutex::new(None), // el frame inicial (None)
        Condvar::new(),   // la condición (inicia "falsa", sin señal)
    ));

    let running = Arc::new(AtomicBool::new(true));
    let camera_controller = Arc::new(CameraController::new());

    //conexion.sdp_local.set_candidate_port(local_addr.port());

    let peer_state = create_peer_state(conexion.sdp_local.clone());

    {
        let conexion_clone = conexion.clone();
        let socket_clone = conexion.socket.clone();
        let running_clone = running.clone();
        let peer_state_clone = peer_state.clone();
        let sharde_frame_clone = shared_frame.clone();
        let camera_controller_clone = camera_controller.clone();
        thread::spawn(move || {
            if let Err(e) = conexion_clone.start_interactive_with_socket(
                socket_clone,
                running_clone,
                peer_state_clone,
                sharde_frame_clone,
                camera_controller_clone,
            ) {
                eprintln!("[Error interactivo] {}", e);
            }
        });
    }

    let app = GuiApp::new(
        conexion.sdp_local.clone(),
        peer_state.clone(),
        Some(camera_controller),
        shared_frame.clone(),
        running.clone(),
        conexion.username.clone(),
    );

    eframe::run_native(
        "Bogosoft - Peer GUI",
        NativeOptions::default(),
        Box::new(|_cc| Ok(Box::new(app))),
    )?;

    Ok(())
}
