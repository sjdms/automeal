mod arabic;
mod cli;
mod commands;
mod i18n;

use std::io::IsTerminal;

use clap::Parser;
use cli::ColorMode;

#[tokio::main]
async fn main() {
    let cli = cli::Cli::parse();

    match cli.color {
        ColorMode::Always => colored::control::set_override(true),
        ColorMode::Never => colored::control::set_override(false),
        // Otherwise `colored` follows NO_COLOR / CLICOLOR; also drop colors when piped.
        ColorMode::Auto => {
            if !std::io::stdout().is_terminal() {
                colored::control::set_override(false);
            }
        }
    }

    if let Err(error) = commands::run(cli).await {
        eprintln!("error: {error:#}");
        std::process::exit(1);
    }
}
