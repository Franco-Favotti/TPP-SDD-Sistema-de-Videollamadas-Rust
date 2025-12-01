use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::Receiver,
    Arc,
};

use crate::{
    client::{
        call::rtc_engine::{EngineEvent, RtcEngine, UiReceivers},
        camera::CameraController,
        connection::Connection,
        peer::{create_peer_state, SharedPeerState},
        sdp::Sdp,
    },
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
    ) -> (Self, UiReceivers, Receiver<EngineEvent>) {
        let peer_state = create_peer_state(
            local_sdp.clone(),
            connection.socket.clone(),
            connection.dtls_cert.clone(),
            logger.clone(),
        );

        let running = Arc::new(AtomicBool::new(true));

        {
            let mut ps = peer_state.lock().unwrap();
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
        self.engine.send_bye();
        self.engine.camera_control.stop_camera();
        self.engine.running.store(false, Ordering::SeqCst);

        {
            let mut ps = self.peer_state.lock().unwrap();
            ps.disconnect_from_all_peers();
            ps.last_event = None;
        }

        {
            let mut dec = self.engine.decoders.lock().unwrap();
            dec.clear();
        }

        {
            let mut r = self.engine.remote_ssrc.lock().unwrap();
            *r = None;
        }
    }
}
