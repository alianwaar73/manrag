# Changelog

## 0.1.0 (unreleased)

First planned GitHub source release for Linux on x86_64. See the [release checklist](docs/RELEASING.md).

### Added

- Inspect manual tools with `doctor`, open a specific manual with `page` and search descriptions with `find`.
- Build, refresh, inspect and rebuild a private local Tantivy index. Preserve separate providers, translations, aliases and manual sections.
- Retrieve passages with heading, source path and stable chunk ID using `search`. Match option spellings exactly, including case.

### Fixed

- Release the index writer lock promptly even when another process still has a copy of the directory handle.

### Compatibility

- The existing `manrag-v1` index is supported. Run `manrag index` to refresh local evidence after package changes.
- Retrieval uses installed manuals and runs offline. Answer generation is outside this release.
