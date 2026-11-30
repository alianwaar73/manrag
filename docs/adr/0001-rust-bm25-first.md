# ADR 0001: Rust, BM25-first retrieval, local model adapter

**Date:** 2026-11-12  
**Status:** Accepted as kickoff baseline; revisit after target-machine benchmarks

## Context

The product must run offline on an older ThinkPad X240 and remain an independently useful Linux CLI tool even without a language model. Shell flags, command names and section numbers are exact identifiers; model-only search can miss or distort them.

## Decision

- Use Rust for CLI, ingestion, indexing and retrieval.
- Use the installed local man-page collection, not a downloaded static web corpus.
- Introduce Tantivy BM25 retrieval first; compare optional local dense embeddings later.
- Keep natural-language generation in a replaceable optional adapter to a loopback llama.cpp server.
- Do not require a Python runtime or a GPU.

## Consequences

The first useful release can search manuals without any model downloads, and retriever tests can isolate failure from generation. Full natural-language explanation arrives at the next milestone. Exact engine versions and model quantization remain benchmark decisions.
