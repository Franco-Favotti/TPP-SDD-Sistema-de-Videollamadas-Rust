use eframe::NativeOptions;
use room_rtc::client::camera::CameraController;
use room_rtc::client::connection::Connection;
use room_rtc::client::interfaz::GuiApp;
use room_rtc::client::peer::create_peer_state;
use std::net::UdpSocket;
use std::sync::{Arc, atomic::AtomicBool};
use std::thread;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut conexion = Connection::new_interactive().
            map_err(|e| format!("Error creando conexión: {}", e))?;

    let running = Arc::new(AtomicBool::new(true));
    let camera_controller = Arc::new(CameraController::new());

    let socket = Arc::new(UdpSocket::bind("0.0.0.0:0").
            map_err(|e| format!("No se pudo bindear el socket: {}", e))?);
    let local_addr = socket.local_addr().
            map_err(|e| format!("No se pudo obtener dirección local: {}", e))?;
    println!("[Main] Socket binded en {}", local_addr);

    conexion.sdp_local.set_candidate_port(local_addr.port());

    let peer_state = create_peer_state(conexion.sdp_local.clone());

    {
        let conexion_clone = conexion.clone();
        let socket_clone = socket.clone();
        let running_clone = running.clone();
        let peer_state_clone = peer_state.clone();
        thread::spawn(move || {
            if let Err(e) = conexion_clone.start_interactive_with_socket(
                socket_clone,
                running_clone,
                peer_state_clone,
            ) {
                eprintln!("[Error interactivo] {}", e);
            }
        });
    }

    let app = GuiApp::new(
        conexion.sdp_local.clone(),
        peer_state.clone(),
        Some(camera_controller.clone()),
        running.clone(),
    );

    eframe::run_native(
        "Bogosoft - Peer GUI",
        NativeOptions::default(),
        Box::new(|_cc| Ok(Box::new(app))),
    )?;

    Ok(())
}
