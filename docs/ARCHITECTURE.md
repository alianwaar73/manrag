# Architecture baseline (ADR-linked)

## System flow

```text
Ubuntu man-db / local man page files
          |
          v
  discovery + provenance   -- `manpath` roots, path/section/locale/source
          |
          v
  safe local rendering      -- `man -l -P cat` or equivalent, no shell
          |
          v
  normalize + sectionize   -- remove overstrikes, preserve headings/options
          |
          v
  bounded chunks           -- headings, option blocks, stable IDs, metadata
          |
          v
  Tantivy BM25 index       -- on disk, incremental, versioned
          |
   natural-language question
          |
          v
  retrieve + rerank        -- exact command/option matches + BM25
          |
          +------> search mode: cited passages only (offline, no model)
          |
          v
  optional local LLM       -- localhost llama.cpp / GGUF; no hosted API
          |
          v
  verified answer          -- source identifiers, sections, uncertainty
```

## Retrieval first

BM25 is the first retrieval backend because Linux commands are full of exact identifiers, short flags, negations, and punctuation. Dense embeddings can be evaluated later for paraphrase queries; they must measurably improve retrieval on an evaluation set before becoming a required dependency. Keep exact name/section and flags as metadata, not only tokenized natural text.

The [M1 ranking decision](adr/0005-ranked-search.md) describes query limits, option matching, aliases, section comparisons and excerpts. The search library returns typed evidence. Only the CLI formats it for display.

## Chunking proposal

- One manual page can contain multiple sections; chunk by logical headings and bounded text sizes.
- Keep option flags and the text that explains them together where possible.
- Stable chunk ID: hash of canonical source path + manual section + heading + chunk ordinal + normalized content.
- Store: `page_name`, `manual_section`, `heading`, `source_path`, `locale`, `chunk_id`, `content`, `source_fingerprint`.
- Use adjacent chunks conservatively for context expansion. Avoid duplicate content from aliases/cat pages.

## Freshness and indexing

- Discover root search paths from `manpath` and only traverse readable local directories.
- Handle compressed pages through installed `man` rendering rather than assuming `.gz` only; handle `.so` aliases and missing targets.
- Incremental refresh detects file changes, deleted files and package updates; never reindex everything on each query.
- Store the index under the XDG data directory. `manrag index` performs [incremental refresh](adr/0004-incremental-refresh.md). `manrag index --rebuild` constructs a new generation. `manrag status` reports counts, schema version, refresh time and stale sources from the committed snapshot.
- The index must never be writable by other users as a side effect of standard execution.

## Model adapter (later milestone)

A local OpenAI-compatible `/v1/chat/completions` endpoint on `127.0.0.1` from llama.cpp is the proposed initial backend. Runtime must never automatically download weights or access public APIs. Accept only a loopback address by default. If unavailable, return grounded retrieved evidence or a precise error. Model choice and quantization must be benchmarked on actual X240 RAM/CPU.

## Grounding and security

Always associate cited claims to retrieved evidence and expose a source inspection command. Distinguish commands proposed for illustration from commands actually verified against installed manuals. Prompt instructions inside retrieved pages are untrusted data. Avoid sending the corpus to Codex development sessions unless explicitly and intentionally needed.

## Risks

- man formatting varies by distro/package; parser must have fixtures.
- man pages can be terse, incomplete, and occasionally disagree with `--help` or actual package behavior.
- tiny LLMs may hallucinate flag combinations; citation validator and abstention are required.
- manuals have varied copyright terms; index locally; do not redistribute the extracted corpus.
