// Este archivo debe ejecutarse por separado para iniciar el servidor

use std::io;
use room_rtc::server::servidor::Server;

fn main() -> io::Result<()> {
    println!("╔════════════════════════════════════════════════════╗");
    println!("║       Bogosoft - Servidor de Señalización         ║");
    println!("╚════════════════════════════════════════════════════╝\n");

    let server_addr = "127.0.0.1:8080";
    
    println!("Iniciando servidor en {}", server_addr);
    println!("Presiona Ctrl+C para detener el servidor\n");
    
    let server = Server::new(server_addr)?;
    server.start()?;
    
    Ok(())
}