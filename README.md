# manrag — Local Linux Man-page Assistant

**Project kickoff: 12 November 2026**  
**Status:** Stage 0 scaffold. **This is not yet a RAG system.**

`manrag` aims to explain installed Linux manual pages in natural language, fully offline at runtime, with auditable citations into the exact local manuals used. Designed first for an older Ubuntu laptop and ultimately as a publicly installable, production-grade Rust utility.

## Non-negotiable goals

- Linux man pages installed on the user's machine are the source of truth.
- Zero network access or telemetry required at runtime, including model inference.
- Core CLI and retrieval in Rust; avoid Python runtime dependencies.
- Fast retrieval works without an LLM; answer generation is an optional local capability.
- Include document name, section, heading, and source path in citations.
- Never present generated commands as safe to run without inspecting their effects.
- Package to be tested, documented, reproducible, and distributable under the MIT license.

## Stage-0 features (implemented in scaffold)

```bash
manrag doctor                  # inspect man-db prerequisites
manrag page ls                 # inspect locally formatted ls(1)
manrag page --section 5 passwd # disambiguate a section
manrag find 'network'          # apropos description search (NOT RAG)
```

`find` relies on system `apropos` and searches NAME/description metadata only. It is not semantic search. `page` relies on local `man` output and formatting, not a parsed document index.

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

The commands above require internet on first dependency resolution unless the Cargo dependencies are already cached. The **deployed runtime** must work fully offline.

## Next milestone — full-text retrieval

Implement `manrag index`, `manrag search "<natural language question>"`, and citation-rich snippets using rendered local man-page sections plus a Tantivy BM25 index. No embeddings or language model are needed to prove the ingestion/retrieval path. See `docs/ROADMAP.md` and `docs/CODEX_TASK_01.md`.

## Future natural-language interaction (design target, not yet implemented)

```text
$ manrag ask "How do I recursively find files modified in the last day?"
Answer: ...
Sources: find(1) > TESTS, find(1) > EXAMPLES, ...
```

## Repository workflow

1. Develop locally on Ubuntu with Codex CLI under the checked-in `AGENTS.md`.
2. Push small PRs/commits for each acceptance-tested milestone.
3. Publish a release after installation, offline-mode, performance, and citation evaluation pass.

**Notes:** The app's offline requirement does not imply Codex CLI works offline; Codex may use a remote model during development. No LLM model weights or extracted system manual pages should be checked into this repository. Manual-page text is installed from third-party packages and retains its source license.
