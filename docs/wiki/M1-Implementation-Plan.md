[Project wiki](README.md) / [Tantivy guide](Tantivy.md) / [X240 evaluation](Evaluation.md)

# M1 implementation plan

**Stage:** In progress · **Next:** M1.2 · **Target:** Offline retrieval on the ThinkPad X240

M1 should let someone ask `manrag search 'what does -r do for grep?'` and inspect the passage that explains the flag. Every result needs a manual name and section, heading, source path and stable chunk ID. Answer generation belongs to M2.

The [M1 task](../CODEX_TASK_01.md) defines the deliverables. This page tracks the proposed sequence. Check off an increment after verifying its completion criteria and link the commit or pull request beside it.

## Progress

- [x] [M1.1 · CLI boundaries and data types](#m11-cli-boundaries-and-data-types)
- [ ] [M1.2 · Discovery and aliases](#m12-discovery-and-aliases)
- [ ] [M1.3 · Rendering and normalization](#m13-rendering-and-normalization)
- [ ] [M1.4 · Section and option chunks](#m14-section-and-option-chunks)
- [ ] [M1.5 · Persistent Tantivy index](#m15-persistent-tantivy-index)
- [ ] [M1.6 · Incremental updates and status](#m16-incremental-updates-and-status)
- [ ] [M1.7 · Ranked search and evaluation](#m17-ranked-search-and-evaluation)

## M1.1 CLI boundaries and data types

**Verified locally on 21 December 2026** in the `m1-retrieval-engine` working tree. The implementation is pending commit.

The executable parses arguments in `src/cli.rs`, dispatches commands and reports failures in `src/main.rs`, and runs the existing man-db commands in `src/commands.rs`. The public library in `src/lib.rs` exposes `ManPage` and `Chunk` from `src/man.rs` for the ingestion pipeline and integration tests.

**Rust concept.** A `ManPage` owns the source path, name, manual section, optional locale and fingerprint. Each `Chunk<'page>` borrows that page through `&'page ManPage`. The lifetime tells the compiler that the passage can only be used while the page is alive. Multiple chunks share the same metadata and each keeps its own heading, ordinal, text, literal options and citation ID.

The tests supply synthetic IDs and fingerprints. Generating stable IDs and detecting changes belong to M1.4 and M1.6 respectively.

### Verify M1.1 locally

From the implementation checkout containing `tests/cli.rs` and `tests/metadata.rs`, run the following commands.

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

All three checks passed. The 10 tests include two identifier tests, six CLI tests and two metadata tests. The CLI tests run the executable against controlled replacements for `man`, `apropos` and `manpath`. They cover missing tools, unsafe names and sections, argument boundaries and subprocess failures. The metadata tests cover section and provider collisions, locales and shared provenance.

To try the installed tools directly, run these commands.

```bash
cargo run -- doctor
cargo run -- page --section 5 passwd
cargo run -- find 'network'
```

The output, diagnostics and exit codes matched the pre-refactor CLI in 11 local comparisons. The available commands are still `doctor`, `page` and `find`.

## M1.2 Discovery and aliases

Read roots from `manpath` in production and accept temporary roots in tests. Deduplicate equivalent roots, walk readable source directories and parse names, sections, locales and compression suffixes. Retain distinct provider paths. Preserve alias names for lookup while avoiding duplicate passages. Detect cycles, missing targets and paths that escape permitted roots. Include both symlinks and roff `.so` aliases in the fixtures.

**Rust concept.** An iterator can yield one candidate at a time. A `Result` lets the caller distinguish a failed scan from a successfully scanned empty directory. That distinction matters when deleting stale entries in M1.6.

**Done when** synthetic trees produce the expected identities and aliases across repeated scans, including dotted names, section suffixes such as `3p`, duplicate roots and compressed sources.

## M1.3 Rendering and normalization

Render each discovered source by path using the local formatter. Pass arguments separately through `std::process::Command`, with option termination before the path. Bound captured output and report failures with the source path. Treat all input and rendered text as untrusted data.

Keep text cleanup independent of process execution. Strip overstrikes, terminal controls and repeated headers or footers while retaining indentation, Unicode, headings and the spelling of flags.

**Rust concept.** A child process emits bytes. Decode them deliberately at the rendering boundary so the normalizer can work with a borrowed `&str` and return clean text.

**Done when** fixtures cover a missing formatter, empty and malformed input, oversized output, compressed pages, malicious filenames, Unicode and long options. Verify that no shell command runs from a filename or page body.

## M1.4 Section and option chunks

Group text by heading and keep option definitions with their descriptions. Split long passages at paragraph or line boundaries, with a safe fallback for long unbroken text. Start with a 2–4 KiB target and measure its effect on retrieval. Preserve text from pages with unusual or missing headings.

Derive stable IDs from the canonical source path, section, heading, chunk ordinal and normalized content. Document the hash and field encoding so IDs can be reproduced across processes.

**Rust concept.** An enum can represent the parser's current context, such as a paragraph or option block. Pattern matching makes the transitions testable. UTF-8 strings must be split at character boundaries.

**Done when** identical input yields identical chunks and IDs across runs, long blocks remain bounded and tests distinguish `-r`, `-R` and `--recursive`.

## M1.5 Persistent Tantivy index

Validate a current Tantivy release against the Rust toolchain and the X240. Inspect enabled features, dependency count, clean build time and peak memory before pinning the release. Stop and report incompatible APIs or unexpectedly high costs. Record the decision in ADR 0002 and commit `Cargo.lock`.

Implement `manrag index` and `manrag index --rebuild`. Write one document per chunk using the [proposed schema](Tantivy.md#proposed-schema). Use a private directory under `$XDG_DATA_HOME/manrag`, falling back to `~/.local/share/manrag`. Allow an isolated test directory. Build a replacement index separately and publish it only after a successful commit and reopen.

**Rust concept.** Scope determines when buffers and writer handles are released. Treat a successful explicit commit as the point at which indexed changes become available to readers.

**Done when** a second process can reopen a fixture index and retrieve a known chunk with all citation fields. A failed rebuild must leave the previous index usable.

## M1.6 Incremental updates and status

Use source fingerprints to skip unchanged pages. Replace all chunks belonging to an updated source, refresh dependent aliases, and remove deleted sources only after a successful scan of their directory. Keep freshness metadata consistent with committed index contents. Report skipped or stale sources when rendering fails.

Add `manrag status` with index location, schema version, page and chunk counts, and last successful refresh. Explain recovery from a missing, corrupt or incompatible index.

**Rust concept.** Explicit error variants allow the caller to distinguish a missing source from a permissions error and choose the correct recovery action.

**Done when** a second unchanged run renders zero pages, a single update leaves no old chunks, and tests cover deletion, partial scans, interruptions, lock contention and retries.

## M1.7 Ranked search and evaluation

Implement `manrag search` against the committed index. Combine BM25 with exact command, section and option matches. Group duplicate evidence, extract concise snippets and display the full citation. Handle empty queries, absent indexes and searches with no relevant evidence.

**Rust concept.** Separate the search result type from terminal formatting. Tests can then check the order, contents and citations of hits without depending on whitespace.

**Done when** the [offline evaluation](Evaluation.md) finds useful evidence for at least 8 of 10 cases and records resource measurements and citation checks.

## Checks for every increment

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Record failures and open questions alongside the relevant increment. Keep synthetic fixtures in Git and generated indexes and installed manual bodies outside the repository.
