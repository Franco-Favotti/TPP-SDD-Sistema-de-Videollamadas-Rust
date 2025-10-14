///logica del struct IceAgent

use crate::client::ice::{
    candidate::{CandidatePair, CheckState},
    state::IceState,
    stun,
};
use crate::client::sdp::Sdp;
use crate::errors::Error;
use std::net::{SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub struct IceAgent {
    pub state: Arc<Mutex<IceState>>,
    pub local_sdp: Sdp,
    pub remote_sdp: Sdp,
    pub candidate_pairs: Arc<Mutex<Vec<CandidatePair>>>,
    pub selected_pair: Arc<Mutex<Option<CandidatePair>>>,
    pub socket: Arc<UdpSocket>,
    pub controlling: bool,
}

impl IceAgent {
    pub fn new(local_sdp: Sdp, remote_sdp: Sdp, controlling: bool) -> Result<Self, Error> {
        let local_addr = local_sdp
            .get_candidate_addr()
            .ok_or(Error::NoLocalCandidate)?;

        let socket = UdpSocket::bind(local_addr)
            .map_err(|e| Error::BindFailed(format!("{} - {}", local_addr, e)))?;

        socket
            .set_read_timeout(Some(Duration::from_secs(3)))
            .map_err(|e| Error::CriticalIO(format!("Error setting timeout: {}", e)))?;

        println!("[ICE] Socket bindeado en: {}", local_addr);
        println!(
            "[ICE] Rol: {}",
            if controlling { "Controlling" } else { "Controlled" }
        );

        Ok(Self {
            state: Arc::new(Mutex::new(IceState::New)),
            local_sdp,
            remote_sdp,
            candidate_pairs: Arc::new(Mutex::new(Vec::new())),
            selected_pair: Arc::new(Mutex::new(None)),
            socket: Arc::new(socket),
            controlling,
        })
    }

    pub fn generate_candidate_pairs(&self) -> Result<(), Error> {
        let mut pairs = self.candidate_pairs.lock().unwrap();
        pairs.clear();

        for local in &self.local_sdp.candidates {
            for remote in &self.remote_sdp.candidates {
                let priority = self.calculate_pair_priority(local.priority, remote.priority);

                pairs.push(CandidatePair {
                    local: local.clone(),
                    remote: remote.clone(),
                    priority,
                    state: CheckState::Waiting,
                    nominated: false,
                });
            }
        }

        pairs.sort_by(|a, b| b.priority.cmp(&a.priority));

        println!("[ICE] Generados {} pares de candidatos", pairs.len());
        Ok(())
    }

    fn calculate_pair_priority(&self, local_priority: u64, remote_priority: u64) -> u64 {
        let (g, d) = if self.controlling {
            (local_priority, remote_priority)
        } else {
            (remote_priority, local_priority)
        };

        let min = g.min(d);
        let max = g.max(d);
        (1u64 << 32) * min + 2 * max + if g > d { 1 } else { 0 }
    }

    pub fn start_connectivity_checks(&self) -> Result<(), Error> {
        {
            *self.state.lock().unwrap() = IceState::Checking;
        }

        println!("[ICE] Iniciando connectivity checks...");

        let pairs = self.candidate_pairs.lock().unwrap().clone();
        for (i, pair) in pairs.iter().enumerate() {
            println!(
                "[ICE] Testeando par {}: {}:{} -> {}:{}",
                i, pair.local.address, pair.local.port, pair.remote.address, pair.remote.port
            );

            match self.perform_connectivity_check(pair) {
                Ok(true) => {
                    println!("[ICE] Par {} funciona!", i);
                    *self.state.lock().unwrap() = IceState::Connected;
                    *self.selected_pair.lock().unwrap() = Some(pair.clone());
                    return Ok(());
                }
                Ok(false) => println!("[ICE] Par {} falló", i),
                Err(e) => eprintln!("[ICE] Error en par {}: {}", i, e),
            }
        }

        *self.state.lock().unwrap() = IceState::Failed;
        Err(Error::ConnectionFailed(
            "Todos los pares fallaron".to_string(),
        ))
    }

    fn perform_connectivity_check(&self, pair: &CandidatePair) -> Result<bool, Error> {
        let remote_addr = SocketAddr::new(pair.remote.address, pair.remote.port);
        let binding_request = stun::create_binding_request()?;

        self.socket
            .send_to(&binding_request, remote_addr)
            .map_err(|e| Error::CriticalIO(format!("Error enviando STUN request: {}", e)))?;

        let mut buf = [0u8; 1024];
        let start = Instant::now();
        let max_wait = Duration::from_secs(3);

        loop {
            if start.elapsed() >= max_wait {
                return Ok(false);
            }

            match self.socket.recv_from(&mut buf) {
                Ok((size, addr)) if addr == remote_addr => {
                    if stun::is_valid_binding_response(&buf[..size]) {
                        return Ok(true);
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
                Err(e) => return Err(Error::CriticalIO(format!("Error recibiendo: {}", e))),
                _ => {}
            }
        }
    }

    pub fn get_selected_socket(&self) -> Result<Arc<UdpSocket>, Error> {
        if self.selected_pair.lock().unwrap().is_none() {
            return Err(Error::ConnectionFailed(
                "No hay par de candidatos seleccionado".to_string(),
            ));
        }
        Ok(self.socket.clone())
    }

    pub fn get_remote_addr(&self) -> Result<SocketAddr, Error> {
        self.selected_pair
            .lock()
            .unwrap()
            .as_ref()
            .map(|p| SocketAddr::new(p.remote.address, p.remote.port))
            .ok_or_else(|| {
                Error::ConnectionFailed("No hay par de candidatos seleccionado".to_string())
            })
    }
}
