# ADR 0003 — Building and publishing the local Tantivy index

**Date** 2026-12-22

**Status** Accepted for M1.5

## Context

On the ThinkPad X240, a full rebuild must fit in memory and preserve the last usable index if writing or reopening its replacement fails. Installed manuals can have multiple providers, translations and alternate names.

## Ingestion and storage

- Group aliases by resolved source path. Render each source once and pass its chunks and borrowed alias metadata to the writer. Report individual rendering failures. Abort on a writer error or if no passage was accepted.
- Keep the index in a private `index/` directory under `$XDG_DATA_HOME/manrag`, falling back to `$HOME/.local/share/manrag`. Tests supply a separate temporary data directory. Acquire an exclusive, nonblocking directory lock while building.
- Build in a fresh `gen-<timestamp>` directory. The writer must commit, release its handles, reopen the candidate and verify its schema and document count before calling [`Staging::publish`](../../src/index/store.rs).
- Publish with a same-directory rename of a relative symlink over `current`. Only remove a previous generation with a valid name and a manrag marker. Dropping an unpublished build cleans up its temporary directory on ordinary errors.

A rebuild needs space for two generations. Atomic replacement prevents publication of a partially written pointer. A forced process kill can leave unused files behind. The directory lock is released by the kernel. Readers will need to retry if the generation changes between resolving `current` and opening the index.

## Tantivy and schema version 1

Pin [Tantivy 0.27.0](https://github.com/quickwit-oss/tantivy/blob/0.27.0/Cargo.toml) with defaults disabled. Enable `mmap` for on-disk access and `lz4-compression` for stored documents. The index uses one indexing thread and a 32 MiB writer budget. This setting controls writer buffers. Rendering, merges and other allocations need additional memory.

Set the prepared commit's payload to `manrag-v1`. Check that version alongside the schema and document count on reopen. The Tantivy commit makes the documents readable in the candidate directory. The subsequent rename makes the candidate active for manrag.

Use one document per chunk. Store the original field values alongside the following index treatments.

| Fields | Treatment |
| --- | --- |
| `heading`, `content` | Tokenized text for BM25 |
| `page_name`, `manual_section`, `locale`, `chunk_id` | Exact terms |
| `options`, `alias`, `alias_with_section` | Repeated exact terms, preserving case and punctuation |
| `source_path` | Exact Unix path bytes |
| `ordinal`, `source_fingerprint` | Stored for provenance and later refresh |

## Build costs on the ThinkPad X240

Ubuntu 26.04.1 LTS, Core i5-4300U, 7.1 GiB usable RAM, rustc 1.100.1 and man-db 2.13.1. The Linux build graph grew from 17 to 124 distinct dependency packages, counting normal and build dependencies and excluding manrag. Inspect the selected features with `cargo tree --locked --offline -e features -i tantivy`.

The clean, offline prototype build with two Cargo jobs took 142.35 seconds and reported 1,150,756 KiB peak RSS. A subsequent session with overlapping release, lint and test builds encountered severe memory pressure. Use one Cargo job by default and omit dependency debug information in development and test builds. Keep debug information for manrag. Run commands sequentially on this laptop.

With the new settings, the offline development build took 147.89 seconds and reported 918,540 KiB peak RSS. The lowest available system memory sampled once per second was 4,046,220 KiB. GNU time reports the maximum RSS of an individual process in the measured command tree. Concurrent processes can consume more memory in total. These two runs used different build directories and cache states, so treat them as observations on this machine.

## Verification

One development-profile run per workload on 22 December 2026, with the dependencies cached, no other Cargo tasks running and no cache flush. Times cover the CLI from discovery to publication. Disk usage comes from `du -sk` after publication.

| Workload | Pages | Chunks | Skipped | Time | Peak RSS | Disk |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Initial synthetic index | 101 | 404 | 0 | 4.02 s | 21,540 KiB | 84 KiB |
| Synthetic full rebuild | 101 | 404 | 0 | 3.95 s | 21,688 KiB | 84 KiB |
| Initial index of ten installed section 1 manuals | 10 | 778 | 0 | 1.00 s | 23,036 KiB | 496 KiB |

The synthetic tree used 50 compressed and 50 plain copies of the demo fixture, one localized copy and 50 symlink aliases. Repeated text compresses well. These samples do not predict the size or performance of a full installation. The CLI test separately timed an exact option lookup and document fetch on an open four-document index at 0.157–0.224 ms across three reads. Ranked query performance remains unmeasured.

The [CLI integration tests](../../tests/index_cli.rs) build an isolated index with the actual CLI, reopen it from the test process and check the stored citation. They distinguish `-r` from `-R`, match prose, verify alias lookup and repeat the query after a failed rebuild and a successful replacement. Separate fixtures exercise XDG storage, multiple providers, section collisions and a missing `manpath`. Incremental refresh and ranked CLI search remain in M1.6 and M1.7.
