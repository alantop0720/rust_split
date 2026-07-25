use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

use anyhow::Result;
use sha2::Digest;

use crate::cli::{InfoArgs, MergeArgs};
use crate::crypto;
use crate::error::RustSplitError;
use crate::hash;
use crate::meta::Meta;
use crate::progress::create_progress;

const IO_BUF_SIZE: usize = 65536;

pub fn run(args: MergeArgs) -> Result<()> {
    let meta_path = &args.meta_file;
    if !meta_path.exists() {
        anyhow::bail!("Metadata file not found: {}", meta_path.display());
    }

    let is_encrypted = meta_path.to_string_lossy().ends_with(".enc");
    let meta_dir = meta_path
        .parent()
        .unwrap_or_else(|| Path::new("."));

    let meta = if is_encrypted {
        let password = get_password(&args.password)?;
        Meta::load_encrypted(meta_path, &password)
            .map_err(|_| RustSplitError::InvalidPassword)?
    } else {
        Meta::load(meta_path)?
    };

    let output_path = args
        .output
        .clone()
        .unwrap_or_else(|| Path::new(&meta.original_name).to_path_buf());

    if output_path.exists() && !args.force {
        return Err(RustSplitError::OutputExists {
            path: output_path.clone(),
        }
        .into());
    }

    // Check all chunks exist
    for chunk in &meta.chunks {
        let chunk_path = meta_dir.join(&chunk.name);
        if !chunk_path.exists() {
            return Err(RustSplitError::ChunkMissing { path: chunk_path }.into());
        }
    }

    // Derive key for decrypting chunks if needed
    let key = if meta.encrypted {
        let password = get_password(&args.password)?;
        let salt_hex = meta
            .key_salt
            .as_ref()
            .ok_or_else(|| RustSplitError::InvalidMeta("missing key_salt in metadata".into()))?;
        let salt = hex::decode(salt_hex)
            .map_err(|_| RustSplitError::InvalidMeta("invalid key_salt hex".into()))?;
        let key = crypto::derive_key(&password, &salt)?;
        Some(key)
    } else {
        None
    };

    let pb = create_progress(meta.original_size, "Merging");

    // Merge: write to temp file first
    let temp_path = output_path.with_extension("tmp.merge");
    {
        let mut out_file = File::create(&temp_path)?;
        let mut hasher = hash::new_hasher();

        for chunk in &meta.chunks {
            let chunk_path = meta_dir.join(&chunk.name);
            let mut chunk_file = File::open(&chunk_path)?;
            let chunk_meta = fs::metadata(&chunk_path)?;
            let chunk_len = chunk_meta.len() as usize;

            if let Some(ref key_bytes) = key {
                // Read entire encrypted chunk, decrypt, write
                let mut encrypted = vec![0u8; chunk_len];
                chunk_file
                    .read_exact(&mut encrypted)
                    .map_err(RustSplitError::Io)?;
                let decrypted = crypto::decrypt_chunk(key_bytes, &encrypted)?;
                hasher.update(&decrypted);
                out_file
                    .write_all(&decrypted)
                    .map_err(RustSplitError::Io)?;
                pb.inc(decrypted.len() as u64);
            } else {
                // Stream copy
                let mut buf = vec![0u8; IO_BUF_SIZE];
                loop {
                    let n = chunk_file.read(&mut buf).map_err(RustSplitError::Io)?;
                    if n == 0 {
                        break;
                    }
                    hasher.update(&buf[..n]);
                    out_file.write_all(&buf[..n]).map_err(RustSplitError::Io)?;
                    pb.inc(n as u64);
                }
            }
        }

        let actual_hash = hex::encode(hasher.finalize());
        if actual_hash != meta.original_sha256 {
            let _ = fs::remove_file(&temp_path);
            return Err(RustSplitError::HashMismatch {
                expected: meta.original_sha256.clone(),
                actual: actual_hash,
            }
            .into());
        }
    }

    // Atomic rename
    fs::rename(&temp_path, &output_path)?;

    pb.finish_with_message("Done");
    println!(
        "Merge complete: {} ({} bytes)",
        output_path.display(),
        meta.original_size
    );

    Ok(())
}

pub fn run_info(args: InfoArgs) -> Result<()> {
    let meta_path = &args.meta_file;
    if !meta_path.exists() {
        anyhow::bail!("Metadata file not found: {}", meta_path.display());
    }

    let is_encrypted = meta_path.to_string_lossy().ends_with(".enc");

    let meta = if is_encrypted {
        let password = get_password(&args.password)?;
        Meta::load_encrypted(meta_path, &password)
            .map_err(|_| RustSplitError::InvalidPassword)?
    } else {
        Meta::load(meta_path)?
    };

    println!("=== RustSplit Metadata ===");
    println!("Version:        {}", meta.version);
    println!("Original name:  {}", meta.original_name);
    println!(
        "Original size:  {} bytes ({:.2} MB)",
        meta.original_size,
        meta.original_size as f64 / 1048576.0
    );
    println!("SHA-256:        {}", meta.original_sha256);
    println!(
        "Chunk size:     {} bytes ({:.2} MB)",
        meta.chunk_size,
        meta.chunk_size as f64 / 1048576.0
    );
    println!("Chunk count:    {}", meta.chunk_count);
    println!(
        "Encrypted:      {}",
        if meta.encrypted { "Yes" } else { "No" }
    );
    println!("Created at:     {}", meta.created_at);
    println!();
    println!("Chunks:");
    for chunk in &meta.chunks {
        println!("  {:03}  {}  {}", chunk.index, chunk.sha256, chunk.name);
    }

    Ok(())
}

fn get_password(cli_password: &Option<String>) -> Result<String> {
    if let Some(p) = cli_password {
        return Ok(p.clone());
    }
    let pwd = rpassword::prompt_password("Enter password: ")?;
    Ok(pwd)
}
