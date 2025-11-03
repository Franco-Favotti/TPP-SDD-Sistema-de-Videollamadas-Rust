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

#[derive(Debug, Clone)]
pub struct IceAgent {
    pub state: Arc<Mutex<IceState>>,
    pub local_sdp: Sdp,
    pub remote_sdp: Sdp,
    pub candidate_pairs: Arc<Mutex<Vec<CandidatePair>>>,
    pub selected_pair: Arc<Mutex<Option<CandidatePair>>>,
    pub socket: Arc<UdpSocket>,
    pub controlling: bool,
    // NUEVO: Canal para recibir respuestas STUN del hilo receptor
    pub stun_response_rx: Arc<Mutex<Option<std::sync::mpsc::Receiver<Vec<u8>>>>>,
}

impl IceAgent {
    pub fn new_with_socket(
        local_sdp: Sdp,
        remote_sdp: Sdp,
        controlling: bool,
        socket: Arc<UdpSocket>,
    ) -> Result<Self, Error> {
        let _local_addr = local_sdp
            .get_candidate_addr()
            .ok_or(Error::NoLocalCandidate)?;

        let actual_local = socket.local_addr().map_err(|e| {
            Error::BindFailed(format!("cannot get local addr: {}", e))
        })?;
        println!("[ICE] Socket existente en: {}", actual_local);

        Ok(Self {
            state: Arc::new(Mutex::new(IceState::New)),
            local_sdp,
            remote_sdp,
            candidate_pairs: Arc::new(Mutex::new(Vec::new())),
            selected_pair: Arc::new(Mutex::new(None)),
            socket,
            controlling,
            stun_response_rx: Arc::new(Mutex::new(None)),
        })
    }

