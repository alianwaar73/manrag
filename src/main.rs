//! Parse the CLI, dispatch the requested command and report failures.

mod cli;
mod commands;

use clap::Parser;
use cli::{Cli, Commands};

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Commands::Doctor => commands::doctor(),
        Commands::Search {
            query,
            limit,
            data_dir,
        } => commands::search(data_dir, &query, limit),
        Commands::Index { rebuild, data_dir } => commands::index(data_dir, rebuild),
        Commands::Status { data_dir } => commands::status(data_dir),
        Commands::Page { name, section } => commands::page(&name, section.as_deref()),
        Commands::Find { query } => commands::find(&query),
    };
    if let Err(err) = result {
        eprintln!("manrag: {err}");
        std::process::exit(1);
    }
}
