use aes::cipher::{KeyIvInit, StreamCipher};
use hmac::{Hmac, Mac};
use sha1::Sha1;
use std::collections::HashMap;

use crate::logger::Logger;

type Aes128Ctr128BE = ctr::Ctr128BE<aes::Aes128>;
type HmacSha1 = Hmac<Sha1>;

#[derive(Clone)]
#[derive(Debug)]
pub struct SrtpContext {
    pub local_master_key: Vec<u8>,
    pub local_master_salt: Vec<u8>,
    pub remote_master_key: Vec<u8>,
    pub remote_master_salt: Vec<u8>,

    // Claves de sesión derivadas (RFC 3711)
    pub local_cipher_key: Vec<u8>,
    pub local_auth_key: Vec<u8>,
    pub local_salt_key: Vec<u8>,
    pub remote_cipher_key: Vec<u8>,
    pub remote_auth_key: Vec<u8>,
    pub remote_salt_key: Vec<u8>,

    // Contadores de ciclo (Rollover)
    pub local_roc: u32,
    pub local_last_seq: Option<u16>,
    pub remote_rocs: HashMap<u32, u32>, // SSRC -> ROC

    // Protección contra replay (max seq visto)
    pub remote_max_seq: HashMap<u32, u16>,
    
    pub logger: Logger,
}

impl SrtpContext {
    pub fn new(
        local_master_key: Vec<u8>,
        local_master_salt: Vec<u8>,
        remote_master_key: Vec<u8>,
        remote_master_salt: Vec<u8>,
        logger: Logger,
    ) -> Self {
        // Derivar claves de sesión (RFC 3711 Sec 4.3)
        // AES_CM_128_HMAC_SHA1_80: Cipher(16), Auth(20), Salt(14)

        let local_cipher_key = Self::derive_key(&local_master_key, &local_master_salt, 0x00, 0, 16);
        let local_auth_key = Self::derive_key(&local_master_key, &local_master_salt, 0x01, 0, 20);
        let local_salt_key = Self::derive_key(&local_master_key, &local_master_salt, 0x02, 0, 14);

        let remote_cipher_key =
            Self::derive_key(&remote_master_key, &remote_master_salt, 0x00, 0, 16);
        let remote_auth_key =
            Self::derive_key(&remote_master_key, &remote_master_salt, 0x01, 0, 20);
        let remote_salt_key =
            Self::derive_key(&remote_master_key, &remote_master_salt, 0x02, 0, 14);

        logger.info("[SRTP] Contexto inicializado. Claves derivadas correctamente.".to_string());

        Self {
            local_master_key,
            local_master_salt,
            remote_master_key,
            remote_master_salt,
            local_cipher_key,
            local_auth_key,
            local_salt_key,
            remote_cipher_key,
            remote_auth_key,
            remote_salt_key,
            local_roc: 0,
            local_last_seq: None,
            remote_rocs: HashMap::new(),
            remote_max_seq: HashMap::new(),
            logger,
        }
    }

    /// Deriva clave de sesión usando PRF (AES-CTR)
    fn derive_key(
        master_key: &[u8],
        master_salt: &[u8],
        label: u8,
        index_div_kdr: u64,
        key_len: usize,
    ) -> Vec<u8> {
        // key_id = label || index_div_kdr (6 bytes)
        let mut key_id = vec![0u8; 7];
        key_id[0] = label;
        let index_bytes = index_div_kdr.to_be_bytes();
        key_id[1..7].copy_from_slice(&index_bytes[2..8]);

        // Crear IV: key_id XOR master_salt
        let mut iv = [0u8; 16];
        for i in 0..7 {
            iv[i] = key_id[i];
        }
        for i in 0..master_salt.len().min(14) {
            iv[i] ^= master_salt[i];
        }

        // Generar keystream con AES-CTR
        let key = aes::cipher::generic_array::GenericArray::from_slice(master_key);
        let iv_array = aes::cipher::generic_array::GenericArray::from_slice(&iv);

        let mut cipher = Aes128Ctr128BE::new(key, iv_array);
        let mut output = vec![0u8; key_len];
        cipher.apply_keystream(&mut output);

        output
    }

