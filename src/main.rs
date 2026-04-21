mod cli;
mod client;
mod commands;
mod config;
mod constants;
mod error;
mod models;
mod output;
mod skill_sync;
mod upgrade;
mod version_check;

use clap::Parser;

fn main() {
    let parsed = cli::Cli::parse();
    let is_upgrade = matches!(parsed.command, cli::Commands::Upgrade);

    if let Err(e) = commands::execute(parsed) {
        eprintln!("\x1b[31merror:\x1b[0m {:#}", e);
        std::process::exit(1);
    }

    if !is_upgrade {
        upgrade::check_version_hint();
    }
}
