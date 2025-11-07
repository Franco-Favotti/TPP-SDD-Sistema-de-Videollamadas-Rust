use crate::client::camera::{CameraController, RgbFrame, SharedFrame};
use crate::client::connection::Connection;
use crate::client::peer::SharedPeerState;
use crate::client::rtcp;
use eframe::egui;
use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, atomic::AtomicBool};

pub struct VideoScreen {
    pub peer_state: SharedPeerState,
    pub local_frame_camera: SharedFrame,
    pub camera_controller: Option<Arc<CameraController>>,
    pub remote_textures: HashMap<String, egui::TextureHandle>,
    pub status: String,
    pub running: Arc<AtomicBool>,
    pub connection: Arc<Connection>,
    rgb_rx_ui: Receiver<RgbFrame>,
    local_cam_texture: Option<egui::TextureHandle>,
}

impl VideoScreen {
    pub fn new(
        peer_state: SharedPeerState,
        local_frame_camera: SharedFrame,
        camera_controller: Option<Arc<CameraController>>,
        running: Arc<AtomicBool>,
        connection: Arc<Connection>,
        rgb_rx_ui: Receiver<RgbFrame>,
    ) -> Self {
        Self {
            peer_state,
            local_frame_camera,
            camera_controller,
            remote_textures: HashMap::new(),
            status: "Transmisión activa".into(),
            running,
            connection,
            rgb_rx_ui,
            local_cam_texture: None,
        }
    }

    /// Devuelve true si la UI debe volver a la pantalla SDP (llamada finalizada)
    pub fn update(&mut self, ctx: &egui::Context) -> bool {
        let mut should_go_to_sdp = false;
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Bogosoft - Videollamada");
            ui.separator();

            if let Some(ctrl) = &self.camera_controller {
                ui.horizontal(|ui| {
                    if ui.button("Camara ON").clicked() {
                        ctrl.start_camera();
                        self.status = "Camara: ON".to_string();
                    }
                    if ui.button("Camara OFF").clicked() {
                        ctrl.stop_camera();
                        self.status = "Camara: OFF".to_string();
                    }
                    if ui.button("Cerrar programa").clicked() {
                        self.running
                            .store(false, std::sync::atomic::Ordering::SeqCst);
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if ui.button("Finalizar llamada").clicked() {
                        // Detenemos la cámara primero
                        if let Some(ctrl) = &self.camera_controller {
                            ctrl.stop_camera();
                        }

                        // Enviamos RTCP BYE a todos los peers activos
                        if let Ok(mut state) = self.peer_state.lock() {
                            for peer_info in state.get_active_peers() {
                                let _ = rtcp::send_bye(
                                    &self.connection.socket,
                                    &peer_info.remote_addr.to_string(),
                                    self.connection.rtp_session.ssrc(),
                                    Some(format!("Cierre de sesión con {}", peer_info.id.0)),
                                );
                                println!("[RTCP] Enviado BYE a {}", peer_info.remote_addr);
                            }

                            state.disconnect_from_all_peers();
                            println!("[Peer] Todos los peers desconectados y limpiados.");
                        }

                        self.status = "Llamada finalizada".to_string();
                        // Limpiar texturas remotas y avisar al GUI que vuelva a SDP
                        self.remote_textures.clear();
                        should_go_to_sdp = true;
                    }
                });
            }
            if let Ok(frame) = self.rgb_rx_ui.try_recv() {
                let color_image = egui::ColorImage::from_rgb(
                    [frame.width as usize, frame.height as usize],
                    &frame.buffer,
                );

                if let Some(ssrc) = frame.ssrc {
                    // 👉 Frame remoto
                    let key = format!("remote_{}", ssrc);
                    let entry = self.remote_textures.entry(key.clone());
                    let tex = entry.or_insert_with(|| {
                        ctx.load_texture(&key, color_image.clone(), egui::TextureOptions::LINEAR)
                    });
                    tex.set(color_image, egui::TextureOptions::LINEAR);
                } else {
                    // 👉 Frame local (cámara)
                    match &mut self.local_cam_texture {
                        Some(tex) => tex.set(color_image, egui::TextureOptions::LINEAR),
                        None => {
                            let tex = ctx.load_texture(
                                "local_cam",
                                color_image,
                                egui::TextureOptions::LINEAR,
                            );
                            self.local_cam_texture = Some(tex);
                        }
                    }
                }
            }

            ui.horizontal_wrapped(|ui| {
                // Cámara local
                if let Some(tex) = &self.local_cam_texture {
                    ui.group(|ui| {
                        ui.label("Cámara local:");
                        ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(320.0, 240.0)));
                    });
                }

                // Cámaras remotas
                for (key, tex) in &self.remote_textures {
                    ui.group(|ui| {
                        ui.label(format!("Remoto ({})", key));
                        ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(320.0, 240.0)));
                    });
                }
            });

            // let (frame_lock, _) = &*self.local_frame_camera;
            // if let Ok(frame_lock) = frame_lock.lock() {
            //     if let Some(frame) = &*frame_lock {
            //         let (w, h) = frame.dimensions();
            //         let color_image =
            //             egui::ColorImage::from_rgb([w as usize, h as usize], frame.as_raw());

            //         let texture = ctx.load_texture(
            //             "local_cam",
            //             color_image.clone(),
            //             egui::TextureOptions::LINEAR,
            //         );

            //         ui.group(|ui| {
            //             ui.label("Cámara local:");
            //             ui.add(
            //                 egui::Image::new(&texture).fit_to_exact_size(egui::vec2(320.0, 240.0)),
            //             );
            //         });
            //     } else {
            //         ui.label("Esperando frame local...");
            //     }
            // }

            // ui.separator();
            // ui.heading("Cámaras remotas:");

            // if let Ok(state) = self.peer_state.lock() {
            //     for (peer_id, shared_frame) in &state.peers_frames {
            //         let (lock, _) = &**shared_frame;
            //         if let Ok(frame_lock) = lock.lock()
            //             && let Some(frame) = &*frame_lock
            //         {
            //             let (w, h) = frame.dimensions();

            //             let color_image =
            //                 egui::ColorImage::from_rgb([w as usize, h as usize], frame.as_raw());
            //             let peer_id_str = peer_id.0.clone();

            //             let entry = self.remote_textures.entry(peer_id_str.clone());
            //             let tex = entry.or_insert_with(|| {
            //                 ctx.load_texture(
            //                     &peer_id_str,
            //                     color_image.clone(),
            //                     egui::TextureOptions::LINEAR,
            //                 )
            //             });
            //             tex.set(color_image, egui::TextureOptions::LINEAR);

            //             ui.group(|ui| {
            //                 ui.label(format!("Peer: {}", peer_id_str));
            //                 ui.add(
            //                     egui::Image::new(&*tex).fit_to_exact_size(egui::vec2(320.0, 240.0)),
            //                 );
            //             });
            //         }
            //     }
            // }

            ui.separator();
            ui.label(&self.status);
        });

        should_go_to_sdp
    }
}

