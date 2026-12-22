[Project wiki](README.md) / [Tantivy guide](Tantivy.md) / [X240 evaluation](Evaluation.md)

# M1 implementation plan

**Stage:** In progress · **Current:** M1.5 · **Target:** Offline retrieval on the ThinkPad X240

M1 should let someone ask `manrag search 'what does -r do for grep?'` and inspect the passage that explains the flag. Every result needs a manual name and section, heading, source path and stable chunk ID. Answer generation belongs to M2.

The [M1 task](../CODEX_TASK_01.md) defines the deliverables. This page tracks the proposed sequence. Check off an increment after verifying its completion criteria and link the commit or pull request beside it.

## Progress

- [x] [M1.1 · CLI boundaries and data types](#m11-cli-boundaries-and-data-types)
- [x] [M1.2 · Discovery and aliases](#m12-discovery-and-aliases)
- [x] [M1.3 · Rendering and normalization](#m13-rendering-and-normalization)
- [x] [M1.4 · Section and option chunks](#m14-section-and-option-chunks) · [`adc43be`](https://github.com/alianwaar73/manrag/commit/adc43bea4d188b03201cae65de6358c27a81b927)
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

**Verified locally on 21 December 2026** in the `m1-retrieval-engine` working tree. Pushed as [f3674ac](https://github.com/alianwaar73/manrag/commit/f3674aca5ea16c4a6f76523796484876fc830dfa).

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

The scan retains metadata in memory. It checks standalone roff `.so` redirects up to 512 bytes on disk, reading at most 4 KiB of decoded text plus a sentinel byte. This avoids starting a decoder for every installed page. Larger candidates are treated as ordinary sources. A missing decoder for a small compressed candidate produces a scan issue. File aliases must resolve to another discovered source. Directory symlinks below the roots are skipped. An **alias** gives a manual another lookup name. A filesystem symlink points to another file. In **roff**, the typesetting language used for many manuals, the request `.so man1/real.1` includes another source. When that is the only substantive line, discovery treats the file as an alias and resolves it against the scanned sources.

**RSS** means resident set size, the portion of a process's memory currently in physical RAM. For the release runs, `/usr/bin/time -v target/release/examples/discover printf` reports elapsed time and maximum resident set size. The peak of 8,368 KiB is about 8.17 MiB. This figure does not sum all simultaneously running processes.

## M1.3 Rendering and normalization

**Verified locally on 21 December 2026** in the `m1-retrieval-engine` working tree. Pushed as [28d2768](https://github.com/alianwaar73/manrag/commit/28d2768407523c549c86f5008dd181abe83511a8).

The library takes one discovered source at a time. For an alias, pass the page at its resolved target path.

1. `render::render(&page)` checks the source path and uses `man -l -R UTF-8 -- PATH` to decode local roff, including compressed files.
2. Direct file includes and external-command requests are rejected. The checked bytes go to the formatter through standard input. The formatter uses an 88-column width, with automatic hyphenation and justification disabled.
3. `normalize::normalize(&text)` removes terminal sequences, overstrikes and matching page banners. It preserves indentation, Unicode, option spellings and paragraph boundaries.

**Rust concept.** The renderer borrows a `&ManPage` and returns an owned `String` inside `io::Result`. A writer thread feeds standard input while the caller drains output. Otherwise a full pipe in each direction could leave the two processes waiting for each other.

### Verify M1.3 locally

```bash
cargo run --example render -- grep 1
cargo run --example render -- printf 1
cargo run --example render -- printf 3
cargo test --test render --test normalize
cargo test --doc
cargo doc --no-deps --open
```

The example selects an unlocalized source, prints its path to standard error and writes the cleaned text to standard output. Open **manrag → normalize → normalize** in rustdoc for an executable cleanup example.

All 33 tests passed, including four rustdoc examples. Formatting, Clippy with warnings denied and the documentation build passed. Plain, gzip and xz versions of the synthetic fixture produced identical output. Eight installed pages were checked. Three release example runs on the X240 took 0.86–0.96 seconds with maximum reported RSS of 8,476 KiB. Each run included full discovery and rendering one page.

### Current limits

Each man-db stage has a 4 MiB output cap and a 10-second timeout, with a one-second grace period before forced termination. These limits bound captured output and time. Peak memory also includes buffers and child processes. The renderer requires Ubuntu's local `man` and `timeout` tools. It reports errors with the source path for unsupported input, including manuals that require embedded includes or lack a recognized man or mdoc title or heading. The direct request check recognizes a limited set of literal roff requests.

## M1.4 Section and option chunks

**Verified locally on 22 December 2026** in the `m1-retrieval-engine` working tree. The implementation is pending commit.

Pass the discovered source and normalized text to `manrag::chunk::chunks(&page, &text)`. The iterator yields passages in reading order. Each passage borrows its source and owns its heading, text, ordinal, exact option spellings and citation ID. A consumer can write each passage to an index as it arrives.

### Passage boundaries

Short uppercase headings at the left margin start a section. Before the first recognized heading, the label is `UNSECTIONED`. An option definition starts a new block. The chunker keeps its description together when possible and carries the option spellings into continuation chunks. Unusual headings and deeply indented option labels can be treated as prose.

Content is capped at 4,096 bytes. For longer blocks, the iterator looks for a paragraph break, a line break or whitespace in the second half of that window. If none is available, Rust's `floor_char_boundary` keeps the cut between complete UTF-8 characters.

ADR 0002 in the implementation branch documents the versioned FNV-1a-128 encoding. It uses raw source path bytes, manual section, heading, page-wide ordinal and normalized text. A fixed test vector checks reproducibility. Timestamp changes alone leave citations stable. A changed path or an inserted earlier passage can change IDs.

### Verify M1.4 locally

```bash
cargo run --example chunk -- grep 1
cargo run --example chunk -- grep 1 -r
cargo run --example chunk -- grep 1 -R
cargo test --test chunk
cargo doc --no-deps --open
```

The example lists citation metadata for the selected manual. Supply an exact flag to show its passage text. Two independent release runs on the X240 returned the same 68 IDs for `grep(1)`. The flags `-r` and `--recursive` selected the same chunk and `-R` selected a different one. The largest passage among six checked manuals was 4,092 bytes. The two full `grep(1)` runs took 0.87 and 0.89 seconds with peak RSS up to 8,392 KiB. These measurements include discovery, rendering and chunking.

### Pull requests and checks

M1 work accumulates on `m1-retrieval-engine`. The completed milestone goes into `main` via one PR before M2. [`3756b72`](https://github.com/alianwaar73/manrag/commit/3756b72645f8d1ec2fb7925455dc57e0008eeaea) added the [contribution guide](https://github.com/alianwaar73/manrag/blob/m1-retrieval-engine/CONTRIBUTING.md) and [Rust CI workflow](https://github.com/alianwaar73/manrag/blob/m1-retrieval-engine/.github/workflows/ci.yml). The [first hosted push run](https://github.com/alianwaar73/manrag/actions/runs/51050374134) passed on [`adc43be`](https://github.com/alianwaar73/manrag/commit/adc43bea4d188b03201cae65de6358c27a81b927). Verify the milestone PR and the merged `main` branch separately.

## M1.5 Persistent Tantivy index

**In progress.** Local tests cover streaming passages with aliases, private XDG storage, writer contention and preservation of the last generation on errors. The Tantivy dependency, CLI and cross-process lookup still need verification.

Validate a current Tantivy release against the Rust toolchain and the X240. Inspect enabled features, dependency count, clean build time and peak memory before pinning the release. Stop and report incompatible APIs or unexpectedly high costs. Record the decision in ADR 0003 and commit `Cargo.lock`.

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
