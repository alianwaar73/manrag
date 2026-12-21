//! Command-line arguments parsed by clap.

use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "manrag",
    version,
    about = "Offline-first Linux man-page assistant"
)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Commands,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Commands {
    /// Check the local prerequisites and manual-page directories.
    Doctor,
    /// Display an installed manual page with the system man formatter.
    Page {
        /// Manual page name, e.g. ls, ssh, git-commit.
        name: String,
        /// Manual section, e.g. 1, 2, 3, 5, or 8.
        #[arg(short, long)]
        section: Option<String>,
    },
    /// Search locally indexed NAME/description entries via apropos (not full RAG).
    Find {
        /// Local apropos search pattern.
        query: String,
    },
}