/*
#[cfg(test)]
mod video_screen_tests {
    use super::*;
    use crate::client::camera::{CameraController, SharedFrame};
    use crate::client::peer::{PeerState, SharedPeerState};
    use crate::client::sdp::Sdp;
    use crate::client::connection::Connection;
    use std::sync::{Arc, Condvar, Mutex, atomic::AtomicBool};

    fn create_test_sdp() -> Sdp {
        let direcc_ip = "127.0.0.1".parse().unwrap();
        let sdp = Sdp::generate(direcc_ip, 5000, &("test_user".to_string()));
        sdp
    }

    fn create_test_peer_state() -> SharedPeerState {
        let local_sdp = create_test_sdp();
        Arc::new(Mutex::new(PeerState::new(local_sdp)))
    }

    fn create_test_shared_frame() -> SharedFrame {
        Arc::new((Mutex::new(None), Condvar::new()))
    }

    fn create_test_connection() -> Connection {
        use std::net::{IpAddr, Ipv4Addr, UdpSocket};
        use std::sync::Arc;
        use crate::client::rtp::RtpSession;
        use crate::client::sdp::Sdp;

        let local_ip = IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1));
        let local_port = 5000u16;
        let username = "test_user".to_string();

        let sdp_local = Sdp::generate(local_ip, local_port, &username);

        let socket = Arc::new(UdpSocket::bind("127.0.0.1:0").expect("No se pudo bindear socket de prueba"));

        let ssrc = RtpSession::generate_ssrc();
        let rtp_session = Arc::new(RtpSession::new(ssrc, 8000));

        Connection {
            sdp_local,
            rtp_session,
            socket,
            username,
        }
    }


    ///Verifica que al crear una nueva instancia de VideoScreen se inicialicen correctamente los valores por defecto
    #[test]
    fn test_video_screen_creation() {
        let peer_state = create_test_peer_state();
        let shared_frame = create_test_shared_frame();
        let running = Arc::new(AtomicBool::new(true));
        let connection = create_test_connection();

        let screen = VideoScreen::new(peer_state, shared_frame, None, running, connection);

        assert!(screen.remote_textures.is_empty());
        assert_eq!(screen.status, "Transmisión activa");
    }

    ///Verifica el estado inicial del VideoScreen, incluyendo la camara y el flag running
    #[test]
    fn test_video_screen_initial_state() {
        let peer_state = create_test_peer_state();
        let shared_frame = create_test_shared_frame();
        let running = Arc::new(AtomicBool::new(true));
        let connection = create_test_connection();

        let screen = VideoScreen::new(peer_state, shared_frame, None, running.clone(), connection);

        assert!(running.load(std::sync::atomic::Ordering::SeqCst));
        assert!(screen.camera_controller.is_none());
        assert_eq!(screen.status, "Transmisión activa");
    }

    ///Verifica que se pueda crear una instancia de VideoScreen con un controlador de camara activo
    #[test]
    fn test_video_screen_with_camera_controller() {
        let peer_state = create_test_peer_state();
        let shared_frame = create_test_shared_frame();
        let running = Arc::new(AtomicBool::new(true));
        let camera = Some(Arc::new(CameraController::new()));
        let connection = create_test_connection();

        let screen = VideoScreen::new(peer_state, shared_frame, camera.clone(), running, connection);

        assert!(screen.camera_controller.is_some());
        if let Some(ctrl) = &screen.camera_controller {
            assert!(!ctrl.is_running());
        }
    }

    ///Verifica que el VideoScreen pueda crearse sin un controlador de camara
    #[test]
    fn test_video_screen_without_camera_controller() {
        let peer_state = create_test_peer_state();
        let shared_frame = create_test_shared_frame();
        let running = Arc::new(AtomicBool::new(true));
        let connection = create_test_connection();

        let screen = VideoScreen::new(peer_state, shared_frame, None, running, connection);

        assert!(screen.camera_controller.is_none());
    }

    ///Verifica que el mapa de texturas remotas se inicie vacio
    #[test]
    fn test_video_screen_remote_textures_empty() {
        let peer_state = create_test_peer_state();
        let shared_frame = create_test_shared_frame();
        let running = Arc::new(AtomicBool::new(true));
        let connection = create_test_connection();

        let screen = VideoScreen::new(peer_state, shared_frame, None, running, connection);

        assert!(screen.remote_textures.is_empty());
        assert_eq!(screen.remote_textures.len(), 0);
    }

    ///Verifica que el estado de texto 'status' pueda actualizarse correctamente
    #[test]
    fn test_video_screen_status_updates() {
        let peer_state = create_test_peer_state();
        let shared_frame = create_test_shared_frame();
        let running = Arc::new(AtomicBool::new(true));
        let connection = create_test_connection();

        let mut screen = VideoScreen::new(peer_state, shared_frame, None, running, connection);

        screen.status = "Camara activada".to_string();
        assert_eq!(screen.status, "Camara activada");

        screen.status = "Camara desactivada".to_string();
        assert_eq!(screen.status, "Camara desactivada");
    }

    ///Simula el inicio de la camara y verifica que el estado se actualice a ON
    #[test]
    fn test_video_screen_camera_start_simulation() {
        let peer_state = create_test_peer_state();
        let shared_frame = create_test_shared_frame();
        let running = Arc::new(AtomicBool::new(true));
        let camera = Arc::new(CameraController::new());
        let connection = create_test_connection();

        let mut screen =
            VideoScreen::new(peer_state, shared_frame, Some(camera.clone()), running, connection);

        if let Some(ctrl) = &screen.camera_controller {
            ctrl.start_camera();
            screen.status = "Camara: ON".to_string();

            assert!(ctrl.is_running());
            assert_eq!(screen.status, "Camara: ON");
        }
    }

    ///Simula la detencion de la camara y verifica que el estado se actualice a OFF
    #[test]
    fn test_video_screen_camera_stop_simulation() {
        let peer_state = create_test_peer_state();
        let shared_frame = create_test_shared_frame();
        let running = Arc::new(AtomicBool::new(true));
        let camera = Arc::new(CameraController::new());
        let connection = create_test_connection();

        let mut screen =
            VideoScreen::new(peer_state, shared_frame, Some(camera.clone()), running, connection);

        if let Some(ctrl) = &screen.camera_controller {
            ctrl.start_camera();
            assert!(ctrl.is_running());

            ctrl.stop_camera();
            screen.status = "Camara: OFF".to_string();

            assert!(!ctrl.is_running());
            assert_eq!(screen.status, "Camara: OFF");
        }
    }

    ///Verifica que se puedan crear multiples instancias de VideoScreen independientes
    #[test]
    fn test_video_screen_multiple_instances() {
        let peer_state1 = create_test_peer_state();
        let peer_state2 = create_test_peer_state();
        let shared_frame1 = create_test_shared_frame();
        let shared_frame2 = create_test_shared_frame();
        let running1 = Arc::new(AtomicBool::new(true));
        let running2 = Arc::new(AtomicBool::new(true));
        let connection1 = create_test_connection();
        let connection2 = create_test_connection();

        let screen1 = VideoScreen::new(peer_state1, shared_frame1, None, running1, connection1);
        let screen2 = VideoScreen::new(peer_state2, shared_frame2, None, running2, connection2);

        assert!(screen1.remote_textures.is_empty());
        assert!(screen2.remote_textures.is_empty());
    }
}

*/
