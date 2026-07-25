mod cli;
mod crypto;
mod error;
mod hash;
mod merge;
mod meta;
mod progress;
mod split;

use clap::Parser;
use cli::{Cli, Commands};

fn main() {
    let cli = Cli::parse();

    // Initialize logging
    let level = if cli.verbose {
        tracing::level_filters::LevelFilter::DEBUG
    } else if cli.quiet {
        tracing::level_filters::LevelFilter::ERROR
    } else {
        tracing::level_filters::LevelFilter::INFO
    };
    tracing_subscriber::fmt().with_max_level(level).init();

    let result = match cli.command {
        Commands::Split(args) => split::run(args),
        Commands::Merge(args) => merge::run(args),
        Commands::Info(args) => merge::run_info(args),
    };

    if let Err(e) = result {
        eprintln!("Error: {:#}", e);
        std::process::exit(1);
    }
}
