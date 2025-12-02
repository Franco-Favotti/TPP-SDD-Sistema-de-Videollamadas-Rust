use room_rtc::{logger::Logger, server::servidor::Server};
use std::io;

fn main() -> io::Result<()> {
    let logger = Logger::new("server", true)?;

    logger.info("╔════════════════════════════════════════════════════╗".to_string());
    logger.info("║       Bogosoft - Servidor de Señalización         ║".to_string());
    logger.info("╚════════════════════════════════════════════════════╝\n".to_string());

    let server_addr = "0.0.0.0:8080";

    logger.info(format!("Iniciando servidor en {}", server_addr));

    // Detección de IP segura
    match local_ip_address::local_ip() {
        Ok(my_local_ip) => {
            logger.info(format!("IP Local detectada: {:?}:8080", my_local_ip));
            logger.info("(Usa esta IP para conectar los clientes desde otras PCs)".to_string());
        }
        Err(_) => {
            logger.error("No se pudo detectar la IP local automáticamente.".to_string());
        }
    }

    logger.info("Presiona Ctrl+C para detener el servidor\n".to_string());

    let server = Server::new(server_addr, logger.clone())?;
    server.start()?;

    Ok(())
}
