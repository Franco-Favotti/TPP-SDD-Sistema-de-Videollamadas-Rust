use eframe::egui;
use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, atomic::AtomicBool};

use crate::client::camera::{CameraController, RgbFrame, SharedFrame};
use crate::client::connection::Connection;
use crate::client::peer::SharedPeerState;
use crate::client::sdp::Sdp;

use crate::client::ui::{
    login_screen::pedir_username, sdp_screen::SdpScreen, video_screen::VideoScreen,
};
use crate::rtc_engine::{self, RtcEngine};

#[derive(PartialEq)]
enum ScreenState {
    Login,
    Sdp,
    Video,
}
pub struct GuiApp {
    screen: ScreenState,
    username: Option<String>,
    sdp_local: Sdp,
    peer_state: SharedPeerState,
    local_frame_camera: SharedFrame,
    camera_controller: Option<Arc<CameraController>>,
    running: Arc<AtomicBool>,
    #[allow(dead_code)]
    remote_textures: HashMap<String, egui::TextureHandle>,
    sdp_screen: Option<SdpScreen>,
    video_screen: Option<VideoScreen>,
    connection: Arc<Connection>,
    rgb_rx_ui: Option<Receiver<RgbFrame>>,
    rtc_engine: RtcEngine,
}

impl GuiApp {
    pub fn new(
        sdp_local: Sdp,
        peer_state: SharedPeerState,
        camera_controller: Option<Arc<CameraController>>,
        local_frame_camera: SharedFrame,
        running: Arc<AtomicBool>,
        username: String,
        connection: Arc<Connection>,
        rgb_rx_ui: Option<Receiver<RgbFrame>>,
        rtc_engine: RtcEngine,
    ) -> Self {
        Self {
            screen: ScreenState::Login,
            username: Some(username),
            sdp_local,
            peer_state,
            local_frame_camera,
            camera_controller,
            running,
            remote_textures: HashMap::new(),
            sdp_screen: None,
            video_screen: None,
            connection,
            rgb_rx_ui,
            rtc_engine,
        }
    }
}

impl eframe::App for GuiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        match self.screen {
            ScreenState::Login => {
                if self.username.is_none() {
                    self.username = pedir_username();
                }

                if self.username.is_some() {
                    self.screen = ScreenState::Sdp;
                } else {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }

            ScreenState::Sdp => {
                if self.sdp_screen.is_none() {
                    self.sdp_screen = Some(SdpScreen::new(
                        &self.sdp_local,
                        self.peer_state.clone(),
                        self.running.clone(),
                        self.camera_controller.clone(),
                    ));
                }

                if let Some(sdp_screen) = &mut self.sdp_screen
                    && sdp_screen.update(ctx)
                {
                    self.rtc_engine.start_camera();
                    self.video_screen = Some(VideoScreen::new(
                        self.peer_state.clone(),
                        self.local_frame_camera.clone(),
                        self.camera_controller.clone(),
                        self.running.clone(),
                        self.connection.clone(),
                        self.rgb_rx_ui
                            .take()
                            .expect("Ya se habia movido el Receiver"),
                    ));
                    self.screen = ScreenState::Video;
                }
            }

            ScreenState::Video => {
                if let Some(video_screen) = &mut self.video_screen
                    && video_screen.update(ctx)
                {
                    self.screen = ScreenState::Sdp;
                    self.sdp_screen = Some(crate::client::ui::sdp_screen::SdpScreen::new(
                        &self.sdp_local,
                        self.peer_state.clone(),
                        self.running.clone(),
                        self.camera_controller.clone(),
                    ));
                    self.video_screen = None;
                }
            }
        }

        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }
}

// #[cfg(test)]
// mod gui_tests {
//     use super::*;
//     use crate::client::camera::{CameraController, SharedFrame};
//     use crate::client::peer::{PeerState, SharedPeerState};
//     use crate::client::sdp::Sdp;
//     use std::net::UdpSocket;
//     use std::sync::atomic::AtomicBool;
//     use std::sync::{Arc, Condvar, Mutex};

//     ///Crea un objeto SDP de prueba con una IP local y un nombre de usuario fijo.
//     ///Se usa para inicializar el entorno de tests sin depender de la red real.
//     fn create_test_sdp() -> Sdp {
//         let direcc_ip = "127.0.0.1".parse().unwrap();
//         Sdp::generate(direcc_ip, 5000, "test_user")

//     }

//     ///Crea un socket UDP de prueba para usar en el estado del peer.
//     fn create_test_socket() -> Arc<UdpSocket> {
//         Arc::new(UdpSocket::bind("127.0.0.1:0").expect("No se pudo bindear socket de prueba"))
//     }

//     ///Crea un estado de pares compartido para las pruebas.
//     fn create_test_peer_state() -> SharedPeerState {
//         let local_sdp = create_test_sdp();
//         let socket = create_test_socket();
//         Arc::new(Mutex::new(PeerState::new(local_sdp, socket)))
//     }

