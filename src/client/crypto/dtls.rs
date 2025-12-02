use sha2::{Digest, Sha256};
use webrtc_dtls::crypto::Certificate;

#[derive(Clone, Debug)]
pub struct DtlsCertificateWrapper {
    pub cert: Certificate,
    pub fingerprint: String,
}

impl DtlsCertificateWrapper {
    pub fn generate() -> Self {
        // Genera par de claves + certificado X.509 auto-firmado
        let cert = Certificate::generate_self_signed(vec!["bogosoft".into()])
            .expect("FALLO CRÍTICO: No se pudo generar certificado DTLS");

        // Obtener certificado en DER
        let der = &cert.certificate[0].as_ref();
        let mut hasher = Sha256::new();
        hasher.update(der);
        let hash = hasher.finalize();
        let fingerprint = hash
            .iter()
            .map(|b| format!("{:02X}", b))
            .collect::<Vec<_>>()
            .join(":");

        Self { cert, fingerprint }
    }
}
