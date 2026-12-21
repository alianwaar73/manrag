[Project wiki](README.md) / [Tantivy guide](Tantivy.md) / [X240 evaluation](Evaluation.md)

# M1 implementation plan

**Stage:** In progress · **Next:** M1.3 · **Target:** Offline retrieval on the ThinkPad X240

M1 should let someone ask `manrag search 'what does -r do for grep?'` and inspect the passage that explains the flag. Every result needs a manual name and section, heading, source path and stable chunk ID. Answer generation belongs to M2.

The [M1 task](../CODEX_TASK_01.md) defines the deliverables. This page tracks the proposed sequence. Check off an increment after verifying its completion criteria and link the commit or pull request beside it.

## Progress

- [x] [M1.1 · CLI boundaries and data types](#m11-cli-boundaries-and-data-types)
- [x] [M1.2 · Discovery and aliases](#m12-discovery-and-aliases)
- [ ] [M1.3 · Rendering and normalization](#m13-rendering-and-normalization)
- [ ] [M1.4 · Section and option chunks](#m14-section-and-option-chunks)
- [ ] [M1.5 · Persistent Tantivy index](#m15-persistent-tantivy-index)
- [ ] [M1.6 · Incremental updates and status](#m16-incremental-updates-and-status)
- [ ] [M1.7 · Ranked search and evaluation](#m17-ranked-search-and-evaluation)

## M1.1 CLI boundaries and data types

**Verified locally on 21 December 2026** in the `m1-retrieval-engine` working tree. Pushed as [3402f8e](https://github.com/alianwaar73/manrag/commit/3402f8e12b580527383d871eaff89df826f9fadd).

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

**Verified locally on 21 December 2026** in the `m1-retrieval-engine` working tree. The implementation is pending commit.

Use `manrag::discovery::discover()` to scan installed roots from `manpath`. Use `discover_in(roots)` for a controlled tree. Both return source metadata in deterministic path order. The installed scan can also fail before traversal if `manpath` fails.

| Collection | Meaning |
| --- | --- |
| `pages` | Distinct installed sources with section, provider path, optional locale and a filesystem metadata fingerprint |
| `aliases` | Alternate names and paths linked to their final discovered source |
| `issues` | Paths that could not be read or resolved. Check these before inferring a deletion in M1.6. |

**Rust concept.** The return type `io::Result<Discovery>` distinguishes failure to obtain roots from a completed scan. The `?` operator propagates the first kind of error. A failed directory or broken alias goes into `issues` so other roots can still contribute results.

### Verify M1.2 locally

```bash
cargo run --example discover -- printf
cargo test --test discovery
cargo test --doc
cargo doc --no-deps --open
```

The read-only example prints source, alias and issue counts, followed by paths matching the supplied name. Diagnostics go to standard error. In the generated documentation, open **manrag → discovery → discover_in** for a tested example that uses a temporary manual tree. The `discover` example is compiled without running a system scan during documentation tests.

The seven integration tests exercise equivalent roots, sections, provider collisions, locales, gzip and xz, mixed symlink and roff chains, invalid names, malformed input, cycles and incomplete scans. The tests use the local `gzip` and `xz` programs. Formatting, Clippy with warnings denied, all 20 tests including documentation examples, and the documentation build passed.

### Scan measurements and limits

Three consecutive release runs on the X240 returned 10,390 sources, 3,675 aliases and 15 unresolved entries each. Elapsed times were 0.81, 0.82 and 0.81 seconds. The highest reported peak RSS was 8,368 KiB. These measurements cover discovery only, with the filesystem cache left in place. Broken links and targets outside the discovered set were reported and skipped.

The scan retains metadata in memory. It checks standalone roff `.so` redirects up to 512 bytes on disk, reading at most 4 KiB of decoded text plus a sentinel byte. This avoids starting a decoder for every installed page. Larger candidates are treated as ordinary sources. A missing decoder for a small compressed candidate produces a scan issue. File aliases must resolve to another discovered source. Directory symlinks below the roots are skipped. Rendering and normalization are scheduled for M1.3.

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
