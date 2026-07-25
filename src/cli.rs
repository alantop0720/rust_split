use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "rustsplit", version, about = "File split, merge and encryption tool")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,

    /// Verbose output
    #[arg(short, long, global = true)]
    pub verbose: bool,

    /// Quiet mode
    #[arg(short, long, global = true)]
    pub quiet: bool,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Split a file into chunks
    Split(SplitArgs),
    /// Merge chunks back into a file
    Merge(MergeArgs),
    /// Show metadata information
    Info(InfoArgs),
}

#[derive(Parser)]
pub struct SplitArgs {
    /// Source file to split
    pub file: PathBuf,

    /// Chunk size (e.g. 100MB, 1GB). Mutually exclusive with --parts
    #[arg(short, long)]
    pub size: Option<String>,

    /// Split into N parts. Mutually exclusive with --size
    #[arg(short, long)]
    pub parts: Option<u32>,

    /// Output directory
    #[arg(short, long)]
    pub output: Option<PathBuf>,

    /// Enable encryption (will prompt for password)
    #[arg(short, long)]
    pub encrypt: bool,

    /// Specify password directly (not recommended)
    #[arg(long)]
    pub password: Option<String>,

    /// Overwrite existing output files
    #[arg(short, long)]
    pub force: bool,
}

#[derive(Parser)]
pub struct MergeArgs {
    /// Metadata file (.rsmeta or .rsmeta.enc)
    pub meta_file: PathBuf,

    /// Output file path
    #[arg(short, long)]
    pub output: Option<PathBuf>,

    /// Specify password directly
    #[arg(long)]
    pub password: Option<String>,

    /// Overwrite existing output file
    #[arg(short, long)]
    pub force: bool,
}

#[derive(Parser)]
pub struct InfoArgs {
    /// Metadata file (.rsmeta or .rsmeta.enc)
    pub meta_file: PathBuf,

    /// Password for encrypted metadata
    #[arg(long)]
    pub password: Option<String>,
}

pub fn parse_size(s: &str) -> Result<u64, String> {
    let s = s.trim();
    let (num_part, multiplier) = if let Some(rest) = s.strip_suffix("GB") {
        (rest, 1024 * 1024 * 1024)
    } else if let Some(rest) = s.strip_suffix("gb") {
        (rest, 1024 * 1024 * 1024)
    } else if let Some(rest) = s.strip_suffix("MB") {
        (rest, 1024 * 1024)
    } else if let Some(rest) = s.strip_suffix("mb") {
        (rest, 1024 * 1024)
    } else if let Some(rest) = s.strip_suffix("KB") {
        (rest, 1024)
    } else if let Some(rest) = s.strip_suffix("kb") {
        (rest, 1024)
    } else if let Some(rest) = s.strip_suffix("B") {
        (rest, 1)
    } else if let Some(rest) = s.strip_suffix("b") {
        (rest, 1)
    } else {
        (s, 1)
    };

    let num: u64 = num_part
        .trim()
        .parse()
        .map_err(|_| format!("Invalid size: '{}'", s))?;

    Ok(num * multiplier)
}
