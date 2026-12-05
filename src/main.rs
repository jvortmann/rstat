use clap::{Parser, Subcommand};
use rstat::shell::Zsh;
use rstat::style::Style;

/// Shows the state of the repository in the current folder.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    /// Prints the prompt line without color codes. `status` prints JSON, which has no
    /// color, so the option has no effect there yet.
    #[arg(long, global = true)]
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
        None => print_prompt(&style(cli.no_color)),
        Some(Command::Status { .. }) => print_status(),
    }
}

fn print_prompt(style: &Style) -> anyhow::Result<()> {
    let folder = std::env::current_dir()?;
    if let Some(status) = rstat::status(&folder)? {
        println!("{}", rstat::render::prompt(&status, style, &Zsh));
    }
    Ok(())
}

/// The default style, or with `--no-color` the default style with empty paints. No config
/// file exists yet.
fn style(no_color: bool) -> Style {
    let style = Style::default();
    if no_color {
        style.without_color()
    } else {
        style
    }
}

fn print_status() -> anyhow::Result<()> {
    let folder = std::env::current_dir()?;
    if let Some(status) = rstat::status(&folder)? {
        println!("{}", rstat::render::json(&status)?);
    }
    Ok(())
}
