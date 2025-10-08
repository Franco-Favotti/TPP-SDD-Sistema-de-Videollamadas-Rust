// la idea seria entonces, que nuestro cliente pueda estar escuchadno en un socket, y ademas se conecte a otro socket

// Ahi entonces deberiamos mandar los sdps (por ahora hardcodeado en cada uno) o un txt?
// tipo clienteA sdpa.txt sdpb.txt \\ clienteB sdpb.txt sdpa.txt (algo asi para simular el remoto y local)

// Una vez que ambos tienen los sdp locales y remotos se realiza el ICE, buscar candidatos para la conexion, en nuestro caso ambas ips locales y puertos de cada uno
// Ya tenemos ambas ip locales por el Sdp, una vez esto se crean los sockets y empieza.

// Ahora que ambos tienen sus sdps locales y remotos se crea la conexion de manera tal que
// por ej: el clienteA escucha en su puerto y se intenta conectar al puerto del clienteB. El clienteB hace lo mismo pero la reves

// Tambien tenemos que simular que uno esta conectado "desde antes" quien seria el host de la videollamada.

use std::{
    io::{self, BufRead, Read, Write},
    net::{TcpListener, TcpStream},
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
    pub fn new(path_sdp_local: &String, path_sdp_remoto: &String) -> Self {
        Connection {
            sdp_local: parse_sdp(path_sdp_local),
            sdp_remoto: parse_sdp(path_sdp_remoto),
        }
    }

    fn handle_client(&self, mut stream: TcpStream) -> Result<(), Error> {
        let local_addr = stream.local_addr()?;
        let peer_addr = stream.peer_addr()?;
        println!(
            "Conexión establecida: local={} peer={}",
            local_addr, peer_addr
        );

        // el thread que se encarga de leer
        let mut read_stream = stream.try_clone()?;
        thread::spawn(move || {
            loop {
                let mut buffer = [0; 1024];
                match read_stream.read(&mut buffer) {
                    Ok(0) => {
                        println!("cerrando lectura");
                        break;
                    }
                    Ok(n) => {
                        let msg = String::from_utf8_lossy(&buffer[..n]);
                        println!("[recibido] {}", msg);
                    }
                    Err(e) => {
                        eprintln!("Error leyendo: {}", e);
                        break;
                    }
                }
            }
        });

        // mandamos msgs
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            let l = line?;
            if l.trim().is_empty() {
                println!("Línea vacía detectada, cerrando conexión...");
                break;
            }
            if let Err(e) = stream.write_all(l.as_bytes()) {
                eprintln!("Error escribiendo: {}", e);
                break;
            }
            stream.write_all(b"\n")?;
            stream.flush()?;
        }

        println!("Cerrando conexión...");
        Ok(())
    }

    pub fn listen(&self) -> Result<(), Error> {
        let local_addr = &self.sdp_local.candidato;
        let listener = TcpListener::bind(local_addr)?;
        println!("Escuchando en {}", local_addr);

        let (stream, addr) = listener.accept()?;

        println!("Conexión entrante desde {}", addr);

        self.handle_client(stream)
    }

    pub fn connect(&self) -> Result<(), Error> {
        let remote_addr = &self.sdp_remoto.candidato;
        let stream = TcpStream::connect(remote_addr)?;

        self.handle_client(stream)
    }
}
