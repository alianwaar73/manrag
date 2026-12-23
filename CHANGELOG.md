# Changelog

## 0.1.0 — 2026-12-23

First source release for x86_64 Linux, tested on Ubuntu 26.04. [Install from source](README.md#install-manrag-010) and see the [X240 evaluation](docs/EVALUATION.md).

### Added

- Inspect manual tools with `doctor`, open a specific manual with `page` and search descriptions with `find`.
- Build, refresh, inspect and rebuild a private local Tantivy index. Preserve separate providers, translations, aliases and manual sections.
- Retrieve passages with heading, source path and stable chunk ID using `search`. Match option spellings exactly, including case.

### Fixed

- Release the index writer lock promptly even when another process still has a copy of the directory handle.

### Compatibility

- The existing `manrag-v1` index is supported. Run `manrag index` to refresh local evidence after package changes.
- Retrieval uses installed manuals and runs offline. Answer generation is outside this release.
- To replace a development build that already reports 0.1.0, add `--force` to `cargo install --path . --locked` in the tagged checkout.

### Known limitations

- Coverage depends on installed manuals and successful rendering. Check `manrag status` for skipped and stale pages.
- The English ranking vocabulary is limited. A missing option match does not establish whether a command supports that option.
