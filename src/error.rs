use std::path::PathBuf;

#[derive(Debug)]
pub enum RustSplitError {
    Io(std::io::Error),
    Crypto(String),
    HashMismatch {
        expected: String,
        actual: String,
    },
    ChunkMissing {
        path: PathBuf,
    },
    #[allow(dead_code)]
    PasswordRequired,
    InvalidPassword,
    InvalidSize(String),
    InvalidMeta(String),
    OutputExists {
        path: PathBuf,
    },
    SplitPartsConflict,
}

impl std::fmt::Display for RustSplitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "IO error: {}", e),
            Self::Crypto(msg) => write!(f, "Crypto error: {}", msg),
            Self::HashMismatch { expected, actual } => {
                write!(f, "Hash mismatch: expected {}, got {}", expected, actual)
            }
            Self::ChunkMissing { path } => {
                write!(f, "Chunk file missing: {}", path.display())
            }
            Self::PasswordRequired => {
                write!(f, "Password required: use -e flag or --password")
            }
            Self::InvalidPassword => {
                write!(f, "Invalid password: decryption failed")
            }
            Self::InvalidSize(s) => {
                write!(f, "Invalid size format: '{}'. Use e.g. 100MB, 1GB", s)
            }
            Self::InvalidMeta(msg) => {
                write!(f, "Invalid metadata: {}", msg)
            }
            Self::OutputExists { path } => {
                write!(
                    f,
                    "Output already exists: {}. Use --force to overwrite",
                    path.display()
                )
            }
            Self::SplitPartsConflict => {
                write!(f, "Cannot specify both --size and --parts")
            }
        }
    }
}

impl std::error::Error for RustSplitError {}

impl From<std::io::Error> for RustSplitError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}
