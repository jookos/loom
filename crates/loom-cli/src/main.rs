use anyhow::Result;
use clap::{Parser, Subcommand};

mod commit;
mod init;
mod why;

#[derive(Parser)]
#[command(name = "loom", version, about = "Reasoning-aware version control overlay")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Initialize loom in the current git repository
    Init,
    /// Capture reasoning for staged changes, then commit
    Commit,
    /// Show captured reasoning for a file location (FILE:LINE)
    Why {
        /// Target in the form FILE:LINE (e.g. src/lib.rs:42)
        target: String,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Init => init::run(),
        Command::Commit => commit::run(),
        Command::Why { target } => why::run(&target),
    }
}
