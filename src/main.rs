use clap::Parser;

/// Shows the state of the repository in the current folder.
#[derive(Parser)]
#[command(version)]
struct Cli {}

fn main() {
    Cli::parse();
}
