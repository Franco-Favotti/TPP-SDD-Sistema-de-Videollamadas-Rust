use crate::{client::server_client::ServerClient, logger::Logger};
use crate::server::protocol::ServerMessage;
use std::sync::{
    mpsc::{channel, Receiver, Sender},
    Arc, Mutex,
};
use std::thread;

pub fn spawn_server_listener(
    server_client: Arc<Mutex<Option<ServerClient>>>,
    logger: Logger,
) -> Receiver<ServerMessage> {
    let (tx, rx) = channel();

    thread::spawn(move || {
        logger.info("[Listener] Thread iniciado".to_string());

        {
            let mut client_guard = match server_client.lock() {
                Ok(guard) => guard,
                Err(_) => {
                    logger.error("[Listener] Error obteniendo lock inicial".to_string());
                    return;
                }
            };

            if let Some(ref mut client) = *client_guard {
                if let Err(e) = client.get_user_list() {
                    logger.error(format!("[Listener] Error solicitando lista inicial: {}", e));
                }
            }
        }

        loop {
            let message_result = {
                let mut client_guard = match server_client.lock() {
                    Ok(guard) => guard,
                    Err(_) => {
                        logger.error("[Listener] Error obteniendo lock del cliente".to_string());
                        thread::sleep(std::time::Duration::from_millis(100));
                        continue;
                    }
                };

                if let Some(ref mut client) = *client_guard {
                    client.try_receive_message()
                } else {
                    break;
                }
            };

            match message_result {
                Ok(Some(message)) => {
                    if tx.send(message).is_err() {
                        logger.info("[Listener] Receiver cerrado, finalizando thread".to_string());
                        break;
                    }
                }
                Ok(None) => {
                    thread::sleep(std::time::Duration::from_millis(50));
                }
                Err(e) => {
                    logger.error(format!("[Listener] Error recibiendo mensaje: {}", e));
                    thread::sleep(std::time::Duration::from_millis(100));
                }
            }
        }

        logger.info("[Listener] Thread finalizado".to_string());
    });

    rx
}