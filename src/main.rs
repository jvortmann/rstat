use clap::{Parser, Subcommand};

/// Shows the state of the repository in the current folder.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    /// Prints the prompt line without color codes.
    #[arg(long)]
    no_color: bool,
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
    // Bare `rstat` prints the prompt line. JSON is the only output form of `status` now.
    match cli.command {
        None => print_prompt(!cli.no_color),
        Some(Command::Status { .. }) => print_status(),
    }
}

fn print_prompt(color: bool) -> anyhow::Result<()> {
    let folder = std::env::current_dir()?;
    if let Some(status) = rstat::status(&folder)? {
        println!("{}", rstat::render::prompt(&status, color));
    }
    Ok(())
}

fn print_status() -> anyhow::Result<()> {
    let folder = std::env::current_dir()?;
    if let Some(status) = rstat::status(&folder)? {
        println!("{}", rstat::render::json(&status)?);
    }
    Ok(())
}
