use eframe::egui;
use std::collections::HashMap;
use std::net::UdpSocket;
use std::sync::{Arc, atomic::AtomicBool};

use crate::client::camera::{CameraController, SharedFrame};
use crate::client::peer::SharedPeerState;
use crate::client::rtp::RtpSession;
use crate::client::sdp::Sdp;

use crate::client::ui::{
    login_screen::pedir_username, sdp_screen::SdpScreen, video_screen::VideoScreen,
};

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
    socket: Arc<UdpSocket>,
    rtp_session: Arc<RtpSession>,
}

impl GuiApp {
    pub fn new(
        sdp_local: Sdp,
        peer_state: SharedPeerState,
        camera_controller: Option<Arc<CameraController>>,
        local_frame_camera: SharedFrame,
        running: Arc<AtomicBool>,
        username: String,
        socket: Arc<UdpSocket>,
        rtp_session: Arc<RtpSession>,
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
            socket,
            rtp_session,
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
                        self.rtp_session.clone()
                    ));
                }

                if let Some(sdp_screen) = &mut self.sdp_screen {
                    if sdp_screen.update(ctx) {
                        self.video_screen = Some(VideoScreen::new(
                            self.peer_state.clone(),
                            self.local_frame_camera.clone(),
                            self.camera_controller.clone(),
                            self.running.clone(),
                            self.socket.clone(),
                            self.rtp_session.clone(),
                        ));
                        self.screen = ScreenState::Video;
                    }
                }
            }

            ScreenState::Video => {
                if let Some(video_screen) = &mut self.video_screen {
                    video_screen.update(ctx);
                }
            }
        }

        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }
}
