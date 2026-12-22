//! Stream discovered pages into an index, one rendered source at a time.
//!
//! [Storage](store) keeps a build separate from the active index until it
//! has been committed and verified.

pub mod store;
mod tantivy_backend;

pub use tantivy_backend::build;

use crate::{chunk::chunks, discovery::Discovery, render::render, Chunk, ManPage};
use std::collections::HashMap;
use std::io;
use std::path::Path;

/// Counts for a completed ingestion pass. Discovery issues are recorded
/// separately in [`Discovery::issues`].
#[derive(Debug, Default)]
pub struct IngestStats {
    /// Sources that contributed at least one passage.
    pub pages: usize,
    /// Passages accepted by the writer.
    pub chunks: usize,
    /// Sources that could not be rendered.
    pub skipped: usize,
}

/// Send each chunk and its alternate manual names to a fallible writer.
///
/// Aliases borrow metadata from the scan and never contribute duplicate
/// bodies. Only the current source's rendered text is kept in memory.
/// Individual render failures go to `warn`. A writer error stops ingestion
/// immediately, and an empty build is an error even if discovery succeeded.
pub fn ingest(
    scan: &Discovery,
    mut write: impl FnMut(&Chunk<'_>, &[&ManPage]) -> io::Result<()>,
    mut warn: impl FnMut(io::Error),
) -> io::Result<IngestStats> {
    let mut aliases: HashMap<&Path, Vec<&ManPage>> = HashMap::new();
    for alias in &scan.aliases {
        aliases
            .entry(&alias.target_path)
            .or_default()
            .push(&alias.page);
    }

    let mut stats = IngestStats::default();
    for page in &scan.pages {
        let text = match render(page) {
            Ok(text) => text,
            Err(error) => {
                warn(error);
                stats.skipped += 1;
                continue;
            }
        };
        let names = aliases
            .get(page.source_path.as_path())
            .map_or(&[][..], Vec::as_slice);
        for chunk in chunks(page, &text) {
            write(&chunk, names)?;
            stats.chunks += 1;
            if chunk.ordinal == 0 {
                stats.pages += 1;
            }
        }
    }
    if stats.chunks == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "no manual passages to index",
        ));
    }
    Ok(stats)
}
