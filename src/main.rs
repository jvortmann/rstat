use clap::{Parser, Subcommand};

/// Shows the state of the repository in the current folder.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Prints the status of the repository.
    Status {
        /// Prints JSON for programs.
        #[arg(long)]
        json: bool,
    },
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    // Bare `rstat` runs `status`. JSON is the only output form of `status` now.
    match cli.command.unwrap_or(Command::Status { json: true }) {
        Command::Status { .. } => print_status(),
    }
}

fn print_status() -> anyhow::Result<()> {
    let folder = std::env::current_dir()?;
    if let Some(status) = rstat::status(&folder)? {
        println!("{}", rstat::render::json(&status)?);
    }
    Ok(())
}
