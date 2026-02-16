use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;

const CREDENTIALS_FILE: &str = "credentials.csv";

/// Genera el hash SHA-256 de una contraseña
fn hash_password(password: &str) -> String {
    format!("{:x}", Sha256::digest(password.as_bytes()))
}

/// Guarda un nuevo usuario en el CSV
pub fn save_credentials(username: &str, password: &str) -> Result<(), String> {
    // Sanitización: rechazar caracteres que corrompen el CSV
    if username.contains(',') || username.contains('\n') || username.contains('\r') {
        return Err(
            "El nombre de usuario no puede contener comas ni saltos de línea".to_string(),
        );
    }
    if password.contains('\n') || password.contains('\r') {
        return Err("La contraseña no puede contener saltos de línea".to_string());
    }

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

    let hashed = hash_password(password);
    writeln!(file, "{},{}", username, hashed)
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

    let hashed = hash_password(password);

    if let Ok(file) = File::open(CREDENTIALS_FILE) {
        let reader = BufReader::new(file);
        for line_content in reader.lines().skip(1).flatten() {
            let parts: Vec<&str> = line_content.split(',').collect();
            if parts.len() >= 2 && parts[0] == username && parts[1] == hashed {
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
