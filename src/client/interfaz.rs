use eframe::egui;
use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, atomic::AtomicBool};

use crate::client::camera::{CameraController, RgbFrame};
use crate::client::connection::Connection;
use crate::client::peer::SharedPeerState;

use crate::client::ui::{
    login_screen::pedir_username, sdp_screen::SdpScreen, video_screen::VideoScreen,
};
use crate::rtc_engine::RtcEngine;

#[derive(PartialEq)]
enum ScreenState {
    Login,
    Sdp,
    Video,
}
use crate::rtc_engine::EngineEvent;

pub struct GuiApp {
    screen: ScreenState,
    username: Option<String>,
    peer_state: SharedPeerState,
    camera_controller: Option<Arc<CameraController>>,
    running: Arc<AtomicBool>,
    #[allow(dead_code)]
    remote_textures: HashMap<String, egui::TextureHandle>,
    sdp_screen: Option<SdpScreen>,
    video_screen: Option<VideoScreen>,
    connection: Arc<Connection>,
    rgb_receivers: Arc<Mutex<HashMap<Option<u32>, Receiver<RgbFrame>>>>,
    rtc_engine: Arc<RtcEngine>,
    event_rx: Arc<Mutex<Option<Receiver<EngineEvent>>>>,
}

impl GuiApp {
    pub fn new(
        peer_state: SharedPeerState,
        camera_controller: Option<Arc<CameraController>>,
        running: Arc<AtomicBool>,
        username: String,
        connection: Arc<Connection>,
        rgb_receivers: Arc<Mutex<HashMap<Option<u32>, Receiver<RgbFrame>>>>,
        rtc_engine: Arc<RtcEngine>,
        event_rx: Option<Receiver<EngineEvent>>,
    ) -> Self {
        Self {
            screen: ScreenState::Login,
            username: Some(username),
            peer_state,
            camera_controller,
            running,
            remote_textures: HashMap::new(),
            sdp_screen: None,
            video_screen: None,
            connection,
            rgb_receivers,
            rtc_engine,
            event_rx: Arc::new(Mutex::new(event_rx)),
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
                        &self.rtc_engine.connection.sdp_local,
                        self.running.clone(),
                        self.camera_controller.clone(),
                        self.rtc_engine.clone(),
                    ));
                }

                if let Some(sdp_screen) = &mut self.sdp_screen
                    && sdp_screen.update(ctx)
                {
                    self.rtc_engine.start_camera();
                    self.video_screen = Some(VideoScreen::new(
                        self.peer_state.clone(),
                        self.camera_controller.clone(),
                        self.running.clone(),
                        self.connection.clone(),
                        self.rgb_receivers.clone(),
                        self.rtc_engine.clone(),
                        self.event_rx.clone(),
                    ));
                    self.screen = ScreenState::Video;
                }
            }

            ScreenState::Video => {
                if let Some(video_screen) = &mut self.video_screen
                    && video_screen.update(ctx)
                {
                    self.screen = ScreenState::Sdp;
                    self.sdp_screen = Some(SdpScreen::new(
                        &self.rtc_engine.connection.sdp_local,
                        self.running.clone(),
                        self.camera_controller.clone(),
                        self.rtc_engine.clone(),
                    ));
                    self.video_screen = None;
                }
            }
        }

        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }
}
