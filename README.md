# manrag — Local Linux Man-page Assistant

**Project kickoff: 12 November 2026**  
**Version 0.1.0** brings offline ranked search with citations. [See the changelog](CHANGELOG.md) for compatibility and limitations.

`manrag` aims to explain installed Linux manual pages in natural language, fully offline at runtime, with auditable citations into the exact local manuals used. Designed first for an older Ubuntu laptop and ultimately as a publicly installable, production-grade Rust utility.

## Install manrag 0.1.0

On x86_64 Linux, start with [Rust, a build toolchain, Git and man-db](#ubuntu-2604-development-setup). The first build may need network access to fetch dependencies. Indexing and search run offline.

```bash
git clone --branch v0.1.0 --depth 1 https://github.com/alianwaar73/manrag.git manrag-0.1.0
cd manrag-0.1.0
cargo install --path . --locked -j 1
manrag doctor
manrag index
manrag search 'what does -r do for grep?'
```

Ensure Cargo's binary directory (typically `~/.cargo/bin`) is on your PATH. If replacing a development build labeled 0.1.0, add `--force` to the install command. Existing `manrag-v1` indexes remain compatible.

## Non-negotiable goals

- Linux man pages installed on the user's machine are the source of truth.
- Zero network access or telemetry required at runtime, including model inference.
- Core CLI and retrieval in Rust; avoid Python runtime dependencies.
- Fast retrieval works without an LLM; answer generation is an optional local capability.
- Include document name, section, heading, and source path in citations.
- Never present generated commands as safe to run without inspecting their effects.
- Package to be tested, documented, reproducible, and distributable under the MIT license.

## Available commands

```bash
manrag doctor                  # inspect man-db prerequisites
manrag page ls                 # inspect locally formatted ls(1)
manrag page --section 5 passwd # disambiguate a section
manrag find 'network'          # apropos description search (NOT RAG)
manrag index                   # build or refresh a local Tantivy index
manrag status                  # inspect the last committed index
manrag search 'grep -r'        # retrieve passages with citations
manrag index --rebuild         # replace it after checking the new index
```

`find` relies on system `apropos` and searches NAME/description metadata only. It is not semantic search. `page` relies on local `man` output and formatting, not a parsed document index.

### Indexing

The initial build formats installed manuals one at a time. It can take several minutes on a large installation. Run `manrag index` again after package changes. An unchanged scan renders zero pages. A changed source or alias updates its affected passages. A deleted file loses its passages only after a successful scan of its section directory.

`manrag status` reads the last commit without running man-db. It reports the active directory, schema version, page and chunk counts, UTC refresh time and warnings. The timestamp records a successful commit, which can include warnings. A skipped page failed to render. A stale page retains its previous evidence because its replacement failed or the source could not be checked. Fix the source or restore the manual path and rerun `manrag index`.

By default the index lives under `$XDG_DATA_HOME/manrag/index`, falling back to `~/.local/share/manrag/index`. Use the same `--data-dir DIR` on `index`, `status` and `search` to override the manrag data directory. Choose a private directory outside Git and the system manual tree.

| Situation | Action |
| --- | --- |
| Missing index or unknown M1.5 timestamp | Run `manrag index`. Existing M1.5 passages can be reused. |
| Another writer is active | Wait for it to finish and retry. |
| Damaged Tantivy data, incompatible schema or intentionally retired manual roots | Check permissions and `manpath`, then run `manrag index --rebuild`. |

A rebuild includes only the current scan and temporarily needs disk space for two indexes. If it fails or produces no passages, the previous generation stays active. An incremental refresh can remove the last page when its directory is still present and empty.

### Searching installed manuals

Run `manrag index` once before searching. An existing M1.6 index works as it is.

```bash
manrag search 'find files modified recently'
manrag search 'what does -r do for grep?'
manrag search --limit 2 'printf(1) printf(3)'
manrag search -- '-R'
```

Each result shows an excerpt, manual name and section, heading, source path and stable chunk ID. Aliases point to the provider manual. Use `manrag page --section 3 printf` to inspect a full manual. Refresh the index after package changes.

Search ranks words using BM25 and favors matching manual names. Use `name(section)` to restrict the source. Literal options are case-sensitive. Multiple options match any one of them. Use `--` before a query that starts with a hyphen. The default limit is five passages, adjustable from 1 to 20.

An empty result exits successfully. Missing evidence can reflect an unindexed option or skipped page. It cannot establish whether a tool supports a flag. An invalid query or unreadable index exits with an error.

## Ubuntu 26.04 development setup

```bash
sudo apt update
sudo apt install -y cargo rustc rustfmt rust-clippy git build-essential man-db
cargo --version
rustc --version
man --version
```

If a separate Rust toolchain is already installed through rustup, prefer retaining one clear active toolchain rather than mixing package-managed and rustup binaries. Avoid running installation scripts fetched from the web without inspection.

Copy the clone URL from the GitHub repository's **Code** menu and substitute it for `<repository-url>` below. If you already have a checkout, run the Cargo commands from the directory containing `Cargo.toml`.

```bash
git clone <repository-url> manrag
cd manrag
```

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run -- doctor
cargo run -- page ls
cargo run -- find 'network'
```

For a local, user-only installation after testing:

```bash
cargo install --path . --locked
```

If your installed development build already reports 0.1.0, check `manrag search --help`. To replace that build from this checkout with cached dependencies, run `cargo install --path . --locked --offline --force -j 1`.

The commands above require internet on first dependency resolution unless the Cargo dependencies are already cached. The **deployed runtime** must work fully offline.

### Checking indexing on a small machine

The checkout defaults to one Cargo build job. Development builds retain debug information for manrag and omit it for dependencies. Run one Cargo command at a time on the X240. Each concurrent Cargo invocation has its own job limit.

After fetching the locked dependencies, run this isolated check from the repository root. It uses synthetic manuals, reopens the index in a separate process, checks citations and exercises failed and successful rebuilds. The temporary data is removed automatically.

```bash
cargo test --locked --offline --test index_cli --test refresh --test search -- --test-threads=1 --nocapture
```

For a manual smoke test, the following commands keep all generated files under a fresh temporary directory. The `MANPATH` override limits each scan to the fixture. Expect one rendered page on the first run and zero on the second.

```bash
cargo build --locked --offline
demo_dir=$(mktemp -d)
mkdir -p "$demo_dir/manuals/man1"
cp tests/fixtures/demo.1 "$demo_dir/manuals/man1/"
MANPATH="$demo_dir/manuals" target/debug/manrag index --data-dir "$demo_dir/data"
MANPATH="$demo_dir/manuals" target/debug/manrag index --data-dir "$demo_dir/data"
target/debug/manrag status --data-dir "$demo_dir/data"
target/debug/manrag search --data-dir "$demo_dir/data" 'demo -r'
MANPATH="$demo_dir/manuals" target/debug/manrag index --data-dir "$demo_dir/data" --rebuild
du -sh "$demo_dir/data/index"
```

See [ADR 0003](docs/adr/0003-tantivy-index.md) for the schema, [ADR 0004](docs/adr/0004-incremental-refresh.md) for refresh behavior and [ADR 0005](docs/adr/0005-ranked-search.md) for ranking. The [evaluation](docs/EVALUATION.md) includes reproduction steps and X240 measurements.

## Future natural-language interaction (design target, not yet implemented)

```text
$ manrag ask "How do I recursively find files modified in the last day?"
Answer: ...
Sources: find(1) > TESTS, find(1) > EXAMPLES, ...
```

## Repository workflow

See [Contributing](CONTRIBUTING.md), the [project wiki](https://github.com/alianwaar73/manrag/wiki), the [release guide](docs/RELEASING.md) and the [changelog](CHANGELOG.md).

1. Develop locally on Ubuntu with Codex CLI under the checked-in `AGENTS.md`.
2. Open a focused pull request from a topic branch into `main`.
3. Publish a release after installation, offline-mode, performance, and citation evaluation pass.

**Notes:** The app's offline requirement does not imply Codex CLI works offline; Codex may use a remote model during development. No LLM model weights or extracted system manual pages should be checked into this repository. Manual-page text is installed from third-party packages and retains its source license.

**Disclaimer:** This is a work-in-progress project and being developed using codex-cli.
