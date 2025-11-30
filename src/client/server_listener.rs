use crate::client::server_client::ServerClient;
use crate::server::protocol::ServerMessage;
use std::sync::{
    mpsc::{channel, Receiver, Sender},
    Arc, Mutex,
};
use std::thread;

// Spawnea un thread que se encarga de escuchar los mensajes del servidor.
pub fn spawn_server_listener(
    server_client: Arc<Mutex<Option<ServerClient>>>,
) -> Receiver<ServerMessage> {
    let (tx, rx) = channel();

    thread::spawn(move || {
        println!("[Listener] Thread iniciado");

        // Solicitamos la lista de usuarios al servidor
        {
            let mut client_guard = match server_client.lock() {
                Ok(guard) => guard,
                Err(_) => {
                    eprintln!("[Listener] Error obteniendo lock inicial");
                    return;
                }
            };

            if let Some(ref mut client) = *client_guard {
                if let Err(e) = client.get_user_list() {
                    eprintln!("[Listener] Error solicitando lista inicial: {}", e);
                }
                // No enviamos el resultado aquí, llegará por el loop de abajo
            }
        }

        loop {
            // Try to get a lock on the client
            let message_result = {
                let mut client_guard = match server_client.lock() {
                    Ok(guard) => guard,
                    Err(_) => {
                        eprintln!("[Listener] Error obteniendo lock del cliente");
                        thread::sleep(std::time::Duration::from_millis(100));
                        continue;
                    }
                };

                if let Some(ref mut client) = *client_guard {
                    // Try to receive a message (non-blocking)
                    client.try_receive_message()
                } else {
                    // Client is None, probably disconnected
                    break;
                }
            };

            match message_result {
                Ok(Some(message)) => {
                    if tx.send(message).is_err() {
                        println!("[Listener] Receiver cerrado, finalizando thread");
                        break;
                    }
                }
                Ok(None) => {
                    thread::sleep(std::time::Duration::from_millis(50));
                }
                Err(e) => {
                    eprintln!("[Listener] Error recibiendo mensaje: {}", e);
                    thread::sleep(std::time::Duration::from_millis(100));
                }
            }
        }

        println!("[Listener] Thread finalizado");
    });

    rx
}
