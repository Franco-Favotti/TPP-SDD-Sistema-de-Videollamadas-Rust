// Este archivo debe ejecutarse por separado para iniciar el servidor

use room_rtc::server::servidor::Server;
use std::io;

fn main() -> io::Result<()> {
    println!("╔════════════════════════════════════════════════════╗");
    println!("║       Bogosoft - Servidor de Señalización         ║");
    println!("╚════════════════════════════════════════════════════╝\n");

    let server_addr = "0.0.0.0:8080";

    println!("Iniciando servidor en {}", server_addr);

    if let Ok(my_local_ip) = local_ip_address::local_ip() {
        println!("IP Local detectada: {:?}:8080", my_local_ip);
        println!("(Usa esta IP para conectar los clientes desde otras PCs)");
    } else {
        println!("No se pudo detectar la IP local automáticamente.");
    }

    println!("Presiona Ctrl+C para detener el servidor\n");

    let server = Server::new(server_addr)?;
    server.start()?;

    Ok(())
}
