use std::fs;
use std::path::PathBuf;

fn test_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn test_split_and_merge() {
    let dir = test_dir("split_merge");
    let source = dir.join("testfile.bin");
    let chunks_dir = dir.join("chunks");

    // Create a 2MB test file with known content
    let data: Vec<u8> = (0..2 * 1024 * 1024).map(|i| (i % 256) as u8).collect();
    fs::write(&source, &data).unwrap();

    // Split into 500KB chunks
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_rustsplit"))
        .args([
            "split",
            source.to_str().unwrap(),
            "-s", "500KB",
            "-o", chunks_dir.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success(), "split command failed");

    // Verify chunks were created
    let meta_path = chunks_dir.join("testfile.bin.rsmeta");
    assert!(meta_path.exists(), "metadata file not found");

    // List chunks
    let entries: Vec<_> = fs::read_dir(&chunks_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .collect();
    let part_files: Vec<_> = entries
        .iter()
        .filter(|e| e.file_name().to_string_lossy().contains(".part"))
        .collect();
    assert_eq!(part_files.len(), 5, "expected 5 chunks (2MB / 500KB)");

    // Remove original file
    fs::remove_file(&source).unwrap();

    // Merge
    let output = dir.join("restored.bin");
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_rustsplit"))
        .args([
            "merge",
            meta_path.to_str().unwrap(),
            "-o", output.to_str().unwrap(),
            "-f",
        ])
        .status()
        .unwrap();
    assert!(status.success(), "merge command failed");

    // Verify content matches
    let restored = fs::read(&output).unwrap();
    assert_eq!(data, restored, "restored file content differs");
}

#[test]
fn test_split_and_merge_by_parts() {
    let dir = test_dir("split_merge_parts");
    let source = dir.join("testfile.bin");
    let chunks_dir = dir.join("chunks");

    let data: Vec<u8> = (0..1024 * 1024).map(|i| (i % 251) as u8).collect();
    fs::write(&source, &data).unwrap();

    // Split into 3 parts
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_rustsplit"))
        .args([
            "split",
            source.to_str().unwrap(),
            "-p", "3",
            "-o", chunks_dir.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let meta_path = chunks_dir.join("testfile.bin.rsmeta");
    let output = dir.join("restored.bin");
    fs::remove_file(&source).unwrap();

    let status = std::process::Command::new(env!("CARGO_BIN_EXE_rustsplit"))
        .args([
            "merge",
            meta_path.to_str().unwrap(),
            "-o", output.to_str().unwrap(),
            "-f",
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let restored = fs::read(&output).unwrap();
    assert_eq!(data, restored);
}

#[test]
fn test_split_and_merge_encrypted() {
    let dir = test_dir("split_merge_enc");
    let source = dir.join("secret.bin");
    let chunks_dir = dir.join("chunks");

    let data: Vec<u8> = (0..1024 * 512).map(|i| (i % 199) as u8).collect();
    fs::write(&source, &data).unwrap();

    // Split with encryption
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_rustsplit"))
        .args([
            "split",
            source.to_str().unwrap(),
            "-s", "200KB",
            "-o", chunks_dir.to_str().unwrap(),
            "-e",
            "--password", "test_pass_123",
        ])
        .status()
        .unwrap();
    assert!(status.success(), "encrypted split failed");

    // Verify encrypted chunks exist
    let meta_path = chunks_dir.join("secret.bin.rsmeta.enc");
    assert!(meta_path.exists(), "encrypted metadata not found");

    // Remove original
    fs::remove_file(&source).unwrap();

    // Merge with wrong password should fail
    let output_wrong = dir.join("wrong.bin");
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_rustsplit"))
        .args([
            "merge",
            meta_path.to_str().unwrap(),
            "-o", output_wrong.to_str().unwrap(),
            "--password", "wrong_password",
            "-f",
        ])
        .status()
        .unwrap();
    assert!(!status.success(), "merge with wrong password should fail");

    // Merge with correct password
    let output = dir.join("restored.bin");
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_rustsplit"))
        .args([
            "merge",
            meta_path.to_str().unwrap(),
            "-o", output.to_str().unwrap(),
            "--password", "test_pass_123",
            "-f",
        ])
        .status()
        .unwrap();
    assert!(status.success(), "encrypted merge failed");

    let restored = fs::read(&output).unwrap();
    assert_eq!(data, restored, "encrypted restored content differs");
}

#[test]
fn test_info_command() {
    let dir = test_dir("info_cmd");
    let source = dir.join("info_test.bin");
    let chunks_dir = dir.join("chunks");

    let data: Vec<u8> = (0..1024).map(|i| (i % 256) as u8).collect();
    fs::write(&source, &data).unwrap();

    // Split
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_rustsplit"))
        .args([
            "split",
            source.to_str().unwrap(),
            "-s", "500B",
            "-o", chunks_dir.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());

    // Info
    let meta_path = chunks_dir.join("info_test.bin.rsmeta");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_rustsplit"))
        .args(["info", meta_path.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("info_test.bin"), "info should show original name");
    assert!(stdout.contains("1024 bytes"), "info should show file size");
    assert!(stdout.contains("No"), "info should show not encrypted");
}
