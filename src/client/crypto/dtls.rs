use dimpl::certificate::generate_self_signed_certificate;
use dimpl::DtlsCertificate;
use sha2::{Digest, Sha256};

#[derive(Clone, Debug)]
pub struct DtlsCertificateWrapper {
    pub cert: DtlsCertificate,
    pub fingerprint: String,
}

impl DtlsCertificateWrapper {
    pub fn generate() -> Self {
        // Genera par de claves + certificado X.509 auto-firmado usando dimpl
        let cert = generate_self_signed_certificate()
            .expect("FALLO CRÍTICO: No se pudo generar certificado DTLS");

        // Obtener certificado en DER para fingerprint
        let der = &cert.certificate;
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
