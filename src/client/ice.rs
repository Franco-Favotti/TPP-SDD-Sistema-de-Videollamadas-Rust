use crate::client::sdp::{IceCandidate, Sdp};
use crate::errors::Error;
use std::net::{SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
pub enum IceState {
    New,
    Checking,
    Connected,
    Completed,
    Failed,
    Closed,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CandidateType {
    Host,
    ServerReflexive,
    PeerReflexive,
    Relay,
}

#[derive(Debug, Clone)]
pub struct CandidatePair {
    pub local: IceCandidate,
    pub remote: IceCandidate,
    pub priority: u64,
    pub state: CheckState,
    pub nominated: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CheckState {
    Waiting,
    InProgress,
    Succeeded,
    Failed,
    Frozen,
}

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
            if controlling {
                "Controlling"
            } else {
                "Controlled"
            }
        );

        Ok(IceAgent {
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
        let mut pairs = self
            .candidate_pairs
            .lock()
            .map_err(|e| Error::CriticalIO(format!("Lock poisoned: {}", e)))?;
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
        for (i, pair) in pairs.iter().enumerate() {
            println!(
                "[ICE] Par {}: {}:{} <-> {}:{} (priority: {})",
                i,
                pair.local.address,
                pair.local.port,
                pair.remote.address,
                pair.remote.port,
                pair.priority
            );
        }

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
            let mut state = self
                .state
                .lock()
                .map_err(|e| Error::CriticalIO(format!("Lock poisoned: {}", e)))?;
            *state = IceState::Checking;
        }
        println!("[ICE] Iniciando connectivity checks...");

        let pairs = {
            let pairs_lock = self
                .candidate_pairs
                .lock()
                .map_err(|e| Error::CriticalIO(format!("Lock poisoned: {}", e)))?;
            pairs_lock.clone()
        };

        for (i, pair) in pairs.iter().enumerate() {
            println!(
                "[ICE] Testeando par {}: {}:{} -> {}:{}",
                i, pair.local.address, pair.local.port, pair.remote.address, pair.remote.port
            );

            match self.perform_connectivity_check(pair) {
                Ok(true) => {
                    println!("[ICE] Par {} funciona!", i);

                    {
                        let mut pairs_lock = self
                            .candidate_pairs
                            .lock()
                            .map_err(|e| Error::CriticalIO(format!("Lock poisoned: {}", e)))?;
                        if let Some(p) = pairs_lock.get_mut(i) {
                            p.state = CheckState::Succeeded;
                        }
                    }

                    {
                        let mut selected = self
                            .selected_pair
                            .lock()
                            .map_err(|e| Error::CriticalIO(format!("Lock poisoned: {}", e)))?;
                        if selected.is_none() {
                            *selected = Some(pair.clone());
                            let mut state = self
                                .state
                                .lock()
                                .map_err(|e| Error::CriticalIO(format!("Lock poisoned: {}", e)))?;
                            *state = IceState::Connected;
                            println!(
                                "[ICE] Par seleccionado: {}:{} <-> {}:{}",
                                pair.local.address,
                                pair.local.port,
                                pair.remote.address,
                                pair.remote.port
                            );
                            return Ok(());
                        }
                    }
                }
                Ok(false) => {
                    println!("[ICE] Par {} falló", i);
                    let mut pairs_lock = self
                        .candidate_pairs
                        .lock()
                        .map_err(|e| Error::CriticalIO(format!("Lock poisoned: {}", e)))?;
                    if let Some(p) = pairs_lock.get_mut(i) {
                        p.state = CheckState::Failed;
                    }
                }
                Err(e) => {
                    eprintln!("[ICE] Error en par {}: {}", i, e);
                    let mut pairs_lock = self
                        .candidate_pairs
                        .lock()
                        .map_err(|e2| Error::CriticalIO(format!("Lock poisoned: {}", e2)))?;
                    if let Some(p) = pairs_lock.get_mut(i) {
                        p.state = CheckState::Failed;
                    }
                }
            }
        }

        let mut state = self
            .state
            .lock()
            .map_err(|e| Error::CriticalIO(format!("Lock poisoned: {}", e)))?;
        *state = IceState::Failed;
        Err(Error::ConnectionFailed(
            "Todos los pares de candidatos fallaron".to_string(),
        ))
    }

    fn perform_connectivity_check(&self, pair: &CandidatePair) -> Result<bool, Error> {
        let remote_addr = SocketAddr::new(pair.remote.address, pair.remote.port);

        let binding_request = self.create_binding_request()?;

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
                Ok((size, addr)) => {
                    if addr == remote_addr && self.is_valid_binding_response(&buf[..size]) {
                        return Ok(true);
                    }
                }
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    continue;
                }
                Err(e) => {
                    return Err(Error::CriticalIO(format!("Error recibiendo: {}", e)));
                }
            }
        }
    }

    fn create_binding_request(&self) -> Result<Vec<u8>, Error> {
        let mut msg = Vec::new();

        msg.extend_from_slice(&[0x00, 0x01]);
        msg.extend_from_slice(&[0x00, 0x00]);
        msg.extend_from_slice(&[0x21, 0x12, 0xA4, 0x42]);

        let transaction_id = rand::generate_random_bytes::<12>();
        msg.extend_from_slice(&transaction_id);

        Ok(msg)
    }

    fn is_valid_binding_response(&self, data: &[u8]) -> bool {
        if data.len() < 20 {
            return false;
        }

        data[0] == 0x01 && data[1] == 0x01
    }

    pub fn get_selected_socket(&self) -> Result<Arc<UdpSocket>, Error> {
        let pair = self
            .selected_pair
            .lock()
            .map_err(|e| Error::CriticalIO(format!("Lock poisoned: {}", e)))?;

        if pair.is_none() {
            return Err(Error::ConnectionFailed(
                "No hay par de candidatos seleccionado".to_string(),
            ));
        }

        Ok(self.socket.clone())
    }

    pub fn get_remote_addr(&self) -> Result<SocketAddr, Error> {
        let pair = self
            .selected_pair
            .lock()
            .map_err(|e| Error::CriticalIO(format!("Lock poisoned: {}", e)))?;

        match pair.as_ref() {
            Some(p) => Ok(SocketAddr::new(p.remote.address, p.remote.port)),
            None => Err(Error::ConnectionFailed(
                "No hay par de candidatos seleccionado".to_string(),
            )),
        }
    }
}

mod rand {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    pub fn generate_random_bytes<const N: usize>() -> [u8; N] {
        let mut result = [0u8; N];

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);

        let counter = COUNTER.fetch_add(1, Ordering::SeqCst);
        let ptr_addr = &result as *const _ as usize;

        let mut state = nanos
            .wrapping_add(counter as u128)
            .wrapping_add(ptr_addr as u128);

        for (i, item) in result.iter_mut().enumerate().take(N) {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            *item = (state >> (i % 16 * 8)) as u8;
        }

        result
    }
}
