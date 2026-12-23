[Project wiki](README.md) / [Tantivy guide](Tantivy.md) / [X240 evaluation](Evaluation.md)

# M1 implementation plan

**Stage:** Locally verified · **Next:** M1 review and release checks · **Target:** Offline retrieval on the ThinkPad X240

M1 should let someone ask `manrag search 'what does -r do for grep?'` and inspect the passage that explains the flag. Every result needs a manual name and section, heading, source path and stable chunk ID. Answer generation belongs to M2.

The [M1 task](../CODEX_TASK_01.md) defines the deliverables. This page tracks the proposed sequence. Check off an increment after verifying its completion criteria and link the commit or pull request beside it.

## Progress

- [x] [M1.1 · CLI boundaries and data types](#m11-cli-boundaries-and-data-types)
- [x] [M1.2 · Discovery and aliases](#m12-discovery-and-aliases)
- [x] [M1.3 · Rendering and normalization](#m13-rendering-and-normalization)
- [x] [M1.4 · Section and option chunks](#m14-section-and-option-chunks) · [`adc43be`](https://github.com/alianwaar73/manrag/commit/adc43bea4d188b03201cae65de6358c27a81b927)
- [x] [M1.5 · Persistent Tantivy index](#m15-persistent-tantivy-index) · [`d3cee95`](https://github.com/alianwaar73/manrag/commit/d3cee959a182ab2902706eedb48ff18271ad5d15)
- [x] [M1.6 · Incremental updates and status](#m16-incremental-updates-and-status) · [`04c0b71`](https://github.com/alianwaar73/manrag/commit/04c0b716463f4d710fc9dcbe440914913b42efc5)
- [x] [M1.7 · Ranked search and evaluation](#m17-ranked-search-and-evaluation)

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

**Verified locally on 22 December 2026** in the `m1-retrieval-engine` checkout. [Rust CI](https://github.com/alianwaar73/manrag/actions/runs/51063841325) passed on the M1.5 push [`d3cee95`](https://github.com/alianwaar73/manrag/commit/d3cee959a182ab2902706eedb48ff18271ad5d15).

The CLI streams discovered passages to Tantivy 0.27.0 with one indexing thread and a 32 MiB writer budget. Each passage becomes a document with [stored evidence and exact metadata](Tantivy.md#index-schema). Files live under `$XDG_DATA_HOME/manrag/index` or `~/.local/share/manrag/index`. Use `--data-dir DIR` for an isolated run. M1.6 extends this command to refresh existing indexes.

**Rust concept.** A build owns a private staging directory and writer lock. Returning early with `?` drops those resources and removes the unfinished build. An explicit Tantivy commit persists the passages and schema version. Once the writer is gone, a new reader checks the schema, version and document count. Renaming a symlink then publishes the verified generation.

### Verify M1.5 locally

With the locked dependencies cached, run these commands one at a time on the X240.

```bash
cargo test --locked --offline --test index_cli -- --test-threads=1 --nocapture
cargo doc --locked --offline --no-deps --open
```

The CLI runs in a child process. The parent reopens the index and retrieves the synthetic `demo(1)` passage under `OPTIONS`. The checks verify the citation, case-sensitive flags, aliases, prose lookup and continued access after a failed rebuild. The temporary path and chunk ID vary between runs. See [build and runtime measurements](Evaluation.md).

## M1.6 Incremental updates and status

**Verified locally on 23 December 2026.** All 55 tests passed, including six rustdoc examples. Formatting, Clippy and the API documentation build passed. [Rust CI](https://github.com/alianwaar73/manrag/actions/runs/51336354283) passed on the M1.6 push [`04c0b71`](https://github.com/alianwaar73/manrag/commit/04c0b716463f4d710fc9dcbe440914913b42efc5).

Run `manrag index` after a package change. The writer compares each source's path, metadata fingerprint, locale and resolved aliases with the committed documents. It replaces a changed page's chunks together. It removes a missing source only after enumerating its section directory successfully. An unreadable directory or a failed render can leave stale evidence, which the next scan retries.

Run `manrag status` to inspect the index location, schema, page and passage counts, UTC commit time, and skipped or stale sources. Status reads the last commit. It cannot discover changes made since then. An M1.5 index gains a timestamp on the next refresh.

**Rust concept.** `Option` distinguishes a missing old version from one that can be retained. `Result` lets a render error trigger a warning and retry while a writer error aborts the operation. The writer lock is released when its owner leaves scope.

### Verify M1.6 locally

With dependencies cached, run the following commands separately.

```bash
cargo test --locked --offline --test refresh -- --test-threads=1
cargo test --locked --offline --test index_cli -- --test-threads=1 --nocapture
```

The [X240 checks](Evaluation.md) measured zero renders on the unchanged pass and one render on a single update. Tests cover deletion, alias changes, incomplete scans, interruption before commit, competing writers, retries and legacy metadata.

For a missing index, run `manrag index`. If stale counts persist, check permissions and `manpath`. For corrupt or incompatible data, restore the intended manual roots and use `manrag index --rebuild`. Both commands accept a private `--data-dir DIR` outside Git.

## M1.7 Ranked search and evaluation

**Verified locally on 23 December 2026** in the working tree following [M1.6](https://github.com/alianwaar73/manrag/commit/04c0b716463f4d710fc9dcbe440914913b42efc5). The implementation commit and remote checks are pending.

Search uses a committed snapshot, [BM25 and literal filters](Tantivy.md#ranked-search-in-m17). It groups matching evidence, keeps citations and handles invalid queries, missing indexes and empty results separately. M1 adds no answer generation.

**Rust concept.** The library returns `Result<Vec<SearchHit>, io::Error>`. Each hit owns its excerpt and citation. A successful empty vector means no matching evidence. The CLI can format results independently of tests that check the order and fields.

### Verify M1.7 locally

With cached dependencies and an existing index, run these separately from the M1.7 checkout.

```bash
cargo test --locked --offline --test search -- --test-threads=1
cargo build --release --locked --offline --bin manrag --example evaluate
target/release/manrag search 'what does -r do for grep?'
target/release/manrag search --limit 2 'printf(1) printf(3)'
target/release/manrag search 'grep --manrag-nonexistent-option'
```

The [full-index run](Evaluation.md#m17-ranked-search-23-december-2026) cleared the exploratory target. Keep local JSON from `target/release/examples/evaluate` private because it contains source paths. The same version number may appear on older M1 development builds. Check `manrag search --help` after reinstalling.

### Release after review

The local changes include `docs/RELEASING.md` and `CHANGELOG.md`. Use MAJOR.MINOR.PATCH. During 0.x, use a patch release for compatible fixes and a minor release for features or breaking changes, including migration steps as needed. After 1.0, breaking changes require a new major release.

After the M1 PR and merged `main` checks pass, a maintainer can tag the reviewed merge as `v0.1.0`. Wait for tag checks, then publish the GitHub source release manually. The planned workflow only validates the tag and build.

## Checks for every increment

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Record failures and open questions alongside the relevant increment. Keep synthetic fixtures in Git and generated indexes and installed manual bodies outside the repository.
