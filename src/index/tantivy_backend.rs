//! One on-disk Tantivy document per passage.
mod snapshot;
use super::{
    ingest, refresh,
    store::{self, BuildLock, Staging},
    IngestStats,
};
use crate::{discovery, Chunk, ManPage};
pub use snapshot::IndexStatus;
use snapshot::Snapshot;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use tantivy::schema::{Field, Schema, INDEXED, STORED, STRING, TEXT};
use tantivy::{Index, TantivyDocument, Term};

const SCHEMA_VERSION: &str = "manrag-v1";
const WRITER_BYTES: usize = 32 * 1024 * 1024;

pub(crate) struct Fields {
    pub name: Field,
    pub section: Field,
    pub heading: Field,
    pub content: Field,
    pub path: Field,
    pub locale: Field,
    pub id: Field,
    ordinal: Field,
    fingerprint: Field,
    pub options: Field,
    pub alias: Field,
    pub alias_with_section: Field,
}

pub(crate) fn open_searcher(data: &Path) -> io::Result<(tantivy::Searcher, Fields)> {
    let path = store::current(data)?;
    let (fields, schema) = Fields::schema();
    let (searcher, _) = Snapshot::reader(&path, &schema)?;
    Ok((searcher, fields))
}

impl Fields {
    fn schema() -> (Self, Schema) {
        let mut builder = Schema::builder();
        let fields = Self {
            name: builder.add_text_field("page_name", STRING | STORED),
            section: builder.add_text_field("manual_section", STRING | STORED),
            heading: builder.add_text_field("heading", TEXT | STORED),
            content: builder.add_text_field("content", TEXT | STORED),
            path: builder.add_bytes_field("source_path", INDEXED | STORED),
            locale: builder.add_text_field("locale", STRING | STORED),
            id: builder.add_text_field("chunk_id", STRING | STORED),
            ordinal: builder.add_u64_field("ordinal", STORED),
            fingerprint: builder.add_text_field("source_fingerprint", STORED),
            options: builder.add_text_field("options", STRING | STORED),
            alias: builder.add_text_field("alias", STRING | STORED),
            alias_with_section: builder.add_text_field("alias_with_section", STRING | STORED),
        };
        (fields, builder.build())
    }

    fn document(&self, chunk: &Chunk<'_>, aliases: &[&ManPage]) -> TantivyDocument {
        let page = chunk.page;
        let mut doc = TantivyDocument::default();
        doc.add_text(self.name, &page.page_name);
        doc.add_text(self.section, &page.manual_section);
        doc.add_text(self.heading, &chunk.heading);
        doc.add_text(self.content, &chunk.content);
        doc.add_bytes(self.path, page.source_path.as_os_str().as_bytes());
        if let Some(locale) = &page.locale {
            doc.add_text(self.locale, locale);
        }
        doc.add_text(self.id, &chunk.chunk_id);
        doc.add_u64(self.ordinal, chunk.ordinal as u64);
        doc.add_text(self.fingerprint, &page.source_fingerprint);
        for option in &chunk.options {
            doc.add_text(self.options, option);
        }
        for alias in aliases {
            doc.add_text(self.alias, &alias.page_name);
            doc.add_text(self.alias_with_section, refresh::qualified(alias));
        }
        doc
    }
}

/// Read committed counts and the last refresh time without invoking man-db.
///
/// An M1.5 index has no refresh timestamp until its first incremental commit.
pub fn status(data: &Path) -> io::Result<IndexStatus> {
    let path = store::current(data)?;
    let (fields, schema) = Fields::schema();
    Ok(Snapshot::open(&path, &fields, &schema, false)?.status)
}

/// Build or refresh the local index with one worker and a 32 MiB writer budget.
///
/// With `rebuild` set, create a separate generation and publish it only after
/// verification. Otherwise reuse unchanged sources and retain stale evidence
/// on individual render failures. Scan and rendering warnings go to `warn`.
///
/// ```no_run
/// use manrag::index::{build, store};
///
/// let data = store::default_data_dir()?;
/// let stats = build(&data, false, |warning| eprintln!("{warning}"))?;
/// println!("{} passages in {:?}", stats.chunks, store::current(&data)?);
/// # Ok::<(), std::io::Error>(())
/// ```
pub fn build(
    data: &Path,
    rebuild: bool,
    mut warn: impl FnMut(io::Error),
) -> io::Result<IngestStats> {
    let lock = BuildLock::acquire(data)?;
    let (fields, schema) = Fields::schema();
    if let Some(path) = lock.previous.as_deref().filter(|_| !rebuild) {
        let snapshot = Snapshot::open(path, &fields, &schema, true).map_err(|e| {
            io::Error::new(
                e.kind(),
                format!("cannot refresh index: {e}. Try index --rebuild"),
            )
        })?;
        return update(
            path,
            snapshot.index,
            &fields,
            &schema,
            Some(snapshot.sources),
            &mut warn,
        );
    }
    let staging = Staging::with_lock(lock)?;
    let index = Index::create_in_dir(staging.path(), schema.clone()).map_err(io::Error::other)?;
    let stats = update(staging.path(), index, &fields, &schema, None, &mut warn)?;
    staging.publish()?;
    Ok(stats)
}

fn update(
    path: &Path,
    index: Index,
    fields: &Fields,
    schema: &Schema,
    previous: Option<refresh::Sources>,
    warn: &mut impl FnMut(io::Error),
) -> io::Result<IngestStats> {
    let scan = discovery::discover()?;
    for issue in &scan.issues {
        warn(io::Error::new(
            issue.error.kind(),
            format!("{:?}: {}", issue.path, issue.error),
        ));
    }
    let mut writer = index
        .writer_with_num_threads::<TantivyDocument>(1, WRITER_BYTES)
        .map_err(io::Error::other)?;
    let write = |chunk: &Chunk<'_>, names: &[&ManPage]| {
        writer
            .add_document(fields.document(chunk, names))
            .map_err(io::Error::other)?;
        Ok(())
    };
    let stats = if let Some(previous) = previous {
        refresh::apply(
            &scan,
            previous,
            |path| {
                writer.delete_term(Term::from_field_bytes(
                    fields.path,
                    path.as_os_str().as_bytes(),
                ));
            },
            write,
            warn,
        )?
    } else {
        ingest(&scan, write, warn)?
    };
    let mut commit = writer.prepare_commit().map_err(io::Error::other)?;
    let expected = IndexStatus::new(path, stats)?;
    commit.set_payload(&serde_json::to_string(&expected)?);
    commit.commit().map_err(io::Error::other)?;
    writer.wait_merging_threads().map_err(io::Error::other)?;
    drop(index);
    let reopened = Snapshot::open(path, fields, schema, false)?;
    if reopened.status != expected {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "index verification failed",
        ));
    }
    Ok(expected.stats)
}
