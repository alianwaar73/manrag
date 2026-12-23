# ADR 0004 — Incremental refresh and committed index status

**Date** 2026-12-23

**Status** Accepted for M1.6. Extends [ADR 0003](0003-tantivy-index.md).

## Decision

Keep the existing Tantivy fields and the `manrag-v1` schema. A first build or explicit rebuild still uses a private replacement generation. Ordinary refresh updates the active generation using a single Tantivy commit. One directory lock covers generation selection, discovery, writing and verification.

### Finding changed sources

Enumerate exact `source_path` terms per segment. Each term has a postings list of matching document IDs. Count only live IDs and read one representative stored document per path across segments. Keep the filesystem fingerprint, locale, ordered alias names with sections and live chunk count in memory. This bounds retained state by sources and aliases. An unchanged scan still visits paths and postings.

- Match providers by raw Unix path. Compare the source fingerprint, locale and resolved aliases. A change of alias target can invalidate both the previous and new target. A timestamp change to an alias that resolves to the same indexed names needs no write.
- Render new and changed pages individually. Once a replacement produces its first passage, delete all previous passages by the exact path term, then add the new passages. The ordering lets later additions survive that deletion.
- Keep an old version and fingerprint on a rendering failure. A later scan will retry. Count failed renders as skipped and retained versions as stale. These counts can overlap.
- Remove a missing source only when its section directory was completely enumerated and the entry itself had no scan error. A narrower `MANPATH` or a disappeared directory retains stale evidence. Use an explicit rebuild to retire a whole root. An empty, successfully scanned section can remove its last page.

### Commit and recovery

A prepared commit stores a small JSON payload with the schema version, UTC time and counts for the pass. The document changes and summary become visible together. Even a refresh without document changes commits the new scan result. There is no separate freshness database to reconcile. Serde and serde_json were already locked through Tantivy. Declaring them directly added no packages to the Linux build graph.

An interrupted write before commit leaves the previous snapshot readable. A successful incremental commit is the visibility boundary. An error during subsequent verification cannot roll it back. A full rebuild instead checks the candidate before changing the active generation. The [refresh tests](../../tests/refresh.rs) exercise interrupted preparation, lock contention, retries, alias retargeting, deletions and recovery.

Status reads the committed summary and checks the schema and live document count. An M1.5 payload containing only `manrag-v1` requires counting live sources once per inspection until the next refresh records the summary. The previous timestamp is unknown. Status never invokes man-db. It cannot determine whether packages changed after the recorded scan.

## X240 observations

One offline development-profile pass per row on 23 December 2026. ThinkPad X240, Core i5-4300U, 7.1 GiB RAM, Ubuntu 26.04, Rust 1.100.1, Tantivy 0.27.0. One writer thread with a 32 MiB budget. Commands ran sequentially without flushing caches. GNU time measured elapsed time and maximum individual process RSS. Disk figures use `du -sk` after each commit.

| Workload | Rendered | Live pages | Live chunks | Seconds | Peak RSS (KiB) | Disk (KiB) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Initial synthetic build | 101 | 101 | 404 | 3.96 | 23,184 | 84 |
| Unchanged refresh | 0 | 101 | 404 | 0.07 | 16,880 | 84 |
| Replace one four-chunk page with one chunk | 1 | 101 | 401 | 0.13 | 22,308 | 112 |
| Delete that page | 0 | 100 | 400 | 0.08 | 16,736 | 88 |
| Initial ten installed manuals | 10 | 10 | 778 | 0.94 | 25,012 | 496 |
| Unchanged ten installed manuals | 0 | 10 | 778 | 0.01 | 16,452 | 496 |

The synthetic tree repeated the M1.5 setup with 50 compressed pages, 50 plain pages, one localized page and 50 aliases. The installed sample used private temporary copies of ten section 1 manuals. These small runs exercise the update rules. Full-corpus release performance remains unmeasured.
