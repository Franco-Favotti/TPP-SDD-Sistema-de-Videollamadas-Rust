use native_tls::{Identity, TlsAcceptor};
use std::fs::File;
use std::io::Read;

/// Crea un TlsAcceptor a partir de los archivos de certificado y clave privada
///
/// # Argumentos
/// * `cert_path` - Ruta al archivo del certificado (.pem)
/// * `key_path` - Ruta al archivo de la clave privada (.pem)
///
/// # Errores
/// Retorna error si:
/// - Los archivos no existen o no se pueden leer
/// - El formato de certificado/clave es inválido
/// - No se puede crear el TlsAcceptor
pub fn create_tls_acceptor(
    cert_path: &str,
    key_path: &str,
) -> Result<TlsAcceptor, Box<dyn std::error::Error>> {
    println!("[TLS] Cargando certificado desde: {}", cert_path);
    println!("[TLS] Cargando clave privada desde: {}", key_path);

    // Leer el archivo del certificado
    let mut cert_file = File::open(cert_path)?;
    let mut cert_bytes = Vec::new();
    cert_file.read_to_end(&mut cert_bytes)?;

    // Leer el archivo de la clave privada
    let mut key_file = File::open(key_path)?;
    let mut key_bytes = Vec::new();
    key_file.read_to_end(&mut key_bytes)?;

    // Crear la identidad combinando certificado y clave
    let identity = Identity::from_pkcs8(&cert_bytes, &key_bytes)?;

    // Crear y configurar el TlsAcceptor
    let acceptor = TlsAcceptor::new(identity)?;

    println!("[TLS] Configuración TLS cargada exitosamente");
    Ok(acceptor)
}
