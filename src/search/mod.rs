//! Offline BM25 retrieval from an existing local index.

mod query;
mod snippet;

use crate::index::{open_searcher, Fields};
use query::{invalid, Request};
use std::collections::HashSet;
use std::ffi::OsString;
use std::io;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use tantivy::{
    collector::TopDocs,
    schema::{Field, Value},
    Searcher, TantivyDocument,
};

/// One passage with the provenance needed to inspect the original manual.
#[derive(Debug)]
pub struct SearchHit {
    /// Canonical provider name, including when matched via an alias.
    pub page_name: String,
    /// Manual section including any suffix.
    pub manual_section: String,
    /// Alternate name and section that matched the query, if applicable.
    pub matched_alias: Option<String>,
    /// Heading of the passage.
    pub heading: String,
    /// Absolute source path as stored by discovery.
    pub source_path: PathBuf,
    /// Translation locale, if any.
    pub locale: Option<String>,
    /// Stable passage ID independent of the Tantivy document address.
    pub chunk_id: String,
    /// Bounded extract from the stored manual, with whitespace collapsed.
    pub snippet: String,
    /// Relative ranking score within this query, not a probability.
    pub score: f32,
}

/// Rank local evidence without scanning, rendering or modifying manuals.
///
/// Accepts plain words, literal options and references such as `printf(3)`.
/// Multiple references alternate in the output. Returns an empty vector when
/// nothing matches. An empty query, an invalid limit or an unreadable index
/// returns an error.
///
/// ```no_run
/// let data = manrag::index::store::default_data_dir()?;
/// for hit in manrag::search::search(&data, "grep -r", 5)? {
///     println!("{}({}) > {} {:?} {}", hit.page_name, hit.manual_section,
///         hit.heading, hit.source_path, hit.chunk_id);
/// }
/// # Ok::<(), std::io::Error>(())
/// ```
pub fn search(data: &Path, query: &str, limit: usize) -> io::Result<Vec<SearchHit>> {
    if !(1..=20).contains(&limit) {
        return Err(invalid("result limit must be between 1 and 20"));
    }
    if query.trim().is_empty() || query.len() > 512 {
        return Err(invalid("enter a nonempty query of at most 512 bytes"));
    }
    let (reader, fields) = open_searcher(data)?;
    let request = Request::parse(query, &reader, &fields)?;
    let mut groups = Vec::new();
    if request.refs.is_empty() {
        groups.push(ranked(&reader, &fields, &request, None, limit)?);
    } else {
        for reference in &request.refs {
            groups.push(ranked(&reader, &fields, &request, Some(reference), limit)?);
        }
    }
    let mut hits = Vec::new();
    let mut seen = HashSet::new();
    for _ in 0..limit {
        for group in &mut groups {
            if let Some(hit) = group.next() {
                if seen.insert(hit.chunk_id.clone()) {
                    hits.push(hit);
                    if hits.len() == limit {
                        return Ok(hits);
                    }
                }
            }
        }
    }
    Ok(hits)
}

fn ranked(
    reader: &Searcher,
    f: &Fields,
    req: &Request,
    reference: Option<&(String, String)>,
    limit: usize,
) -> io::Result<std::vec::IntoIter<SearchHit>> {
    let query = req.query(f, reference);
    let top = reader
        .search(
            &query,
            &TopDocs::with_limit((limit * 4).max(20)).order_by_score(),
        )
        .map_err(io::Error::other)?;
    let mut hits = Vec::new();
    for (score, address) in top {
        let doc: TantivyDocument = reader.doc(address).map_err(io::Error::other)?;
        let string = |field: Field| {
            doc.get_first(field)
                .and_then(|v| v.as_str())
                .ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidData, "missing stored text field")
                })
        };
        let path = doc
            .get_first(f.path)
            .and_then(|v| v.as_bytes())
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "missing stored source path")
            })?;
        let locale = doc
            .get_first(f.locale)
            .and_then(|v| v.as_str())
            .map(str::to_owned);
        let matched_alias = doc
            .get_all(f.alias_with_section)
            .filter_map(|v| v.as_str())
            .find(|value| req.matches_alias(value))
            .map(str::to_owned);
        hits.push(SearchHit {
            page_name: string(f.name)?.into(),
            manual_section: string(f.section)?.into(),
            matched_alias,
            heading: string(f.heading)?.into(),
            source_path: OsString::from_vec(path.to_vec()).into(),
            score: if locale.is_some() { score * 0.7 } else { score },
            locale,
            chunk_id: string(f.id)?.into(),
            snippet: snippet::extract(string(f.content)?, req),
        });
    }
    hits.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.chunk_id.cmp(&b.chunk_id))
    });
    let mut seen = HashSet::new();
    hits.retain(|h| {
        seen.insert((
            h.page_name.clone(),
            h.manual_section.clone(),
            h.heading.clone(),
            h.snippet.clone(),
        ))
    });
    hits.truncate(limit);
    Ok(hits.into_iter())
}
