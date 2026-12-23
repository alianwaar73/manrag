//! Compare scan results with committed evidence before scheduling any deletions.

use super::IngestStats;
use crate::{chunk::chunks, discovery::Discovery, render::render, Chunk, ManPage};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

pub(super) type Sources = BTreeMap<PathBuf, Source>;

/// Small record shared by all live passages of one provider path.
pub(super) struct Source {
    pub fingerprint: String,
    pub locale: Option<String>,
    pub aliases: Vec<String>,
    pub chunks: usize,
}

pub(super) fn qualified(page: &ManPage) -> String {
    format!("{}({})", page.page_name, page.manual_section)
}

impl Source {
    fn matches(&self, page: &ManPage, names: &[&ManPage]) -> bool {
        self.fingerprint == page.source_fingerprint
            && self.locale == page.locale
            && self.aliases.len() == names.len()
            && self
                .aliases
                .iter()
                .zip(names)
                .all(|(stored, page)| *stored == qualified(page))
    }
}

pub(super) fn apply(
    scan: &Discovery,
    mut previous: Sources,
    mut remove: impl FnMut(&Path),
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
    let mut stats = IngestStats {
        issues: scan.issues.len(),
        ..Default::default()
    };
    for page in &scan.pages {
        let path = &page.source_path;
        let names = aliases.get(path.as_path()).map_or(&[][..], Vec::as_slice);
        let old = previous.remove(path);
        if let Some(source) = &old {
            if source.matches(page, names) {
                stats.unchanged += 1;
                stats.chunks += source.chunks;
                continue;
            }
        }

        // A failed replacement must leave the old fingerprint in Tantivy so
        // the next scan retries it. Wait for the first chunk before deleting.
        let text = match render(page) {
            Ok(text) => text,
            Err(error) => {
                stats.skipped += 1;
                if let Some(source) = old {
                    stats.stale += 1;
                    stats.chunks += source.chunks;
                    warn(io::Error::new(
                        error.kind(),
                        format!("{error} (kept stale version)"),
                    ));
                } else {
                    warn(error);
                }
                continue;
            }
        };
        for chunk in chunks(page, &text) {
            if chunk.ordinal == 0 {
                if old.is_some() {
                    remove(path);
                }
                stats.rendered += 1;
            }
            write(&chunk, names)?;
            stats.chunks += 1;
        }
    }

    // A narrower MANPATH or a failed listing is not evidence of deletion.
    let failed: HashSet<_> = scan.issues.iter().map(|issue| &issue.path).collect();
    for (path, source) in previous {
        if path
            .parent()
            .is_some_and(|dir| scan.scanned_sections.contains(dir))
            && !failed.contains(&path)
        {
            remove(&path);
            stats.removed += 1;
        } else {
            stats.stale += 1;
            stats.chunks += source.chunks;
        }
    }
    stats.pages = stats.rendered + stats.unchanged + stats.stale;
    Ok(stats)
}
