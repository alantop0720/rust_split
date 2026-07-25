use std::io::{Read, Write};

use aes_gcm::{
    aead::{Aead, KeyInit, OsRng},
    Aes256Gcm, Key, Nonce,
};
use argon2::Argon2;
use rand::RngCore;

use crate::error::RustSplitError;

const SALT_LEN: usize = 32;
const NONCE_LEN: usize = 12;
const KEY_LEN: usize = 32;
#[allow(dead_code)]
const CHUNK_SIZE: usize = 65536;

pub fn derive_key(password: &str, salt: &[u8]) -> Result<[u8; KEY_LEN], RustSplitError> {
    let mut key = [0u8; KEY_LEN];
    let params = argon2::Params::new(65536, 3, 4, None)
        .map_err(|e| RustSplitError::Crypto(e.to_string()))?;
    let argon2 = Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
    argon2
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| RustSplitError::Crypto(e.to_string()))?;
    Ok(key)
}

pub fn encrypt_data(password: &str, plaintext: &[u8]) -> Result<Vec<u8>, RustSplitError> {
    let mut salt = [0u8; SALT_LEN];
    OsRng.fill_bytes(&mut salt);

    let key_bytes = derive_key(password, &salt)?;
    let key = Key::<Aes256Gcm>::from_slice(&key_bytes);
    let cipher = Aes256Gcm::new(key);

    let mut nonce_bytes = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|e| RustSplitError::Crypto(e.to_string()))?;

    let mut output = Vec::with_capacity(SALT_LEN + NONCE_LEN + ciphertext.len());
    output.extend_from_slice(&salt);
    output.extend_from_slice(&nonce_bytes);
    output.extend_from_slice(&ciphertext);
    Ok(output)
}

pub fn decrypt_data(password: &str, data: &[u8]) -> Result<Vec<u8>, RustSplitError> {
    if data.len() < SALT_LEN + NONCE_LEN + 16 {
        return Err(RustSplitError::Crypto("encrypted data too short".into()));
    }

    let salt = &data[..SALT_LEN];
    let nonce_bytes = &data[SALT_LEN..SALT_LEN + NONCE_LEN];
    let ciphertext = &data[SALT_LEN + NONCE_LEN..];

    let key_bytes = derive_key(password, salt)?;
    let key = Key::<Aes256Gcm>::from_slice(&key_bytes);
    let cipher = Aes256Gcm::new(key);
    let nonce = Nonce::from_slice(nonce_bytes);

    cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| RustSplitError::InvalidPassword)
}

/// Encrypt a chunk: output = [12B nonce][ciphertext + 16B tag]
/// (no salt — key is already derived)
pub fn encrypt_chunk(key_bytes: &[u8; KEY_LEN], plaintext: &[u8]) -> Result<Vec<u8>, RustSplitError> {
    let key = Key::<Aes256Gcm>::from_slice(key_bytes);
    let cipher = Aes256Gcm::new(key);

    let mut nonce_bytes = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|e| RustSplitError::Crypto(e.to_string()))?;

    let mut output = Vec::with_capacity(NONCE_LEN + ciphertext.len());
    output.extend_from_slice(&nonce_bytes);
    output.extend_from_slice(&ciphertext);
    Ok(output)
}

/// Decrypt a chunk: input = [12B nonce][ciphertext + 16B tag]
pub fn decrypt_chunk(key_bytes: &[u8; KEY_LEN], data: &[u8]) -> Result<Vec<u8>, RustSplitError> {
    if data.len() < NONCE_LEN + 16 {
        return Err(RustSplitError::Crypto("chunk data too short".into()));
    }

    let nonce_bytes = &data[..NONCE_LEN];
    let ciphertext = &data[NONCE_LEN..];

    let key = Key::<Aes256Gcm>::from_slice(key_bytes);
    let cipher = Aes256Gcm::new(key);
    let nonce = Nonce::from_slice(nonce_bytes);

    cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| RustSplitError::InvalidPassword)
}

/// Generate a random salt for key derivation
pub fn generate_salt() -> [u8; SALT_LEN] {
    let mut salt = [0u8; SALT_LEN];
    OsRng.fill_bytes(&mut salt);
    salt
}

