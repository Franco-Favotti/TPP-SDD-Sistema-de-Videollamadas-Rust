use std::fs::{File, OpenOptions};
use std::io::{BufReader, BufRead, Write};
use std::path::Path;

const CREDENTIALS_FILE: &str = "credentials.csv";

/// Guarda un nuevo usuario en el CSV
pub fn save_credentials(username: &str, password: &str) -> Result<(), String> {
    let file_exists = Path::new(CREDENTIALS_FILE).exists();
    
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(CREDENTIALS_FILE)
        .map_err(|e| format!("Error al abrir archivo: {}", e))?;

    if !file_exists {
        writeln!(file, "username,password")
            .map_err(|e| format!("Error escribiendo encabezado: {}", e))?;
    }

    writeln!(file, "{},{}", username, password)
        .map_err(|e| format!("Error guardando credenciales: {}", e))?;

    Ok(())
}

/// Verifica si un usuario ya existe
pub fn check_credentials_exist(username: &str) -> bool {
    if !Path::new(CREDENTIALS_FILE).exists() {
        return false;
    }

    if let Ok(file) = File::open(CREDENTIALS_FILE) {
        let reader = BufReader::new(file);
        for line_content in reader.lines().skip(1).flatten() {
            let parts: Vec<&str> = line_content.split(',').collect();
            if !parts.is_empty() && parts[0] == username {
                return true;
            }
        }
    }
    false
}

/// Valida usuario y contraseña para el login
pub fn validate_credentials(username: &str, password: &str) -> bool {
    if !Path::new(CREDENTIALS_FILE).exists() {
        return false;
    }

    if let Ok(file) = File::open(CREDENTIALS_FILE) {
        let reader = BufReader::new(file);
        for line_content in reader.lines().skip(1).flatten() {
            let parts: Vec<&str> = line_content.split(',').collect();
            if parts.len() >= 2 && parts[0] == username && parts[1] == password {
                return true;
            }
        }
    }
    false
}

/// Devuelve una lista de TODOS los nombres de usuario registrados
pub fn get_all_usernames() -> Vec<String> {
    let mut users = Vec::new();
    
    if !Path::new(CREDENTIALS_FILE).exists() {
        return users;
    }

    if let Ok(file) = File::open(CREDENTIALS_FILE) {
        let reader = BufReader::new(file);
        // CORRECCIÓN: Simplificación del bucle
        for line_content in reader.lines().skip(1).flatten() {
            let parts: Vec<&str> = line_content.split(',').collect();
            if !parts.is_empty() {
                let u = parts[0].trim();
                if !u.is_empty() {
                    users.push(u.to_string());
                }
            }
        }
    }
    users
}