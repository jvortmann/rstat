use clap::{Parser, Subcommand, ValueEnum};
use rstat::Detail;
use rstat::shell::{Ansi, Shell, Zsh};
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

    /// The program that reads the prompt line. Without this option, `rstat` uses `ansi`
    /// on a terminal, `zsh` when zsh started it, and `ansi` in the other cases. `status`
    /// prints JSON, so the option has no effect there yet.
    #[arg(long, value_enum, global = true)]
    shell: Option<ShellName>,
}

#[derive(Clone, Copy, ValueEnum)]
enum ShellName {
    /// Puts each color code between `%{` and `%}`, for the zsh `PROMPT`.
    Zsh,
    /// Writes the color codes with no markers, for a terminal.
    Ansi,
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
        None => print_prompt(cli.no_color, shell(cli.shell)),
        Some(Command::Status { .. }) => print_status(),
    }
}

fn print_prompt(no_color: bool, shell: &dyn Shell) -> anyhow::Result<()> {
    let folder = std::env::current_dir()?;
    // The prompt line shows no commit of a lane, so it asks for the summary.
    if let Some(status) = rstat::status(&folder, Detail::Summary)? {
        let style = style(status.nerd_font, no_color);
        println!("{}", rstat::render::prompt(&status, &style, shell));
    }
    Ok(())
}

/// The default style, or the Nerd Font style when `rstat.nerdfont` is true for the repository.
/// With `--no-color`, the paints of the style are empty. No config file exists yet.
fn style(nerd_font: bool, no_color: bool) -> Style {
    let style = if nerd_font {
        Style::nerd_font()
    } else {
        Style::default()
    };
    if no_color {
        style.without_color()
    } else {
        style
    }
}

fn shell(name: Option<ShellName>) -> &'static dyn Shell {
    match name {
        Some(ShellName::Ansi) => &Ansi,
        Some(ShellName::Zsh) => &Zsh,
        None => rstat::shell::detect(),
    }
}

fn print_status() -> anyhow::Result<()> {
    let folder = std::env::current_dir()?;
    if let Some(status) = rstat::status(&folder, Detail::Full)? {
        println!("{}", rstat::render::json(&status)?);
    }
    Ok(())
}
