use std::path::Path;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::crypto;

#[derive(Debug, Serialize, Deserialize)]
pub struct ChunkInfo {
    pub index: u32,
    pub name: String,
    pub sha256: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Meta {
    pub version: u32,
    pub original_name: String,
    pub original_size: u64,
    pub original_sha256: String,
    pub chunk_size: u64,
    pub chunk_count: u32,
    pub encrypted: bool,
    /// Salt for key derivation (hex-encoded), only present when encrypted
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_salt: Option<String>,
    pub created_at: String,
    pub chunks: Vec<ChunkInfo>,
}

impl Meta {
    pub fn save(&self, path: &Path) -> Result<()> {
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(path, json)?;
        Ok(())
    }

    pub fn load(path: &Path) -> Result<Self> {
        let data = std::fs::read_to_string(path)?;
        let meta: Self = serde_json::from_str(&data)?;
        Ok(meta)
    }

    pub fn save_encrypted(&self, path: &Path, password: &str) -> Result<()> {
        let json = serde_json::to_vec(self)?;
        let encrypted = crypto::encrypt_data(password, &json)?;
        std::fs::write(path, encrypted)?;
        Ok(())
    }

    pub fn load_encrypted(path: &Path, password: &str) -> Result<Self> {
        let data = std::fs::read(path)?;
        let decrypted = crypto::decrypt_data(password, &data)?;
        let meta: Self = serde_json::from_slice(&decrypted)?;
        Ok(meta)
    }
}
