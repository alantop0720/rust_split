use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;

use anyhow::Result;
use chrono::Utc;
use sha2::Digest;

use crate::cli::SplitArgs;
use crate::crypto;
use crate::error::RustSplitError;
use crate::hash;
use crate::meta::{ChunkInfo, Meta};
use crate::progress::create_progress;

const IO_BUF_SIZE: usize = 65536;

pub fn run(args: SplitArgs) -> Result<()> {
    // Validate: --size and --parts are mutually exclusive
    if args.size.is_some() && args.parts.is_some() {
        return Err(RustSplitError::SplitPartsConflict.into());
    }

    let source = &args.file;
    if !source.exists() {
        anyhow::bail!("Source file not found: {}", source.display());
    }

    let file_size = fs::metadata(source)?.len();
    if file_size == 0 {
        anyhow::bail!("Source file is empty");
    }

    // Determine chunk size
    let chunk_size = match (&args.size, &args.parts) {
        (Some(s), None) => crate::cli::parse_size(s)
            .map_err(RustSplitError::InvalidSize)?,
        (None, Some(n)) => {
            if *n == 0 {
                anyhow::bail!("Number of parts must be > 0");
            }
            // Ceiling division
            file_size.div_ceil(*n as u64)
        }
        _ => {
            anyhow::bail!("Specify either --size or --parts");
        }
    };

    let output_dir = args.output.clone().unwrap_or_else(|| PathBuf::from("."));
    fs::create_dir_all(&output_dir)?;

    let original_name = source
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "unknown".into());

    // Get password if encryption is enabled
    let password = if args.encrypt {
        Some(get_password(&args.password)?)
    } else {
        None
    };

    // Derive key if encrypting
    let (key, key_salt_hex) = if let Some(ref pwd) = password {
        let salt = crypto::generate_salt();
        let key = crypto::derive_key(pwd, &salt)?;
        (Some(key), Some(hex::encode(salt)))
    } else {
        (None, None)
    };

    let pb = create_progress(file_size, "Splitting");

    let mut file = File::open(source)?;
    let mut overall_hasher = hash::new_hasher();
    let mut buf = vec![0u8; IO_BUF_SIZE];
    let mut chunk_index: u32 = 0;
    let mut chunks = Vec::new();
    let mut bytes_remaining = file_size;

    while bytes_remaining > 0 {
        chunk_index += 1;
        let chunk_name = format!("{}.part{:03}", original_name, chunk_index);
        let ext = if password.is_some() { ".enc" } else { "" };
        let chunk_filename = format!("{}{}", chunk_name, ext);
        let chunk_path = output_dir.join(&chunk_filename);
        let temp_path = output_dir.join(format!("{}.tmp", chunk_filename));

        let mut chunk_hasher = hash::new_hasher();
        let mut chunk_bytes_left = chunk_size.min(bytes_remaining);

        // Write to temp file first
        {
            let mut out_file = File::create(&temp_path)?;

            if let Some(ref key_bytes) = key {
                // Encrypt: read entire chunk into memory, encrypt, write
                let mut plaintext = Vec::with_capacity(chunk_bytes_left as usize);
                let mut to_read = chunk_bytes_left;
                while to_read > 0 {
                    let read_len = to_read.min(buf.len() as u64) as usize;
                    let n = file
                        .read(&mut buf[..read_len])
                        .map_err(RustSplitError::Io)?;
                    if n == 0 {
                        break;
                    }
                    plaintext.extend_from_slice(&buf[..n]);
                    overall_hasher.update(&buf[..n]);
                    chunk_hasher.update(&buf[..n]);
                    to_read -= n as u64;
                    bytes_remaining -= n as u64;
                    pb.inc(n as u64);
                }
                let encrypted = crypto::encrypt_chunk(key_bytes, &plaintext)?;
                out_file.write_all(&encrypted).map_err(RustSplitError::Io)?;
            } else {
                // No encryption: stream directly
                while chunk_bytes_left > 0 {
                    let read_len = chunk_bytes_left.min(buf.len() as u64) as usize;
                    let n = file
                        .read(&mut buf[..read_len])
                        .map_err(RustSplitError::Io)?;
                    if n == 0 {
                        break;
                    }
                    out_file.write_all(&buf[..n]).map_err(RustSplitError::Io)?;
                    overall_hasher.update(&buf[..n]);
                    chunk_hasher.update(&buf[..n]);
                    chunk_bytes_left -= n as u64;
                    bytes_remaining -= n as u64;
                    pb.inc(n as u64);
                }
            }
        }

        // Atomic rename
        fs::rename(&temp_path, &chunk_path)?;

        chunks.push(ChunkInfo {
            index: chunk_index,
            name: chunk_filename,
            sha256: hex::encode(chunk_hasher.finalize()),
        });
    }

    pb.finish_with_message("Done");

    let meta = Meta {
        version: 1,
        original_name,
        original_size: file_size,
        original_sha256: hex::encode(overall_hasher.finalize()),
        chunk_size,
        chunk_count: chunk_index,
        encrypted: password.is_some(),
        key_salt: key_salt_hex,
        created_at: Utc::now().to_rfc3339(),
        chunks,
    };

    // Save metadata
    let meta_ext = if password.is_some() {
        ".rsmeta.enc"
    } else {
        ".rsmeta"
    };
    let meta_filename = format!("{}{}", args.file.file_name().unwrap().to_string_lossy(), meta_ext);
    let meta_path = output_dir.join(&meta_filename);

    if meta_path.exists() && !args.force {
        return Err(RustSplitError::OutputExists { path: meta_path }.into());
    }

    if let Some(ref pwd) = password {
        meta.save_encrypted(&meta_path, pwd)?;
    } else {
        meta.save(&meta_path)?;
    }

    println!(
        "Split complete: {} chunks created in {}",
        chunk_index,
        output_dir.display()
    );
    println!("Metadata: {}", meta_path.display());

    Ok(())
}

fn get_password(cli_password: &Option<String>) -> Result<String> {
    if let Some(p) = cli_password {
        return Ok(p.clone());
    }
    let pwd = rpassword::prompt_password("Enter encryption password: ")?;
    let confirm = rpassword::prompt_password("Confirm password: ")?;
    if pwd != confirm {
        anyhow::bail!("Passwords do not match");
    }
    Ok(pwd)
}
