[Project wiki](README.md) / [M1 implementation plan](M1-Implementation-Plan.md) / [Tantivy guide](Tantivy.md)

# M1 evaluation on the ThinkPad X240

**Status:** Awaiting the first end-to-end index and search run.

The [roadmap](../ROADMAP.md) sets an exploratory target of useful evidence for at least **8 of 10 cases** with the network disconnected. The [evaluation protocol](../EVALUATION.md) defines the topics and metrics. The cases below turn those topics into a repeatable first run.

## Retrieval cases

Before tuning, identify the expected headings and local source paths on the test machine. For each case, record the rank of the first useful passage in the top five and verify its name, section, heading, source path and chunk ID. Mark a missing manual explicitly so the coverage gap stays visible.

| Case | Question | Evidence to check |
| --- | --- | --- |
| 1 | How do I find files modified in the last day? | `find(1)` modification-time tests and rounding |
| 2 | What does -r do for grep? | `grep(1)` recursive search and treatment of symlinks |
| 3 | How do I create and extract a tar archive? | `tar(1)` create and extract operations |
| 4 | How do I give the owner execute permission? | `chmod(1)` symbolic modes |
| 5 | How do I see logs for one service? | `journalctl(1)` unit filtering |
| 6 | How do I start or restart a service? | `systemctl(1)` start and restart operations |
| 7 | How can I preview an rsync transfer? | `rsync(1)` dry-run option |
| 8 | How do I choose an SSH identity file? | `ssh(1)` identity file option |
| 9 | How do printf(1) and printf(3) differ? | Both sections, with separate paths when installed |
| 10 | Does grep support --manrag-nonexistent-option? | Explicitly indicate no exact flag match. A generic grep passage cannot establish support. |

Score the negative case separately from positive-query recall and reciprocal rank. For the overall ten-case check, count it as successful only if the retrieved evidence is presented without implying the invented flag exists.

## Resource measurements

Start with one renderer, one indexing worker, a 32 MiB writer budget, a 2–4 KiB chunk target and five results. These are initial settings to test. The writer budget covers only part of total memory, so measure peak resident memory for the workload, including rendering.

| Workload | What to record |
| --- | --- |
| Initial build and full rebuild | Wall time, peak memory, index size, source and chunk counts, failures |
| Unchanged refresh | Wall time, peak memory, pages rendered, duplicate count |
| Single-source update and deletion | Wall time, sources touched, stale chunks remaining |
| Cold and repeated searches | Time to first result, total latency, peak memory, top-five ranks and citation errors |

Use a release build and a private test data directory. Record how cold and repeated runs were distinguished, the number of runs and any background load. Use an isolated fixture tree for updates and deletions. Leave installed manuals and the system man-db database intact.

## Recording a run

Add a dated entry with the commit, Rust and Tantivy versions, OS, CPU, available RAM, formatter version, corpus counts and settings. Include timings, memory, index size, failures and missing manuals. Link to the relevant change and explain which measurement motivated the next adjustment. Keep local manual text, generated indexes and personal filesystem details out of shared results.

## M1.5 local measurements, 22 December 2026

Local checkout of `m1-retrieval-engine` following [M1.4](https://github.com/alianwaar73/manrag/commit/adc43bea4d188b03201cae65de6358c27a81b927). Ubuntu 26.04.1 LTS, Core i5-4300U, 7.1 GiB usable RAM, about 4.3 GiB available at the start of the sequential checks, rustc 1.100.1, man-db 2.13.1, Tantivy 0.27.0 with `mmap` and `lz4-compression`. One renderer and one indexing worker with a 32 MiB writer budget.

The isolated clean development build took 142.35 s with two Cargo jobs and peaked at 1,150,756 KiB RSS. After memory pressure during overlapping builds, the checkout now defaults to one Cargo job and omits debug information for dependencies. The development build with those settings took 147.89 s and peaked at 918,540 KiB RSS. Run each check separately on the X240. GNU time reports the highest individual process RSS, so overlapping jobs can use substantially more RAM in aggregate.

One development-profile run per workload on 22 December 2026, with the dependencies cached, no other Cargo tasks running and no cache flush. Times cover the CLI from discovery to publication. Disk usage comes from `du -sk` after publication.

| Workload | Pages | Chunks | Skipped | Time | Peak RSS | Disk |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Initial synthetic index | 101 | 404 | 0 | 4.02 s | 21,540 KiB | 84 KiB |
| Synthetic full rebuild | 101 | 404 | 0 | 3.95 s | 21,688 KiB | 84 KiB |
| Initial index of ten installed section 1 manuals | 10 | 778 | 0 | 1.00 s | 23,036 KiB | 496 KiB |

The synthetic tree used 50 compressed and 50 plain copies of the demo fixture, one localized copy and 50 symlink aliases. Repeated text compresses well. These samples do not predict the size or performance of a full installation. The CLI test separately timed an exact option lookup and document fetch on an open four-document index at 0.157–0.224 ms across three reads. Ranked query performance remains unmeasured.

All 50 local tests passed, including six rustdoc examples. A full-corpus release benchmark remains outstanding.
