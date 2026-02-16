use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use std::collections::HashMap;

use crate::logger::Logger;

// =========================================================
// ===================== STREAM STATE ======================
// =========================================================

#[derive(Debug, Clone)]
struct SrtpStream {
    roc: u32,
    max_seq: u16,
    initialized: bool,
}

impl SrtpStream {
    fn new() -> Self {
        Self {
            roc: 0,
            max_seq: 0,
            initialized: false,
        }
    }

    fn roc_candidates(&self) -> [u32; 3] {
        if !self.initialized {
            return [self.roc, self.roc, self.roc];
        }

        [
            self.roc,
            self.roc.wrapping_sub(1),
            self.roc.wrapping_add(1),
        ]
    }

    /// Actualiza estado SOLO después de autenticar correctamente
    fn commit(&mut self, seq: u16, roc_used: u32) {
        if !self.initialized {
            self.initialized = true;
            self.roc = roc_used;
            self.max_seq = seq;
            return;
        }

        if roc_used > self.roc {
            self.roc = roc_used;
        }

        if seq > self.max_seq {
            self.max_seq = seq;
        }
    }
}

// =========================================================
// ===================== SRTP CONTEXT ======================
// =========================================================

#[derive(Clone)]
pub struct SrtpContext {
    cipher: Aes256Gcm,
    salt_key: [u8; 12],
    streams: HashMap<u32, SrtpStream>,
    logger: Logger,
}

impl std::fmt::Debug for SrtpContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SrtpContext")
            .field("streams", &self.streams.len())
            .finish()
    }
}

impl SrtpContext {
    pub fn new(master_key: Vec<u8>, master_salt: Vec<u8>, logger: Logger) -> Result<Self, String> {
        let cipher =
            Aes256Gcm::new_from_slice(&master_key)
                .map_err(|e| format!("SRTP key inválida: {}", e))?;

        let mut salt_key = [0u8; 12];
        if master_salt.len() < 12 {
            return Err(format!("SRTP salt demasiado corta: {} bytes (mínimo 12)", master_salt.len()));
        }
        salt_key.copy_from_slice(&master_salt[..12]);

        logger.info("[SRTP] Contexto SRTP creado".to_string());

        Ok(Self {
            cipher,
            salt_key,
            streams: HashMap::new(),
            logger,
        })
    }

    // =====================================================
    // ======================= RTP =========================
    // =====================================================

    pub fn protect_rtp(
        &mut self,
        payload: &mut Vec<u8>,
        header: &[u8],
    ) -> Result<(), String> {
        let seq = u16::from_be_bytes([header[2], header[3]]);
        let ssrc = u32::from_be_bytes([
            header[8], header[9], header[10], header[11],
        ]);

        let roc = {
            let stream = self
                .streams
                .entry(ssrc)
                .or_insert_with(SrtpStream::new);
            stream.roc
        };
        let index = ((roc as u64) << 16) | seq as u64;

        let nonce = self.compute_nonce(ssrc, index);

        let stream = self
            .streams
            .get_mut(&ssrc)
            .unwrap();

        let ciphertext = self
            .cipher
            .encrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: payload.as_slice(),
                    aad: header,
                },
            )
            .map_err(|e| format!("SRTP encrypt error: {:?}", e))?;

        stream.commit(seq, roc);

        *payload = ciphertext;
        Ok(())
    }

    pub fn unprotect_rtp(
        &mut self,
        payload: &mut Vec<u8>,
        header: &[u8],
    ) -> Result<(), String> {
        let seq = u16::from_be_bytes([header[2], header[3]]);
        let ssrc = u32::from_be_bytes([
            header[8], header[9], header[10], header[11],
        ]);

        let roc_candidates = {
            let stream = self
                .streams
                .entry(ssrc)
                .or_insert_with(SrtpStream::new);
            stream.roc_candidates()
        };

        for roc in roc_candidates {
            let index = ((roc as u64) << 16) | seq as u64;
            let nonce = self.compute_nonce(ssrc, index);

            let result = self.cipher.decrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: payload.as_slice(),
                    aad: header,
                },
            );

            if let Ok(plaintext) = result {
                self.streams
                    .get_mut(&ssrc)
                    .unwrap()
                    .commit(seq, roc);
                *payload = plaintext;
                return Ok(());
            }
        }

        let stream = self.streams.get(&ssrc).unwrap();
        self.logger.error("━━━━━━━━━━━━━━━━━━━━━━━━━━━━".to_string());
        self.logger.error("[SRTP] AUTH FAIL (RTP)".to_string());
        self.logger.error(format!(
            "SSRC={} Seq={} ROC={} max_seq={}",
            ssrc, seq, stream.roc, stream.max_seq
        ));
        self.logger.error("━━━━━━━━━━━━━━━━━━━━━━━━━━━━".to_string());

        Err("SRTP auth failed".to_string())
    }

    // =====================================================
    // ===================== HELPERS =======================
    // =====================================================

    fn compute_nonce(&self, ssrc: u32, index: u64) -> [u8; 12] {
        let mut nonce = self.salt_key;

        let ssrc_bytes = ssrc.to_be_bytes();
        nonce[2] ^= ssrc_bytes[0];
        nonce[3] ^= ssrc_bytes[1];
        nonce[4] ^= ssrc_bytes[2];
        nonce[5] ^= ssrc_bytes[3];

        let index_bytes = index.to_be_bytes();
        nonce[6] ^= index_bytes[2];
        nonce[7] ^= index_bytes[3];
        nonce[8] ^= index_bytes[4];
        nonce[9] ^= index_bytes[5];
        nonce[10] ^= index_bytes[6];
        nonce[11] ^= index_bytes[7];

        nonce
    }
}
