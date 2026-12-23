//! Build, incrementally refresh and inspect the local Tantivy index.
//!
//! [`build`] coordinates writers through [`store`]. [`status`] reads the last
//! committed state without discovering or rendering installed manuals.

mod refresh;
pub mod store;
mod tantivy_backend;

pub use tantivy_backend::{build, status, IndexStatus};
pub(crate) use tantivy_backend::{open_searcher, Fields};

use crate::{discovery::Discovery, Chunk, ManPage};
use serde::{Deserialize, Serialize};
use std::io;

/// Totals after a commit and work performed during that pass.
#[derive(Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct IngestStats {
    /// Distinct sources in the index, including retained stale pages.
    pub pages: usize,
    /// Live passages in the index.
    pub chunks: usize,
    /// Sources that could not be rendered, including failed replacements.
    pub skipped: usize,
    /// Successfully rendered sources in this pass.
    pub rendered: usize,
    /// Sources reused without rendering.
    pub unchanged: usize,
    /// Former sources removed after a complete directory scan.
    pub removed: usize,
    /// Previous versions retained after a failed render or incomplete scan.
    pub stale: usize,
    /// Discovery warnings, including unreadable entries and unresolved aliases.
    pub issues: usize,
}

/// Send each chunk and its alternate manual names to a fallible writer.
///
/// Aliases borrow metadata from the scan and never contribute duplicate
/// bodies. Only the current source's rendered text is kept in memory.
/// Individual render failures go to `warn`. A writer error stops ingestion
/// immediately, and an empty build is an error even if discovery succeeded.
pub fn ingest(
    scan: &Discovery,
    write: impl FnMut(&Chunk<'_>, &[&ManPage]) -> io::Result<()>,
    warn: impl FnMut(io::Error),
) -> io::Result<IngestStats> {
    let stats = refresh::apply(scan, Default::default(), |_| {}, write, warn)?;
    if stats.chunks == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "no manual passages to index",
        ));
    }
    Ok(stats)
}
