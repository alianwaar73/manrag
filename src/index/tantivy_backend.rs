//! One on-disk Tantivy document per passage.
use super::{ingest, store::Staging, IngestStats};
use crate::{discovery, Chunk, ManPage};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use tantivy::schema::{Field, Schema, INDEXED, STORED, STRING, TEXT};
use tantivy::{Index, ReloadPolicy, TantivyDocument};

const SCHEMA_VERSION: &str = "manrag-v1";
const WRITER_BYTES: usize = 32 * 1024 * 1024;

struct Fields {
    name: Field,
    section: Field,
    heading: Field,
    content: Field,
    path: Field,
    locale: Field,
    id: Field,
    ordinal: Field,
    fingerprint: Field,
    options: Field,
    alias: Field,
    alias_with_section: Field,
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
            doc.add_text(
                self.alias_with_section,
                format!("{}({})", alias.page_name, alias.manual_section),
            );
        }
        doc
    }
}

/// Build an index from manpath roots with one indexing thread and a 32 MiB
/// writer budget. Rendering, buffering and merging use additional memory.
///
/// Reports individual scan and rendering errors through `warn`. No usable
/// passages, a failed commit, or an unsuccessful reopen aborts publication.
/// Replacing a published index requires `rebuild`.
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
    let staging = Staging::begin(data, rebuild)?;
    let scan = discovery::discover()?;
    for issue in &scan.issues {
        warn(io::Error::new(
            issue.error.kind(),
            format!("{:?}: {}", issue.path, issue.error),
        ));
    }
    let (fields, schema) = Fields::schema();
    let stats = {
        let index =
            Index::create_in_dir(staging.path(), schema.clone()).map_err(io::Error::other)?;
        let mut writer = index
            .writer_with_num_threads::<TantivyDocument>(1, WRITER_BYTES)
            .map_err(io::Error::other)?;
        let stats = ingest(
            &scan,
            |chunk, names| {
                writer
                    .add_document(fields.document(chunk, names))
                    .map_err(io::Error::other)?;
                Ok(())
            },
            warn,
        )?;
        // Store the format version in the same commit as the passages.
        let mut commit = writer.prepare_commit().map_err(io::Error::other)?;
        commit.set_payload(SCHEMA_VERSION);
        commit.commit().map_err(io::Error::other)?;
        writer.wait_merging_threads().map_err(io::Error::other)?;
        stats
    };
    verify(staging.path(), &schema, stats.chunks)?;
    staging.publish()?;
    Ok(stats)
}

// Open a fresh snapshot after all writer handles have been released.
fn verify(path: &Path, schema: &Schema, chunks: usize) -> io::Result<()> {
    let index = Index::open_in_dir(path).map_err(io::Error::other)?;
    let meta = index.load_metas().map_err(io::Error::other)?;
    if meta.payload.as_deref() != Some(SCHEMA_VERSION) || &meta.schema != schema {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "index schema mismatch",
        ));
    }
    let reader = index
        .reader_builder()
        .reload_policy(ReloadPolicy::Manual)
        .try_into()
        .map_err(io::Error::other)?;
    let count = reader.searcher().num_docs();
    if count != chunks as u64 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("expected {chunks} indexed passages, found {count}"),
        ));
    }
    Ok(())
}