    // NUEVO: Método para configurar el canal de respuestas STUN
    pub fn set_stun_response_channel(&self, rx: std::sync::mpsc::Receiver<Vec<u8>>) {
        *self.stun_response_rx.lock().unwrap() = Some(rx);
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

        println!("[ICE] Enviando STUN binding request a {}", remote_addr);
        let n = self
            .socket
            .send_to(&binding_request, remote_addr)
            .map_err(|e| Error::CriticalIO(format!("Error enviando STUN request: {}", e)))?;
        println!("[ICE] Enviado {} bytes a {}", n, remote_addr);

        // CAMBIO CRÍTICO: Usar el canal en lugar de recv_from directo
        let rx_guard = self.stun_response_rx.lock().unwrap();
        let rx = rx_guard.as_ref().ok_or_else(|| {
            Error::ConnectionFailed("Canal STUN no configurado".to_string())
        })?;

        let start = Instant::now();
        let max_wait = Duration::from_secs(3);

        loop {
            if start.elapsed() >= max_wait {
                println!("[ICE] Timeout esperando respuesta STUN");
                return Ok(false);
            }

            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(data) => {
                    if stun::is_valid_binding_response(&data) {
                        println!("[ICE] Respuesta STUN válida recibida");
                        return Ok(true);
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    continue;
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(Error::ConnectionFailed(
                        "Canal STUN desconectado".to_string(),
                    ));
                }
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

/*
#[cfg(test)]
mod ice_agent_tests {
    use super::*;
    use crate::client::sdp::Sdp;
    use std::net::IpAddr;

    fn create_test_sdp(username: &str, port: u16) -> Sdp {
        let ip: IpAddr = "127.0.0.1".parse().unwrap();
        Sdp::generate(ip, port, username)
    }

    /// Verifica que el ICE agent se cree correctamente en modo "controlling"
    /// y que el flag `controlling` sea `true`.
    #[test]
    fn test_ice_agent_creation_controlling() {
        let local_sdp = create_test_sdp("a", 5000);
        let remote_sdp = create_test_sdp("b", 6000);

        let result = IceAgent::new(local_sdp, remote_sdp, true);
        assert!(result.is_ok());

        let agent = result.unwrap();
        assert!(agent.controlling);
    }

    /// Verifica que el ICE agent se cree correctamente en modo "controlled"
    /// y que el flag `controlling` sea `false`.
    #[test]
    fn test_ice_agent_creation_controlled() {
        let local_sdp = create_test_sdp("a", 5000);
        let remote_sdp = create_test_sdp("b", 6000);

        let result = IceAgent::new(local_sdp, remote_sdp, false);
        assert!(result.is_ok());

        let agent = result.unwrap();
        assert!(!agent.controlling);
    }

    ///Comprueba que el estado inicial del ICE agent recién creado sea `IceState::New`.
    #[test]
    fn test_ice_agent_initial_state() {
        let local_sdp = create_test_sdp("a", 5000);
        let remote_sdp = create_test_sdp("b", 6000);

        let agent = IceAgent::new(local_sdp, remote_sdp, true).unwrap();

        let state = agent.state.lock().unwrap();
        assert!(matches!(*state, IceState::New));
    }

    ///Verifica que al generar pares de candidatos, efectivamente se creen
    ///y que la lista de `candidate_pairs` no este vacia.
    #[test]
    fn test_ice_agent_generate_candidate_pairs() {
        let local_sdp = create_test_sdp("a", 5000);
        let remote_sdp = create_test_sdp("b", 6000);

        let agent = IceAgent::new(local_sdp, remote_sdp, true).unwrap();
        let result = agent.generate_candidate_pairs();

        assert!(result.is_ok());
        let pairs = agent.candidate_pairs.lock().unwrap();
        assert!(!pairs.is_empty());
    }

    ///Comprueba que los pares generados tengan prioridades válidas (mayores a 0).
    #[test]
    fn test_ice_agent_pair_priority_calculation() {
        let local_sdp = create_test_sdp("a", 5000);
        let remote_sdp = create_test_sdp("b", 6000);

        let agent = IceAgent::new(local_sdp, remote_sdp, true).unwrap();
        agent.generate_candidate_pairs().unwrap();

        let pairs = agent.candidate_pairs.lock().unwrap();
        assert!(!pairs.is_empty());
        assert!(pairs[0].priority > 0);
    }

    ///Verifica que los pares de candidatos se ordenen de forma descendente
    ///según su prioridad (el más alto primero).
    #[test]
    fn test_ice_agent_pairs_sorted_by_priority() {
        let local_sdp = create_test_sdp("a", 5000);
        let remote_sdp = create_test_sdp("b", 6000);

        let agent = IceAgent::new(local_sdp, remote_sdp, true).unwrap();
        agent.generate_candidate_pairs().unwrap();

        let pairs = agent.candidate_pairs.lock().unwrap();
        if pairs.len() > 1 {
            for i in 0..pairs.len() - 1 {
                assert!(pairs[i].priority >= pairs[i + 1].priority);
            }
        }
    }

    ///Comprueba que si no hay candidatos locales, la creación del agente falle.
    #[test]
    fn test_ice_agent_no_local_candidate() {
        let mut local_sdp = create_test_sdp("a", 5000);
        local_sdp.candidates.clear();
        let remote_sdp = create_test_sdp("b", 6000);

        let result = IceAgent::new(local_sdp, remote_sdp, true);
        assert!(result.is_err());
    }

    ///Verifica que si no se ha seleccionado ningun par valido,
    ///la obtencion del socket seleccionado falle con error.
    #[test]
    fn test_ice_agent_get_selected_socket_no_pair() {
        let local_sdp = create_test_sdp("a", 5000);
        let remote_sdp = create_test_sdp("b", 6000);

        let agent = IceAgent::new(local_sdp, remote_sdp, true).unwrap();
        let result = agent.get_selected_socket();

        assert!(result.is_err());
    }

    ///Verifica que si no hay un par seleccionado,
    ///obtener la direccion remota falle con error.
    #[test]
    fn test_ice_agent_get_remote_addr_no_pair() {
        let local_sdp = create_test_sdp("a", 5000);
        let remote_sdp = create_test_sdp("b", 6000);

        let agent = IceAgent::new(local_sdp, remote_sdp, true).unwrap();
        let result = agent.get_remote_addr();

        assert!(result.is_err());
    }

    ///Comprueba que el socket del agent se cree correctamente incluso cuando
    ///se usa el puerto 0 (para asignar un puerto disponible automaticamente).
    #[test]
    fn test_ice_agent_socket_creation() {
        let local_sdp = create_test_sdp("a", 0); // Port 0 = cualquier puerto disponible
        let remote_sdp = create_test_sdp("b", 6000);

        let result = IceAgent::new(local_sdp, remote_sdp, true);
        assert!(result.is_ok());
    }

    ///Verifica que al tener multiples candidatos locales,
    ///se generen todos los pares posibles (locales × remotos).
    #[test]
    fn test_ice_agent_multiple_local_candidates() {
        let mut local_sdp = create_test_sdp("a", 5000);
        local_sdp.candidates.push(IceCandidate {
            foundation: "2".to_string(),
            component_id: 1,
            transport: "UDP".to_string(),
            priority: 2130706430,
            address: "127.0.0.1".parse().unwrap(),
            port: 5001,
            typ: "host".to_string(),
        });
        let remote_sdp = create_test_sdp("b", 6000);

        let agent = IceAgent::new(local_sdp, remote_sdp, true).unwrap();
        agent.generate_candidate_pairs().unwrap();

        let pairs = agent.candidate_pairs.lock().unwrap();
        assert_eq!(pairs.len(), 2); 
    }

    ///Verifica que el estado del ICE agent pueda cambiar correctamente
    ///(de `New` a `Checking`)
    #[test]
    fn test_ice_agent_state_transitions() {
        let local_sdp = create_test_sdp("a", 5000);
        let remote_sdp = create_test_sdp("b", 6000);

        let agent = IceAgent::new(local_sdp, remote_sdp, true).unwrap();

        //Estado inicial
        {
            let state = agent.state.lock().unwrap();
            assert!(matches!(*state, IceState::New));
        }

        //Se simula el cambio de estado
        {
            *agent.state.lock().unwrap() = IceState::Checking;
            let state = agent.state.lock().unwrap();
            assert!(matches!(*state, IceState::Checking));
        }
    }
}
    */