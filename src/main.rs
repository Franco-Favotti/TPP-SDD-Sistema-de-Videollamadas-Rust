use room_rtc::client::connection::Connection;
use room_rtc::errors::Error;
use std::env;

fn main() {
    if let Err(e) = run() {
        eprintln!("Error: {}", e);
    }
}

fn run() -> Result<(), Error> {
    let args: Vec<String> = env::args().collect();

    if args.len() != 1 {
        return Err(Error::InvalidMode(
            "Ingresa sin enviar parametros.".to_string(),
        ));
    }

    println!("=== WebRTC - Bogosoft ===\n");
    let conexion = Connection::new_interactive()?;
    conexion.start_interactive()?;
    Ok(())
}
