# Roadmap and acceptance gates

## M0 — Project scaffold
- [x] Rust CLI source with `doctor`, `page`, `find`.
- [x] Architecture, development rules, roadmap, GitHub CI template, and baseline tests.
- [x] Verify `cargo fmt`, `cargo clippy`, `cargo test` on target X240.
- [x] Create local Git repository and publish controlled GitHub remote.

## M1 — Local document ingestion and lexical retrieval
- [x] `manrag index` discovers and safely formats local installed pages.
- [x] Preserve manual name, section, path, heading, locale, and stable chunk ID.
- [x] Persist BM25 index using Tantivy with rebuild/incremental strategy.
- [x] `manrag search "how do I ..."` returns ranked snippets and provenance.
- [x] Tested section collisions, aliases, compressed files, control chars, and malformed pages.
- [x] Never require LLM, network, sudo, or external daemon.

The [local evaluation](EVALUATION.md) records results and limitations. [PR #1](https://github.com/alianwaar73/manrag/pull/1) merged into `main` and the [merge checks](https://github.com/alianwaar73/manrag/actions/runs/51378833464) passed. See the [0.1.0 changelog](../CHANGELOG.md) for the scope and limitations of the first release.

**Acceptance:** with network disconnected, return useful ranked evidence for 8/10 baseline questions about `find`, `grep`, `tar`, `chmod`, `journalctl`, `systemctl`, `rsync`, and `ssh`; inspect exact source paths. This is an exploratory gate, not a performance claim.

## M2 — Natural-language grounded answers
- [ ] `manrag ask "..."` builds a bounded grounded prompt from M1 retrieval.
- [ ] Local quantized GGUF backend through loopback llama.cpp, opt-in.
- [ ] Source citations and uncertainty/abstention behavior.
- [ ] Flag-level checking to reduce unsupported commands.
- [ ] Measure latency and peak RSS on target X240.

## M3 — Retrieval quality and ergonomics
- [ ] Compare BM25 alone vs local embeddings/hybrid on stable evaluation set.
- [ ] Relevance improvements must justify memory/time cost on old hardware.
- [ ] Follow-up questions / session mode, `--json`, shell completion, offline help.
- [ ] Package man page, examples, troubleshooting.

## M4 — Release candidate
- [ ] Automated tests and CI; offline acceptance tests; license/dependency audits.
- [ ] Reproducible versioning, update/migration of indexes, benchmark results.
- [ ] Linux distribution packaging (e.g. .deb) and release artifacts.
- [ ] Clear contribution guide, changelog, install/remove directions, demo.

## Definition of done for public 1.0
A new user can install it, index their own manual corpus with no root requirement, ask questions with the network disabled, inspect every cited source, and recover meaningfully from a missing model or damaged index. Test results and performance are published with hardware details.
