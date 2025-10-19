use eframe::NativeOptions;
use room_rtc::client::camera::CameraController;
use room_rtc::client::connection::Connection;
use room_rtc::client::interfaz::GuiApp;
use room_rtc::client::peer::create_peer_state;
use std::net::UdpSocket;
use std::sync::{Arc, atomic::AtomicBool};
use std::thread;

fn main() -> eframe::Result<()> {
    // Paso 1: crear conexión (pide puerto y username)
    let mut conexion = Connection::new_interactive().expect("Error creando conexión");

    // Paso 2: inicializar estado compartido
    let peer_state = create_peer_state(conexion.sdp_local.clone());
    let running = Arc::new(AtomicBool::new(true));
    let camera_controller = Arc::new(CameraController::new());

    // Paso 3: crear socket UDP con puerto dinámico
    let socket = Arc::new(UdpSocket::bind("0.0.0.0:0").expect("No se pudo bindear el socket"));
    let local_addr = socket.local_addr().unwrap();
    println!("[Main] Socket binded en {}", local_addr);

    // Actualizamos la SDP local con el puerto asignado
    conexion.sdp_local.set_candidate_port(local_addr.port());

    // Paso 4: lanzar la lógica del peer en hilo separado, pasando el socket
    {
        let conexion_clone = conexion.clone();
        let socket_clone = socket.clone();
        let running_clone = running.clone();
        thread::spawn(move || {
            if let Err(e) =
                conexion_clone.start_interactive_with_socket(socket_clone, running_clone)
            {
                eprintln!("[Error interactivo] {}", e);
            }
        });
    }

    // Paso 5: lanzar la GUI en el hilo principal
    let app = GuiApp::new(
        conexion.sdp_local.clone(),
        peer_state.clone(),
        Some(camera_controller.clone()),
        running.clone(),
        conexion.rtp_session.clone(),
        socket.clone(),
    );

    eframe::run_native(
        "Bogosoft - Peer GUI",
        NativeOptions::default(),
        Box::new(|_cc| Ok(Box::new(app))),
    )
}
