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
    /// Search indexed passages for words, exact flags or names like printf(3).
    Search {
        /// A single quoted query. Use -- before a query beginning with a hyphen.
        query: String,
        /// Maximum number of passages to print (1 to 20).
        #[arg(short, long, default_value_t = 5, value_parser = clap::value_parser!(u8).range(1..=20))]
        limit: u8,
        /// Read a specific manrag data directory.
        #[arg(long, value_name = "DIR")]
        data_dir: Option<std::path::PathBuf>,
    },
    /// Show index location, schema, counts and last refresh.
    Status {
        /// Read a specific manrag data directory.
        #[arg(long, value_name = "DIR")]
        data_dir: Option<std::path::PathBuf>,
    },
    /// Build the local manual index or refresh changed sources.
    Index {
        /// Replace the current index after verifying the new build.
        #[arg(long)]
        rebuild: bool,
        /// Override the manrag data directory for this build.
        #[arg(long, value_name = "DIR")]
        data_dir: Option<std::path::PathBuf>,
    },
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