    pub fn protect(&mut self, payload: &mut Vec<u8>, header_bytes: &[u8]) -> Result<(), String> {
        if header_bytes.len() < 12 {
            return Err("Header muy corto".to_string());
        }
        
        let seq = u16::from_be_bytes([header_bytes[2], header_bytes[3]]);
        let ssrc = u32::from_be_bytes([
            header_bytes[8],
            header_bytes[9],
            header_bytes[10],
            header_bytes[11],
        ]);

        // Actualizar ROC local
        if let Some(last_seq) = self.local_last_seq {
            if last_seq > 60000 && seq < 5000 {
                self.local_roc = self.local_roc.wrapping_add(1);
                self.logger.info(format!("[SRTP] Rollover local a {}", self.local_roc));
            }
        }
        self.local_last_seq = Some(seq);

        let index = ((self.local_roc as u64) << 16) | (seq as u64);

        // 1. Encriptar Payload
        let iv = self.compute_iv(&self.local_salt_key, ssrc, index);
        let key = aes::cipher::generic_array::GenericArray::from_slice(&self.local_cipher_key);
        let iv_array = aes::cipher::generic_array::GenericArray::from_slice(&iv);

        let mut cipher = Aes128Ctr128BE::new(key, iv_array);
        cipher.apply_keystream(payload);
        
        // 2. Calcular Auth Tag (HMAC-SHA1)
        let mut mac = HmacSha1::new_from_slice(&self.local_auth_key)
            .map_err(|e| format!("Fallo HMAC init: {}", e))?;

        mac.update(header_bytes);
        mac.update(payload);

        let result = mac.finalize();
        let tag = result.into_bytes();
        // Truncar a 10 bytes (80 bits)
        payload.extend_from_slice(&tag[0..10]);

        Ok(())
    }

    pub fn unprotect(&mut self, payload: &mut Vec<u8>, header_bytes: &[u8]) -> Result<(), String> {
        if payload.len() < 10 {
            return Err("Payload muy corto".to_string());
        }

        // Separar tag
        let tag_start = payload.len() - 10;
        let received_tag = payload[tag_start..].to_vec();
        payload.truncate(tag_start);

        let seq = u16::from_be_bytes([header_bytes[2], header_bytes[3]]);
        let ssrc = u32::from_be_bytes([
            header_bytes[8],
            header_bytes[9],
            header_bytes[10],
            header_bytes[11],
        ]);

        // Estimar ROC
        let roc = self.estimate_roc(ssrc, seq);
        let max_seq = *self.remote_max_seq.get(&ssrc).unwrap_or(&0);
        let index = ((roc as u64) << 16) | (seq as u64);

        // 1. Verificar Auth Tag
        let mut mac = HmacSha1::new_from_slice(&self.remote_auth_key)
            .map_err(|e| format!("Fallo HMAC init: {}", e))?;

        mac.update(header_bytes);
        mac.update(payload);

        let result = mac.finalize();
        let computed_tag = result.into_bytes();

        if received_tag != computed_tag[0..10] {
            self.logger.error("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━".to_string());
            self.logger.error("[SRTP] ERROR DE AUTENTICACIÓN".to_string());
            self.logger.error(format!(
                "[SRTP]   Seq={} SSRC={} ROC={} Index={}",
                seq, ssrc, roc, index
            ));
            self.logger.error(format!("[SRTP]   max_seq={}", max_seq));
            self.logger.error("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━".to_string());
            return Err("Auth tag mismatch".to_string());
        }

        // 2. Desencriptar
        let iv = self.compute_iv(&self.remote_salt_key, ssrc, index);
        let key = aes::cipher::generic_array::GenericArray::from_slice(&self.remote_cipher_key);
        let iv_array = aes::cipher::generic_array::GenericArray::from_slice(&iv);

        let mut cipher = Aes128Ctr128BE::new(key, iv_array);
        cipher.apply_keystream(payload);
        
        self.update_roc(ssrc, seq);

        Ok(())
    }

    fn compute_iv(&self, salt: &[u8], ssrc: u32, index: u64) -> [u8; 16] {
        let mut iv = [0u8; 16];

        // Salt (14 bytes) -> IV
        iv[0..14].copy_from_slice(salt);

        // XOR con SSRC y Index según RFC 3711
        // IV = (Salt * 2^16) XOR (SSRC * 2^64) XOR (Index * 2^16)

        let ssrc_bytes = ssrc.to_be_bytes();
        for i in 0..4 {
            iv[4 + i] ^= ssrc_bytes[i];
        }

        let index_bytes = index.to_be_bytes();
        for i in 0..6 {
            iv[8 + i] ^= index_bytes[2 + i];
        }

        iv
    }

    fn estimate_roc(&self, ssrc: u32, seq: u16) -> u32 {
        let roc = *self.remote_rocs.get(&ssrc).unwrap_or(&0);
        let max_seq = *self.remote_max_seq.get(&ssrc).unwrap_or(&0);

        if max_seq < 32768 {
            if seq > 32768 + max_seq {
                if roc > 0 {
                    return roc - 1;
                }
            }
        } else {
            if seq < max_seq - 32768 {
                return roc + 1;
            }
        }

        roc
    }

    fn update_roc(&mut self, ssrc: u32, seq: u16) {
        let roc = *self.remote_rocs.get(&ssrc).unwrap_or(&0);
        let max_seq = *self.remote_max_seq.get(&ssrc).unwrap_or(&0);

        if max_seq > 32768 && seq < max_seq - 32768 {
            self.remote_rocs.insert(ssrc, roc + 1);
        }

        if seq > max_seq || (max_seq > 60000 && seq < 1000) {
            self.remote_max_seq.insert(ssrc, seq);
        }
    }
}