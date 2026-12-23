[Project wiki](README.md) / [M1 implementation plan](M1-Implementation-Plan.md) / [X240 evaluation](Evaluation.md)

# How Tantivy fits into manrag

Tantivy is a Rust library that builds and searches an on-disk index. In M1, each searchable **document** represents a passage from an installed manual. A single manual may contribute many documents.

## Follow a query through the index

Consider three synthetic passages. These examples illustrate how indexing works.

| Chunk | Passage |
| --- | --- |
| A | Search files recursively |
| B | Copy files recursively |
| C | Search for matching patterns |

An **inverted index** maps each term to the documents that contain it. Here, `search` points to A and C, `files` points to A and B, and `recursively` points to A and B. A query for `search files recursively` matches all three terms in A.

**BM25** ranks candidates using term frequency, the rarity of each term across the collection and the length of the passage. Chunk boundaries matter because they determine which terms appear together and how long each document is.

## Two paths through the application

1. **Indexing.** Discover a source, render it locally, normalize the text, split it into chunks and pass each document to an `IndexWriter`. A commit publishes the changes. Release page buffers as the pipeline moves on.
2. **Searching.** An `IndexReader` provides a searchable snapshot. A `Searcher` runs a query and a collector such as `TopDocs` selects the best matches. Read the stored fields of those hits to print passages and citations.

A search opens the existing index without walking or rendering the manuals. The existing `find` command continues to use `apropos` for name and description searches.

## Why flags need special handling

In `what does -r do for grep?`, the user wants the literal flag `-r`. The default tokenizer splits on punctuation and lowercases text. That can make `-r` and `-R` indistinguishable. A query parser may also interpret a leading minus as an exclusion.

Extract option spellings before processing prose. Match them exactly and give passages from the named command extra weight. Test short flags, long flags, punctuation and mixed case independently. See [Tantivy tokenizers](https://docs.rs/tantivy/latest/tantivy/tokenizer/) and [query syntax](https://docs.rs/tantivy/latest/tantivy/query/struct.QueryParser.html).

## Index schema

The **schema** defines the fields on a document. An indexed field supports matching. A stored field can be read back to display a result or inspect its source. A field can serve both purposes.

| Field | Treatment | Reason |
| --- | --- | --- |
| `page_name`, `manual_section` | Exact, stored | Distinguish commands and sections such as `printf(1)` and `printf(3)` |
| `heading`, `content` | Full text, stored | Rank passages and display the evidence |
| `options` | Exact, multiple values, stored | Preserve case and punctuation for every spelling |
| `source_path`, `locale` | Exact, stored | Identify the installed provider and language |
| `chunk_id` | Exact, stored | Cite the same passage across unchanged rebuilds |
| `ordinal`, `source_fingerprint` | Stored | Identify passage order and support later change detection |
| `alias`, `alias_with_section` | Exact, multiple values, stored | Match alternate names without adding duplicate passages |

The chunk ID identifies evidence. The source fingerprint answers a different question, whether an installed source needs to be processed again. A document's internal Tantivy address may change when the index is reorganized, so citations use the application's stable chunk ID.

## Persistence in M1.5

The project pins [Tantivy 0.27.0](https://github.com/quickwit-oss/tantivy/blob/0.27.0/Cargo.toml) with `mmap` and `lz4-compression`. Memory mapping supports the on-disk index and LZ4 compresses stored documents. Source paths use raw Unix bytes so every path survives a round trip.

M1.5 stored `manrag-v1` as the commit payload. A new reader reopens the candidate directory before publication. A version, schema or count mismatch aborts publication. After verification a single rename switches `index/current` to the new generation. This temporarily requires disk space for two indexes.

See the [M1.5 verification steps](M1-Implementation-Plan.md#m15-persistent-tantivy-index) and [X240 measurements](Evaluation.md).

## Incremental refresh in M1.6

Tantivy indexes the raw source path as an exact term. Its **postings list** identifies the documents that contain that term. A refresh counts live documents per path and reads one representative passage per source to compare the stored fingerprint, locale and qualified aliases.

For a changed page, the writer waits for replacement text, deletes by exact source path and adds the new passages in one commit. Unchanged pages bypass the renderer. A small JSON commit payload carries the same schema version, the commit time and counts. The documents themselves remain the source of freshness information.

See [M1.6 verification and recovery](M1-Implementation-Plan.md#m16-incremental-updates-and-status).

## Ranked search in M1.7

A query for an option illustrates why BM25 alone needs help. Plain text analysis can strip leading dashes and fold case. That would make two different options look the same.

The searcher reads a single committed snapshot. Exact option fields preserve the distinction between `-r` and `-R`. Explicit references such as `printf(1)` and `printf(3)` create separate result lists that the library alternates. The library also recognizes command aliases and suggests a few related terms for common English questions.

The ranking rules and their tradeoffs are recorded in ADR 0005 in the M1.7 checkout. The [X240 evaluation](Evaluation.md#m17-ranked-search-23-december-2026) checks both relevance and citation accuracy.
