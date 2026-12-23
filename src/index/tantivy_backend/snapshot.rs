//! Recover refresh inputs from the same committed snapshot used for search.
use super::{Fields, SCHEMA_VERSION};
use crate::index::{
    refresh::{Source, Sources},
    IngestStats,
};
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsStr,
    io,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tantivy::{
    schema::{IndexRecordOption, Schema, Value},
    DateTime, DocSet, Index, ReloadPolicy, Searcher, TantivyDocument, TERMINATED,
};

/// Published index and summary of its most recent successful commit.
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct IndexStatus {
    /// Resolved generation directory, determined at open time.
    #[serde(skip)]
    pub location: PathBuf,
    /// Version of the application schema.
    pub schema: String,
    /// UTC commit time. M1.5 did not record a timestamp.
    pub last_refresh: Option<String>,
    /// Live counts and work performed by the last index command.
    pub stats: IngestStats,
}

impl IndexStatus {
    pub(super) fn new(location: &Path, stats: IngestStats) -> io::Result<Self> {
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_secs();
        let now = DateTime::from_timestamp_secs(seconds as i64).into_utc();
        Ok(Self {
            location: location.into(),
            schema: SCHEMA_VERSION.into(),
            last_refresh: Some(format!(
                "{} {:02}:{:02}:{:02} UTC",
                now.date(),
                now.hour(),
                now.minute(),
                now.second()
            )),
            stats,
        })
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// A manual reader keeps one view of all live documents during inspection.
pub(super) struct Snapshot {
    pub index: Index,
    pub status: IndexStatus,
    pub sources: Sources,
}

impl Snapshot {
    // Search needs only the snapshot. Even an M1.5 index must not trigger
    // a walk of the source dictionary just to answer one query.
    pub fn reader(path: &Path, schema: &Schema) -> io::Result<(Searcher, Option<IndexStatus>)> {
        let index = Index::open_in_dir(path).map_err(io::Error::other)?;
        let meta = index.load_metas().map_err(io::Error::other)?;
        if &meta.schema != schema {
            return Err(invalid("incompatible index fields"));
        }
        let payload = meta
            .payload
            .as_deref()
            .ok_or_else(|| invalid("missing schema version"))?;
        let reader = index
            .reader_builder()
            .reload_policy(ReloadPolicy::Manual)
            .try_into()
            .map_err(io::Error::other)?;
        let searcher = reader.searcher();
        let chunks = searcher.num_docs() as usize;
        if payload == SCHEMA_VERSION {
            return Ok((searcher, None));
        }
        let mut status: IndexStatus =
            serde_json::from_str(payload).map_err(|_| invalid("invalid commit metadata"))?;
        status.location = path.into();
        if status.schema != SCHEMA_VERSION {
            return Err(invalid("incompatible schema version"));
        }
        if status.stats.chunks != chunks || status.stats.pages > chunks {
            return Err(invalid("committed page or chunk count mismatch"));
        }
        Ok((searcher, Some(status)))
    }

    pub fn open(path: &Path, fields: &Fields, schema: &Schema, refresh: bool) -> io::Result<Self> {
        let (searcher, status) = Self::reader(path, schema)?;
        // Legacy commits only carried a version tag. Recover their actual
        // counts without rendering any pages or changing the index.
        let sources = if refresh || status.is_none() {
            live_sources(&searcher, fields)?
        } else {
            Sources::new()
        };
        let status = status.unwrap_or_else(|| IndexStatus {
            location: path.into(),
            schema: SCHEMA_VERSION.into(),
            last_refresh: None,
            stats: IngestStats {
                pages: sources.len(),
                chunks: searcher.num_docs() as usize,
                ..Default::default()
            },
        });
        if refresh && status.stats.pages != sources.len() {
            return Err(invalid("committed page or chunk count mismatch"));
        }
        Ok(Self {
            index: searcher.index().clone(),
            status,
            sources,
        })
    }
}

// Each path term points to that provider's chunks. Read only one stored
// passage per path, even if a long manual spans several segments.
fn live_sources(searcher: &Searcher, fields: &Fields) -> io::Result<Sources> {
    let mut sources = Sources::new();
    let mut total = 0u64;
    for segment in searcher.segment_readers() {
        let inverted = segment
            .inverted_index(fields.path)
            .map_err(io::Error::other)?;
        let mut terms = inverted.terms().stream()?;
        let store = segment.get_store_reader(1)?;
        while let Some((raw_path, info)) = terms.next() {
            let path = Path::new(OsStr::from_bytes(raw_path));
            let mut docs = inverted.read_postings_from_terminfo(info, IndexRecordOption::Basic)?;
            let mut count = 0;
            let mut first = None;
            while docs.doc() != TERMINATED {
                if !segment.is_deleted(docs.doc()) {
                    first.get_or_insert(docs.doc());
                    count += 1;
                }
                docs.advance();
            }
            let Some(doc_id) = first else { continue };
            total += count as u64;
            if let Some(source) = sources.get_mut(path) {
                source.chunks += count;
                continue;
            }
            let doc: TantivyDocument = store.get(doc_id).map_err(io::Error::other)?;
            let fingerprint = doc
                .get_first(fields.fingerprint)
                .and_then(|v| v.as_str())
                .ok_or_else(|| invalid("missing source fingerprint"))?
                .to_owned();
            let locale = doc
                .get_first(fields.locale)
                .and_then(|v| v.as_str())
                .map(str::to_owned);
            let aliases = doc
                .get_all(fields.alias_with_section)
                .map(|v| {
                    v.as_str()
                        .map(str::to_owned)
                        .ok_or_else(|| invalid("invalid alias"))
                })
                .collect::<io::Result<_>>()?;
            sources.insert(
                path.into(),
                Source {
                    fingerprint,
                    locale,
                    aliases,
                    chunks: count,
                },
            );
        }
    }
    if total != searcher.num_docs() {
        return Err(invalid("missing or duplicate source paths"));
    }
    Ok(sources)
}
