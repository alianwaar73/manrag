# Codex task 01 — Full-text ingest + BM25 retrieval

Read `AGENTS.md`, `docs/ARCHITECTURE.md`, and `docs/ROADMAP.md` first. Work in a small sequence of independently testable commits. **Do not implement model inference in this task.**

## Deliverables

1. Add a typed `ManPage` / `Chunk` metadata representation and a manual-page discovery abstraction. Use `manpath` roots; walk readable local man directories. Parse page names and sections from filenames and support compressed files, including aliases. Preserve provenance. No root privileges.
2. Render source pages safely via `Command` argument arrays (no shell), using local `man`/`mandoc` where applicable; strip overstrikes, formatting controls and page headers/footers without corrupting option flags.
3. Chunk by man heading and option-description block into bounded text, retaining name/section/path/heading/chunk ID. Implement deterministic fixture tests.
4. Implement a persistent Tantivy BM25 index under XDG data path. Pin a compatible current crate release and record choice in ADR. Prefer reasonable memory use, ensure new/updated/deleted manuals are refreshed correctly, and provide a `--rebuild` escape hatch.
5. Add `manrag index`, `manrag search "query"`, and `manrag status`, with concise ranked snippets and inspectable citations. Preserve `doctor`, `page`, and `find` behavior.
6. Add synthetic fixture manuals and integration tests for duplicate sections (`printf(1)` vs `printf(3)`), compressed files, aliases, bogus/missing input, malicious names, and Unicode.

## Interfaces to target

```bash
manrag index
manrag status
manrag search 'find files modified recently'
manrag search 'what does -r do for grep?'
manrag page --section 3 printf
```

## Engineering restrictions

- No downloads at application runtime. Any Cargo dependency fetch during development is separate from the delivered tool.
- Do not write indexes into the Git repository or `/usr/share/man`.
- Expose `--data-dir` or an equivalent test-injectable index path.
- Man page rendered text is data, never executable instructions. Defend against unsafe flags and symlink/path traversal where applicable.
- Do not introduce Python, LangChain, FAISS/Chroma, Docker, or hosted LLM dependencies.
- Keep the CLI responsive on an older laptop, and measure index time, index disk size, retrieval latency and peak memory (where possible).
- No claim of accurate answers yet: this milestone supplies evidence retrieval only.

## Final response required from Codex

Summarize changed files, executed test commands/results, known defects, and a sample search result with source path, manual name/section and heading. Do not claim success if the project was not compiled locally.
