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
    if let Some(Command::Status { json: true }) = cli.command {
        let folder = std::env::current_dir()?;
        if let Some(status) = rstat::status(&folder)? {
            println!("{}", rstat::render::json(&status)?);
        }
    }
    Ok(())
}
