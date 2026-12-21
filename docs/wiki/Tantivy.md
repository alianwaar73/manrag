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

A search should open the existing index without walking or rendering the manuals. The existing `find` command continues to use `apropos` for name and description searches.

## Why flags need special handling

In `what does -r do for grep?`, the user wants the literal flag `-r`. The default tokenizer splits on punctuation and lowercases text. That can make `-r` and `-R` indistinguishable. A query parser may also interpret a leading minus as an exclusion.

Extract option spellings before processing prose. Match them exactly and give passages from the named command extra weight. Test short flags, long flags, punctuation and mixed case independently. See [Tantivy tokenizers](https://docs.rs/tantivy/latest/tantivy/tokenizer/) and [query syntax](https://docs.rs/tantivy/latest/tantivy/query/struct.QueryParser.html).

## Proposed schema

The **schema** defines the fields on a document. An indexed field supports matching. A stored field can be read back to display a result or inspect its source. A field can serve both purposes.

| Field | Proposed treatment | Reason |
| --- | --- | --- |
| `page_name`, `manual_section` | Exact, stored | Distinguish commands and sections such as `printf(1)` and `printf(3)` |
| `heading`, `content` | Full text, stored | Rank passages and display the evidence |
| `options` | Exact, multiple values, stored | Preserve case and punctuation for every spelling |
| `source_path`, `locale` | Exact, stored | Identify the installed provider and language |
| `chunk_id` | Exact, stored | Cite the same passage across unchanged rebuilds |
| `source_fingerprint` | Stored, evaluate exact indexing | Detect changed sources during refresh |

The chunk ID identifies evidence. The source fingerprint answers a different question, whether an installed source needs to be processed again. A document's internal Tantivy address may change when the index is reorganized, so citations use the application's stable chunk ID.

## Decisions to verify in M1.5

- Which release and feature set build reliably within the X240's resources? Evaluate 0.27.0 as an initial candidate and confirm compatibility before pinning.
- Which metadata fields require exact lookup, and how much space does each add?
- How should source and alias fingerprints be committed so an interrupted update can be retried safely?

Record accepted choices in the repository's [architecture decision records](../adr/). Start with the [Rust and BM25 decision](../adr/0001-rust-bm25-first.md) and the [Tantivy library overview](https://docs.rs/tantivy/latest/tantivy/).
