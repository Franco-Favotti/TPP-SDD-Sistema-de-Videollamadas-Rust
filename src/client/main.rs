use std::{
    io::{self, BufRead, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use crate::{
    client::sdp::{Sdp, parse_sdp},
    errors::Error,
};

pub struct Connection {
    sdp_local: Sdp,
    sdp_remoto: Sdp,
}

impl Connection {
    pub fn new(path_sdp_local: &str, path_sdp_remoto: &str) -> Result<Self, Error> {
        let sdp_local = parse_sdp(path_sdp_local)?;
        let sdp_remoto = parse_sdp(path_sdp_remoto)?;

        Ok(Connection {
            sdp_local,
            sdp_remoto,
        })
    }

    fn handle_client(&self, mut stream: TcpStream) -> Result<(), Error> {
        let local_addr = stream
            .local_addr()
            .map_err(|e| Error::CriticalIO(format!("No se pudo obtener direccion local: {}", e)))?;

        let peer_addr = stream.peer_addr().map_err(|e| {
            Error::CriticalIO(format!("No se pudo obtener direccion del peer: {}", e))
        })?;

        println!("Conexion establecida");
        println!("Local: {}", local_addr);
        println!("Peer: {}", peer_addr);
        println!("Local ICE ufrag: {}", self.sdp_local.ice_ufrag);
        println!("Remote ICE ufrag: {}", self.sdp_remoto.ice_ufrag);

        let peer_closed = Arc::new(AtomicBool::new(false));
        let peer_closed_clone = peer_closed.clone();

        let mut read_stream = stream
            .try_clone()
            .map_err(|e| Error::CriticalIO(format!("No se pudo clonar stream: {}", e)))?;

        thread::spawn(move || {
            let mut buffer = [0; 1024];
            loop {
                match read_stream.read(&mut buffer) {
                    Ok(0) => {
                        println!("\n[Sistema] Conexion cerrada por el peer");
                        peer_closed_clone.store(true, Ordering::SeqCst);
                        break;
                    }
                    Ok(n) => {
                        let msg = String::from_utf8_lossy(&buffer[..n]);
                        print!("\r[Peer] {}", msg.trim_end());
                        print!("\n> ");
                        let _ = io::stdout().flush();
                    }
                    Err(e) => {
                        eprintln!("\n[Advertencia] Error leyendo del peer: {}", e);
                        print!("> ");
                        let _ = io::stdout().flush();
                    }
                }
            }
        });

        let stdin = io::stdin();
        print!("> ");
        let _ = io::stdout().flush();

        for line in stdin.lock().lines() {
            if peer_closed.load(Ordering::SeqCst) {
                break;
            }

            let l = match line {
                Ok(l) => l,
                Err(e) => {
                    eprintln!("[Advertencia] Error leyendo entrada: {}", e);
                    print!("> ");
                    let _ = io::stdout().flush();
                    continue;
                }
            };

            if l.trim().is_empty() {
                break;
            }

            if let Err(e) = stream.write_all(l.as_bytes()) {
                eprintln!("[Advertencia] Error enviando mensaje: {}", e);

                if let Err(e2) = stream.write_all(l.as_bytes()) {
                    eprintln!("[Error] No se pudo enviar mensaje: {}", e2);
                }
            }

            let _ = stream.write_all(b"\n");
            let _ = stream.flush();

            print!("> ");
            let _ = io::stdout().flush();
        }

        Ok(())
    }

    pub fn listen(&self) -> Result<(), Error> {
        let local_addr = self
            .sdp_local
            .get_candidate_addr()
            .ok_or(Error::NoLocalCandidate)?;

        println!("Modo: LISTEN");
        println!("Escuchando en: {}", local_addr);
        println!("Session: {}", self.sdp_local.session_name);
        println!("Local ICE ufrag: {}", self.sdp_local.ice_ufrag);
        println!("Esperando conexion del peer...");
        println!("Remote ICE ufrag: {}", self.sdp_remoto.ice_ufrag);

        let listener = TcpListener::bind(local_addr)
            .map_err(|e| Error::BindFailed(format!("{} - {}", local_addr, e)))?;

        let (stream, addr) = listener
            .accept()
            .map_err(|e| Error::ConnectionFailed(format!("Error aceptando conexion: {}", e)))?;

        println!("Conexion entrante desde: {}", addr);

        self.handle_client(stream)
    }

    pub fn connect(&self) -> Result<(), Error> {
        let remote_addr = self
            .sdp_remoto
            .get_candidate_addr()
            .ok_or(Error::NoRemoteCandidate)?;

        println!("Modo: CONNECT");
        println!("Conectando a: {}", remote_addr);
        println!("Local session: {}", self.sdp_local.session_name);
        println!("Remote session: {}", self.sdp_remoto.session_name);
        println!("Local ICE ufrag: {}", self.sdp_local.ice_ufrag);
        println!("Remote ICE ufrag: {}", self.sdp_remoto.ice_ufrag);

        let stream = TcpStream::connect(remote_addr)
            .map_err(|e| Error::ConnectionFailed(format!("{} - {}", remote_addr, e)))?;

        println!("Conectado");

        self.handle_client(stream)
    }
}
