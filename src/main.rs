use std::env;

use room_rtc::client::Connection;

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() != 4 {
        println!("<listen> <sdp_local> <sdp_remoto>");
        println!("<connect> <sdp_local> <sdp_remoto>");
        return;
    }
    let mode = &args[1];
    let sdp_local_path = &args[2];
    let sdp_remoto_path = &args[3];

    let conexion = Connection::new(sdp_local_path, sdp_remoto_path);

    let res = match mode.as_str() {
        "listen" => conexion.listen(),
        "connect" => conexion.connect(),
        _ => Ok(()),
    };

    if let Err(e) = res {
        eprintln!("Error: {}", e);
    }
}
