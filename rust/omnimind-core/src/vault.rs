use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use rand::RngCore;

use crate::error::{OmniError, Result};

/// AES-256-GCM vault protecting provider API keys stored in SQLite.
#[derive(Clone)]
pub struct Vault {
    key: [u8; 32],
}

impl Vault {
    pub fn from_base64(master_key_b64: &str) -> Result<Self> {
        let bytes = B64
            .decode(master_key_b64.trim())
            .map_err(|e| OmniError::Crypto(format!("Invalid base64 master key: {e}")))?;
        if bytes.len() != 32 {
            return Err(OmniError::Crypto(format!(
                "Master key must be 32 bytes, got {}",
                bytes.len()
            )));
        }
        let mut key = [0u8; 32];
        key.copy_from_slice(&bytes);
        Ok(Self { key })
    }

    pub fn from_raw_bytes(key: [u8; 32]) -> Self {
        Self { key }
    }

    pub fn generate_master_key_base64() -> String {
        let mut key = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut key);
        B64.encode(key)
    }

    pub fn encrypt(&self, plaintext: &str) -> Result<(String, String)> {
        let cipher = Aes256Gcm::new_from_slice(&self.key)
            .map_err(|e| OmniError::Crypto(format!("Cipher init failed: {e}")))?;
        let mut nonce_bytes = [0u8; 12];
        rand::thread_rng().fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ciphertext = cipher
            .encrypt(nonce, plaintext.as_bytes())
            .map_err(|e| OmniError::Crypto(format!("Encryption failed: {e}")))?;
        Ok((B64.encode(ciphertext), B64.encode(nonce_bytes)))
    }

    pub fn decrypt(&self, ciphertext_b64: &str, nonce_b64: &str) -> Result<String> {
        let cipher = Aes256Gcm::new_from_slice(&self.key)
            .map_err(|e| OmniError::Crypto(format!("Cipher init failed: {e}")))?;
        let ciphertext = B64
            .decode(ciphertext_b64)
            .map_err(|e| OmniError::Crypto(format!("Invalid ciphertext encoding: {e}")))?;
        let nonce_bytes = B64
            .decode(nonce_b64)
            .map_err(|e| OmniError::Crypto(format!("Invalid nonce encoding: {e}")))?;
        if nonce_bytes.len() != 12 {
            return Err(OmniError::Crypto("Nonce must be 12 bytes".into()));
        }
        let nonce = Nonce::from_slice(&nonce_bytes);
        let plaintext = cipher
            .decrypt(nonce, ciphertext.as_ref())
            .map_err(|e| OmniError::Crypto(format!("Decryption failed: {e}")))?;
        String::from_utf8(plaintext)
            .map_err(|e| OmniError::Crypto(format!("UTF-8 decode failed: {e}")))
    }

    pub fn mask_key(raw_key: &str) -> String {
        let trimmed = raw_key.trim();
        let len = trimmed.chars().count();
        if len <= 8 {
            return "••••••••".to_string();
        }
        let prefix: String = trimmed.chars().take(4).collect();
        let suffix: String = trimmed
            .chars()
            .rev()
            .take(4)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        format!("{prefix}••••{suffix}")
    }
}
