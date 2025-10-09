use room_rtc::client::Connection;
use room_rtc::errors::Error;
use std::env;

fn main() {
    if let Err(e) = run() {
        eprintln!("Error: {}", e);
    }
}

fn run() -> Result<(), Error> {
    let args: Vec<String> = env::args().collect();

    if args.len() != 4 {
        return Err(Error::InvalidMode(
            "Uso: cargo run -- <mode> <sdp_local> <sdp_remoto>\nModos: listen | connect"
                .to_string(),
        ));
    }

    let mode = &args[1];
    let sdp_local_path = &args[2];
    let sdp_remoto_path = &args[3];

    let conexion = Connection::new(sdp_local_path, sdp_remoto_path)?;

    match mode.as_str() {
        "listen" => conexion.listen()?,
        "connect" => conexion.connect()?,
        _ => {
            return Err(Error::InvalidMode(format!(
                "'{}'. Usa 'listen' o 'connect'",
                mode
            )));
        }
    };

    Ok(())
}
