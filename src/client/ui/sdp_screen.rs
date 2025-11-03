use crate::client::peer::SharedPeerState;
use crate::client::sdp::Sdp;
use crate::client::sdp::sdp_parser::parse_sdp_from_string;
use crate::client::{camera::CameraController};
use arboard::Clipboard;
use eframe::egui;
use std::sync::{Arc, atomic::AtomicBool};

pub struct SdpScreen {
    pub local_sdp: String,
    pub remote_sdp: String,
    pub peer_state: SharedPeerState,
    pub status: String,
    pub running: Arc<AtomicBool>,
    pub camera_controller: Option<Arc<CameraController>>,
    pub connected: bool,
    // rtp_session: Arc<RtpSession>,
}

impl SdpScreen {
    pub fn new(
        sdp: &Sdp,
        peer_state: SharedPeerState,
        running: Arc<AtomicBool>,
        camera_controller: Option<Arc<CameraController>>,
    ) -> Self {
        Self {
            local_sdp: sdp.to_string(),
            remote_sdp: String::new(),
            peer_state,
            status: "Listo".into(),
            running,
            camera_controller,
            connected: false,
            // rtp_session
        }
    }

    fn copy_local_sdp_to_clipboard(&mut self) -> Result<(), String> {
        let mut clip = Clipboard::new().map_err(|e| format!("Clipboard init: {}", e))?;
        clip.set_text(self.local_sdp.clone())
            .map_err(|e| format!("Clipboard set: {}", e))?;
        self.status = "SDP copiado al portapapeles".to_string();
        Ok(())
    }

    fn paste_remote_sdp_from_clipboard_and_add(&mut self) -> Result<(), String> {
        let mut clip = Clipboard::new().map_err(|e| format!("Clipboard init: {}", e))?;
        let txt = clip
            .get_text()
            .map_err(|e| format!("Clipboard get: {}", e))?;
        if txt.trim().is_empty() {
            return Err("Portapapeles vacío".to_string());
        }
        self.remote_sdp = txt.clone();
        self.parse_and_add_sdp(&txt)
    }

    fn parse_and_add_sdp(&mut self, sdp_text: &str) -> Result<(), String> {
        let remote_sdp = parse_sdp_from_string(sdp_text)
            .map_err(|e| format!("Error parseando SDP: {}", e))?;

        {
            let mut state = self.peer_state.lock().map_err(|_| "Lock poisoned".to_string())?;
            let id = state
                .add_peer(&remote_sdp)
                .map_err(|e| format!("Add peer: {}", e))?;
            state.mark_active(&id);

            // 👇 acá notificás al ICE Agent del Connection
            if let Some(connection) = self.camera_controller.as_ref() {
                // o self.connection.ice_agent si lo guardás en la GUI
                println!("[ICE] Recibido SDP remoto con {} candidatos", remote_sdp.candidates.len());
                // connection.ice_agent.add_remote_candidates(remote_sdp.candidates.clone());
            }

            id
        };

        self.status = format!("Peer '{}' agregado", remote_sdp.ice_ufrag);
        self.connected = true;
        Ok(())
    }


    pub fn update(&mut self, ctx: &egui::Context) -> bool {
        let mut changed_to_video = false;

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Bogosoft - Intercambio SDP");

            ui.horizontal(|ui| {
                if ui.button("Copiar SDP local").clicked() {
                    let _ = self.copy_local_sdp_to_clipboard();
                }
                if ui.button("Pegar SDP remoto y agregar").clicked() {
                    let _ = self.paste_remote_sdp_from_clipboard_and_add();
                }
            });

            ui.separator();
            ui.label("SDP local:");
            egui::ScrollArea::vertical()
                .max_height(160.0)
                .show(ui, |ui| {
                    ui.code(&self.local_sdp);
                });

            ui.add(egui::TextEdit::multiline(&mut self.remote_sdp).desired_rows(8));

            ui.horizontal(|ui| {
                if ui.button("Conectar").clicked() {
                    if !self.remote_sdp.is_empty() {
                        let _remote_sdp_clone = self.remote_sdp.clone();
                        if self.parse_and_add_sdp(&_remote_sdp_clone).is_ok() {
                            self.connected = true;
                            self.status = "Conectado correctamente".to_string();
                            changed_to_video = true;
                        } else {
                            self.status = "Error al conectar".to_string();
                        }
                    } else {
                        self.status = "Campo SDP remoto vacío".to_string();
                    }
                }

                if ui.button("Salir").clicked() {
                    self.running
                        .store(false, std::sync::atomic::Ordering::SeqCst);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });

            ui.separator();
            ui.label(&self.status);
        });

