use std::path::PathBuf;

/// One installed manual source. Different providers can supply the same name and section.
#[derive(Debug, PartialEq, Eq)]
pub struct ManPage {
    /// Page name without the section or compression suffix, e.g. `printf`.
    pub page_name: String,
    /// Manual section, including any suffix such as the `p` in `3p`.
    pub manual_section: String,
    /// Filesystem path identifying the installed source.
    pub source_path: PathBuf,
    /// Locale of a translated manual, or `None` for an unlocalized source.
    pub locale: Option<String>,
    /// Opaque filesystem metadata fingerprint. Compare for equality only.
    /// This is a change hint, not a content hash or a chunk ID.
    pub source_fingerprint: String,
}

/// A normalized passage that borrows its source metadata during ingestion.
#[derive(Debug, PartialEq, Eq)]
pub struct Chunk<'page> {
    /// Shared provenance for every passage from this source.
    pub page: &'page ManPage,
    /// Section heading in the rendered text, e.g. `OPTIONS`.
    pub heading: String,
    /// Zero-based position of this passage within its page.
    pub ordinal: usize,
    /// Plain text of the passage, including any option descriptions.
    pub content: String,
    /// Literal option spellings, preserving case and leading hyphens.
    pub options: Vec<String>,
    /// Stable citation identifier for this passage across unchanged builds.
    pub chunk_id: String,
}