//     ///Crea un marco de video compartido simulado.
//     fn create_test_shared_frame() -> SharedFrame {
//         Arc::new((Mutex::new(None), Condvar::new()))
//     }

//     fn create_test_connection() -> Connection {
//         use crate::client::rtp::RtpSession;
//         use crate::client::sdp::Sdp;
//         use std::net::{IpAddr, Ipv4Addr};

//         let local_ip = IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1));
//         let local_port = 5000u16;
//         let username = "test_user".to_string();

//         let sdp_local = Sdp::generate(local_ip, local_port, &username);

//         let socket =
//             Arc::new(UdpSocket::bind("127.0.0.1:0").expect("No se pudo bindear socket de prueba"));

//         let ssrc = RtpSession::generate_ssrc();
//         let rtp_session = Arc::new(RtpSession::new(ssrc, 8000));

//         Connection {
//             sdp_local,
//             rtp_session,
//             socket,
//             username,
//         }
//     }

//Verifica que la aplicacion GUI se cree correctamente.
//Comprueba que el nombre de usuario se guarde y que el SDP local
//tenga los mismos datos que el usado para la inicializacion
//     #[test]
//     fn test_gui_app_creation() {
//         let sdp = create_test_sdp();
//         let peer_state = create_test_peer_state();
//         let shared_frame = create_test_shared_frame();
//         let running = Arc::new(AtomicBool::new(true));
//         let username = "test_user".to_string();
//         let connection = create_test_connection();

//         let app = GuiApp::new(
//             sdp.clone(),
//             peer_state,
//             None,
//             shared_frame,
//             running,
//             username.clone(),
//             connection,
//         );

//         assert_eq!(app.username, Some(username));
//         assert_eq!(app.sdp_local.ice_ufrag, sdp.ice_ufrag);
//     }

//     ///Comprueba el estado inicial de la aplicacion.
//     ///Se valida que los valores por defecto esten en el estado esperado:
//     ///sin pantallas SDP ni video
//     #[test]
//     fn test_gui_app_initial_state() {
//         let sdp = create_test_sdp();
//         let peer_state = create_test_peer_state();
//         let shared_frame = create_test_shared_frame();
//         let running = Arc::new(AtomicBool::new(true));
//         let connection = create_test_connection();

//         let app = GuiApp::new(
//             sdp,
//             peer_state,
//             None,
//             shared_frame,
//             running,
//             "user".to_string(),
//             connection,
//         );
//         assert!(app.username.is_some());
//         assert!(app.sdp_screen.is_none());
//         assert!(app.video_screen.is_none());
//         assert!(app.remote_textures.is_empty());
//     }

//     ///Verifica que la aplicacion pueda crearse con un controlador de camara.
//     ///Se asegura que la camara este presente y que inicialmente no este activa.
//     #[test]
//     fn test_gui_app_with_camera_controller() {
//         let sdp = create_test_sdp();
//         let peer_state = create_test_peer_state();
//         let shared_frame = create_test_shared_frame();
//         let running = Arc::new(AtomicBool::new(true));
//         let camera = Some(Arc::new(CameraController::new()));
//         let connection = create_test_connection();

//         let app = GuiApp::new(
//             sdp,
//             peer_state,
//             camera.clone(),
//             shared_frame,
//             running,
//             "user".to_string(),
//             connection,
//         );

//         assert!(app.camera_controller.is_some());
//         if let Some(ctrl) = &app.camera_controller {
//             assert!(!ctrl.is_running());
//         }
//     }

//     ///Verifica que la aplicacion pueda inicializarse sin un controlador de camara.
//     ///Se espera que el campo camera_controller sea None.
//     #[test]
//     fn test_gui_app_without_camera_controller() {
//         let sdp = create_test_sdp();
//         let peer_state = create_test_peer_state();
//         let shared_frame = create_test_shared_frame();
//         let running = Arc::new(AtomicBool::new(true));
//         let connection = create_test_connection();

//         let app = GuiApp::new(
//             sdp,
//             peer_state,
//             None,
//             shared_frame,
//             running,
//             "user".to_string(),
//             connection,
//         );

//         assert!(app.camera_controller.is_none());
//     }

//     ///Comprueba que el nombre de usuario se asigne y almacene correctamente
//     ///al crear la instancia de la aplicacion.
//     #[test]
//     fn test_gui_app_username_handling() {
//         let sdp = create_test_sdp();
//         let peer_state = create_test_peer_state();
//         let shared_frame = create_test_shared_frame();
//         let running = Arc::new(AtomicBool::new(true));
//         let connection = create_test_connection();

//         let app = GuiApp::new(
//             sdp,
//             peer_state,
//             None,
//             shared_frame,
//             running,
//             "a".to_string(),
//             connection,
//         );

//         assert_eq!(app.username, Some("a".to_string()));
//     }
// }