        changed_to_video
    }

    pub fn should_go_to_video(&self) -> bool {
        self.connected
    }
}

/* 
#[cfg(test)]
mod sdp_screen_tests {
    use super::*;
    use crate::client::camera::CameraController;
    use crate::client::peer::{PeerState, SharedPeerState};
    use crate::client::sdp::Sdp;
    use crate::client::sdp::sdp_struct::IceCandidate;
    use std::sync::{Arc, Mutex, atomic::AtomicBool};

    ///Crea un SDP de prueba con direccion IP local y un candidato
    fn create_test_sdp() -> Sdp {
        let direcc_ip = "127.0.0.1".parse().unwrap();
        let mut sdp = Sdp::generate(direcc_ip, 5000, &("test_user".to_string()));
        sdp.candidates.push(IceCandidate {
            foundation: "2".to_string(),
            component_id: 1,
            transport: "UDP".to_string(),
            priority: 2130706430,
            address: "127.0.0.1".parse().unwrap(),
            port: 5001,
            typ: "host".to_string(),
        });
        sdp
    }

    ///Crea un estado de peer compartido para pruebas
    fn create_test_peer_state() -> SharedPeerState {
        let local_sdp = create_test_sdp();
        Arc::new(Mutex::new(PeerState::new(local_sdp)))
    }

    ///Verifica que la pantalla SDP se cree correctamente con los valores iniciales
    #[test]
    fn test_sdp_screen_creation() {
        let sdp = create_test_sdp();
        let peer_state = create_test_peer_state();
        let running = Arc::new(AtomicBool::new(true));

        let screen = SdpScreen::new(&sdp, peer_state, running, None);

        assert!(!screen.local_sdp.is_empty());
        assert!(screen.remote_sdp.is_empty());
        assert_eq!(screen.status, "Listo");
        assert!(!screen.connected);
    }

    ///Verifica el estado inicial de los campos de la pantalla SDP
    #[test]
    fn test_sdp_screen_initial_state() {
        let sdp = create_test_sdp();
        let peer_state = create_test_peer_state();
        let running = Arc::new(AtomicBool::new(true));

        let screen = SdpScreen::new(&sdp, peer_state, running, None);

        assert!(screen.local_sdp.contains("test_user"));
        assert_eq!(screen.remote_sdp, "");
        assert!(!screen.should_go_to_video());
    }

    ///Verifica que se pueda crear una pantalla SDP con controlador de camara
    #[test]
    fn test_sdp_screen_with_camera_controller() {
        let sdp = create_test_sdp();
        let peer_state = create_test_peer_state();
        let running = Arc::new(AtomicBool::new(true));
        let camera = Some(Arc::new(CameraController::new()));

        let screen = SdpScreen::new(&sdp, peer_state, running, camera.clone());

        assert!(screen.camera_controller.is_some());
    }

    ///Verifica que se pueda crear una pantalla SDP sin controlador de camara
    #[test]
    fn test_sdp_screen_without_camera_controller() {
        let sdp = create_test_sdp();
        let peer_state = create_test_peer_state();
        let running = Arc::new(AtomicBool::new(true));

        let screen = SdpScreen::new(&sdp, peer_state, running, None);

        assert!(screen.camera_controller.is_none());
    }

    ///Verifica que el parseo de un SDP remoto valido funcione correctamente
    #[test]
    fn test_parse_and_add_sdp_valid() {
        let local_sdp = create_test_sdp();
        let peer_state = create_test_peer_state();
        let running = Arc::new(AtomicBool::new(true));

        let mut screen = SdpScreen::new(&local_sdp, peer_state.clone(), running, None);

        let remote_sdp_str = "v=0\no=remote 123 1 IN IP4 192.168.1.2\ns=Test\nt=0 0\nm=application 6000 UDP 0\nc=IN IP4 192.168.1.2\na=ice-ufrag:remote_user\na=ice-pwd:password123\na=ice-options:trickle\na=candidate:1 1 UDP 2130706431 192.168.1.2 6000 typ host\n";

        let result = screen.parse_and_add_sdp(remote_sdp_str);
        assert!(result.is_ok());
        assert!(screen.connected);
        assert!(screen.status.contains("agregado"));
    }

    ///Verifica que un SDP invalido genere error al parsear
    #[test]
    fn test_parse_and_add_sdp_invalid() {
        let sdp = create_test_sdp();
        let peer_state = create_test_peer_state();
        let running = Arc::new(AtomicBool::new(true));

        let mut screen = SdpScreen::new(&sdp, peer_state, running, None);

        let invalid_sdp = "invalid sdp data";
        let result = screen.parse_and_add_sdp(invalid_sdp);

        assert!(result.is_err());
        assert!(!screen.connected);
    }

    ///Verifica que un texto SDP vacio genere error
    #[test]
    fn test_parse_and_add_sdp_empty() {
        let sdp = create_test_sdp();
        let peer_state = create_test_peer_state();
        let running = Arc::new(AtomicBool::new(true));

        let mut screen = SdpScreen::new(&sdp, peer_state, running, None);

        let result = screen.parse_and_add_sdp("");
        assert!(result.is_err());
    }

    ///Verifica que should_go_to_video sea falso cuando no hay conexion
    #[test]
    fn test_should_go_to_video_false() {
        let sdp = create_test_sdp();
        let peer_state = create_test_peer_state();
        let running = Arc::new(AtomicBool::new(true));

        let screen = SdpScreen::new(&sdp, peer_state, running, None);

        assert!(!screen.should_go_to_video());
    }

    ///Verifica que should_go_to_video sea verdadero cuando hay conexion
    #[test]
    fn test_should_go_to_video_true() {
        let sdp = create_test_sdp();
        let peer_state = create_test_peer_state();
        let running = Arc::new(AtomicBool::new(true));

        let mut screen = SdpScreen::new(&sdp, peer_state, running, None);
        screen.connected = true;

        assert!(screen.should_go_to_video());
    }

    ///Verifica que el valor del SDP remoto se actualice correctamente
    #[test]
    fn test_remote_sdp_update() {
        let sdp = create_test_sdp();
        let peer_state = create_test_peer_state();
        let running = Arc::new(AtomicBool::new(true));

        let mut screen = SdpScreen::new(&sdp, peer_state, running, None);

        screen.remote_sdp = "test remote sdp".to_string();
        assert_eq!(screen.remote_sdp, "test remote sdp");
    }

    ///Verifica que el estado de status se pueda modificar correctamente
    #[test]
    fn test_status_updates() {
        let sdp = create_test_sdp();
        let peer_state = create_test_peer_state();
        let running = Arc::new(AtomicBool::new(true));

        let mut screen = SdpScreen::new(&sdp, peer_state, running, None);

        screen.status = "Test status".to_string();
        assert_eq!(screen.status, "Test status");
    }

    ///Verifica que la bandera de ejecucion (running) pueda cambiar de estado
    #[test]
    fn test_running_flag_access() {
        let running = Arc::new(AtomicBool::new(true));

        assert!(running.load(std::sync::atomic::Ordering::SeqCst));

        running.store(false, std::sync::atomic::Ordering::SeqCst);
        assert!(!running.load(std::sync::atomic::Ordering::SeqCst));
    }

    ///Verifica que el SDP local contenga la version del protocolo
    #[test]
    fn test_local_sdp_contains_version() {
        let sdp = create_test_sdp();
        let peer_state = create_test_peer_state();
        let running = Arc::new(AtomicBool::new(true));

        let screen = SdpScreen::new(&sdp, peer_state, running, None);

        assert!(screen.local_sdp.contains("v=0"));
    }

    ///Verifica que el SDP local contenga una linea de medio (m=)
    #[test]
    fn test_local_sdp_contains_media() {
        let sdp = create_test_sdp();
        let peer_state = create_test_peer_state();
        let running = Arc::new(AtomicBool::new(true));

        let screen = SdpScreen::new(&sdp, peer_state, running, None);

        assert!(screen.local_sdp.contains("m="));
    }

    ///Verifica que el SDP local contenga el atributo ice-ufrag
    #[test]
    fn test_local_sdp_contains_ice_ufrag() {
        let sdp = create_test_sdp();
        let peer_state = create_test_peer_state();
        let running = Arc::new(AtomicBool::new(true));

        let screen = SdpScreen::new(&sdp, peer_state, running, None);

        assert!(screen.local_sdp.contains("a=ice-ufrag:"));
    }

    ///Verifica que el estado conectado pueda alternarse correctamente
    #[test]
    fn test_connected_state_toggle() {
        let sdp = create_test_sdp();
        let peer_state = create_test_peer_state();
        let running = Arc::new(AtomicBool::new(true));

        let mut screen = SdpScreen::new(&sdp, peer_state, running, None);

        assert!(!screen.connected);
        screen.connected = true;
        assert!(screen.connected);
        screen.connected = false;
        assert!(!screen.connected);
    }

    ///Verifica que el estado de los peers sea accesible desde el mutex compartido
    #[test]
    fn test_peer_state_shared_access() {
        let peer_state = create_test_peer_state();

        let state = peer_state.lock().unwrap();
        assert_eq!(state.peers.len(), 0);
    }

    ///Verifica que se puedan crear multiples pantallas SDP independientes
    #[test]
    fn test_multiple_sdp_screens() {
        let sdp1 = create_test_sdp();
        let sdp2 = create_test_sdp();
        let peer_state1 = create_test_peer_state();
        let peer_state2 = create_test_peer_state();
        let running1 = Arc::new(AtomicBool::new(true));
        let running2 = Arc::new(AtomicBool::new(true));

        let screen1 = SdpScreen::new(&sdp1, peer_state1, running1, None);
        let screen2 = SdpScreen::new(&sdp2, peer_state2, running2, None);

        assert!(!screen1.connected);
        assert!(!screen2.connected);
    }

    ///Verifica que falle el parseo cuando el SDP remoto no tiene candidatos
    #[test]
    fn test_parse_and_add_sdp_no_candidates() {
        let sdp = create_test_sdp();
        let peer_state = create_test_peer_state();
        let running = Arc::new(AtomicBool::new(true));

        let mut screen = SdpScreen::new(&sdp, peer_state, running, None);

        let sdp_without_candidates = "v=0\no=remote 123 1 IN IP4 192.168.1.2\ns=Test\nt=0 0\nm=application 6000 UDP 0\nc=IN IP4 192.168.1.2\na=ice-ufrag:remote_user\na=ice-pwd:password123\n";

        let result = screen.parse_and_add_sdp(sdp_without_candidates);
        assert!(result.is_err());
    }

    ///Verifica que el valor inicial del estado sea "Listo"
    #[test]
    fn test_status_initial_value() {
        let sdp = create_test_sdp();
        let peer_state = create_test_peer_state();
        let running = Arc::new(AtomicBool::new(true));

        let screen = SdpScreen::new(&sdp, peer_state, running, None);

        assert_eq!(screen.status, "Listo");
    }
}

*/