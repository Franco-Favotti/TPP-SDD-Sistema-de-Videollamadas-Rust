use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::Receiver,
    Arc,
};

use crate::sync_utils::secure_lock;

use crate::{
    client::{
        call::rtc_engine::{EngineEvent, RtcEngine, UiReceivers},
        camera::CameraController,
        connection::Connection,
        peer::{create_peer_state, SharedPeerState},
        sdp::Sdp,
    },
    config_loader::Config,
    logger::Logger,
};

pub struct CallSession {
    pub engine: Arc<RtcEngine>,
    pub peer_state: SharedPeerState,
}

impl CallSession {
    pub fn new(
        connection: Arc<Connection>,
        camera: Arc<CameraController>,
        local_sdp: Sdp,
        remote_sdp: Sdp,
        logger: Logger,
        config: Arc<Config>,
    ) -> (Self, UiReceivers, Receiver<EngineEvent>) {
        let peer_state = create_peer_state(
            local_sdp.clone(),
            connection.socket.clone(),
            connection.dtls_cert.clone(),
            logger.clone(),
        );

        let running = Arc::new(AtomicBool::new(true));

        {
            let mut ps = secure_lock(&peer_state);
            ps.add_peer(&remote_sdp).unwrap_or_else(|e| {
                logger.error(format!("[CallSession] Error agregando peer inicial: {}", e));
                crate::client::peer::PeerId("error".to_string())
            });
        }

        let (engine, receivers, ui, event_rx) = RtcEngine::new(
            connection.clone(),
            camera.clone(),
            running.clone(),
            peer_state.clone(),
            logger.clone(),
            config,
        );

        logger.info("Spawneando threads del motor RTC...".to_string());
        engine.spawn_threads(receivers);
        engine.start_camera();

        let session = Self {
            engine: Arc::new(engine),
            peer_state,
        };

        (session, ui, event_rx)
    }

    pub fn hangup(self) {
        // ... (Sin cambios aquí) ...
        self.engine.send_bye();
        self.engine.camera_control.stop_camera();
        self.engine.running.store(false, Ordering::SeqCst);
        secure_lock(&self.peer_state).disconnect_from_all_peers();
        secure_lock(&self.engine.decoders).clear();
        *secure_lock(&self.engine.remote_ssrc) = None;
    }
}