/// Stream-encrypt: reads from reader, encrypts each 64KB block, writes to writer.
/// Output format per block: [4B length][12B nonce][ciphertext + 16B tag]
#[allow(dead_code)]
pub fn encrypt_stream<R: Read, W: Write>(
    key_bytes: &[u8; KEY_LEN],
    reader: &mut R,
    writer: &mut W,
) -> Result<(), RustSplitError> {
    let key = Key::<Aes256Gcm>::from_slice(key_bytes);
    let cipher = Aes256Gcm::new(key);
    let mut buf = vec![0u8; CHUNK_SIZE];

    loop {
        let n = reader.read(&mut buf).map_err(RustSplitError::Io)?;
        if n == 0 {
            break;
        }

        let mut nonce_bytes = [0u8; NONCE_LEN];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);

        let ciphertext = cipher
            .encrypt(nonce, &buf[..n])
            .map_err(|e| RustSplitError::Crypto(e.to_string()))?;

        let len = (NONCE_LEN + ciphertext.len()) as u32;
        writer
            .write_all(&len.to_le_bytes())
            .map_err(RustSplitError::Io)?;
        writer.write_all(&nonce_bytes).map_err(RustSplitError::Io)?;
        writer.write_all(&ciphertext).map_err(RustSplitError::Io)?;
    }

    Ok(())
}

/// Stream-decrypt: reads blocks [4B length][12B nonce][ciphertext+tag], writes plaintext.
#[allow(dead_code)]
pub fn decrypt_stream<R: Read, W: Write>(
    key_bytes: &[u8; KEY_LEN],
    reader: &mut R,
    writer: &mut W,
) -> Result<(), RustSplitError> {
    let key = Key::<Aes256Gcm>::from_slice(key_bytes);
    let cipher = Aes256Gcm::new(key);
    let mut len_buf = [0u8; 4];

    loop {
        match reader.read(&mut len_buf) {
            Ok(0) => break,
            Ok(n) => {
                if n < 4 {
                    // read remaining bytes
                    reader
                        .read_exact(&mut len_buf[n..])
                        .map_err(RustSplitError::Io)?;
                }
            }
            Err(e) => return Err(RustSplitError::Io(e)),
        }

        let block_len = u32::from_le_bytes(len_buf) as usize;
        let mut block = vec![0u8; block_len];
        reader.read_exact(&mut block).map_err(RustSplitError::Io)?;

        let nonce_bytes = &block[..NONCE_LEN];
        let ciphertext = &block[NONCE_LEN..];

        let nonce = Nonce::from_slice(nonce_bytes);
        let plaintext = cipher
            .decrypt(nonce, ciphertext)
            .map_err(|_| RustSplitError::InvalidPassword)?;

        writer.write_all(&plaintext).map_err(RustSplitError::Io)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypt_decrypt_data() {
        let password = "test_password_123";
        let plaintext = b"Hello, World! This is a test message.";
        let encrypted = encrypt_data(password, plaintext).unwrap();
        let decrypted = decrypt_data(password, &encrypted).unwrap();
        assert_eq!(plaintext.to_vec(), decrypted);
    }

    #[test]
    fn test_wrong_password() {
        let password = "correct_password";
        let plaintext = b"Secret data";
        let encrypted = encrypt_data(password, plaintext).unwrap();
        let result = decrypt_data("wrong_password", &encrypted);
        assert!(result.is_err());
    }

    #[test]
    fn test_encrypt_decrypt_chunk() {
        let key = derive_key("test", &[0u8; 32]).unwrap();
        let plaintext = b"chunk data here";
        let encrypted = encrypt_chunk(&key, plaintext).unwrap();
        let decrypted = decrypt_chunk(&key, &encrypted).unwrap();
        assert_eq!(plaintext.to_vec(), decrypted);
    }

    #[test]
    fn test_encrypt_decrypt_stream() {
        let key = derive_key("stream_test", &[1u8; 32]).unwrap();
        let plaintext = b"Hello, this is stream data for testing encryption and decryption streams properly.";
        let mut encrypted = Vec::new();
        encrypt_stream(&key, &mut &plaintext[..], &mut encrypted).unwrap();

        let mut decrypted = Vec::new();
        decrypt_stream(&key, &mut &encrypted[..], &mut decrypted).unwrap();
        assert_eq!(plaintext.to_vec(), decrypted);
    }
}
