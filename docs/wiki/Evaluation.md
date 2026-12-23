[Project wiki](README.md) / [M1 implementation plan](M1-Implementation-Plan.md) / [Tantivy guide](Tantivy.md)

# M1 evaluation on the ThinkPad X240

**Status:** [M1.7 full-index evaluation](#m17-ranked-search-23-december-2026) passed locally. Milestone review is pending.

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

## M1.6 local measurements, 23 December 2026

Local development checkout on the X240 following [`d3cee95`](https://github.com/alianwaar73/manrag/commit/d3cee959a182ab2902706eedb48ff18271ad5d15). Ubuntu 26.04, Intel Core i5-4300U, 7.1 GiB RAM, more than 5 GiB available before testing, Rust 1.100.1, man-db 2.13.1 and Tantivy 0.27.0. One indexing worker, 32 MiB writer budget, no overlapping Cargo jobs. One timed run per row, no cache flush. The workload matches the M1.5 synthetic setup with 101 sources and 50 aliases. The installed sample used temporary copies of ten section 1 manuals.

| Pass | Rendered | Live pages | Live passages | Time | Peak RSS (KiB) | Disk (KiB) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Initial synthetic index | 101 | 101 | 404 | 3.96 s | 23,184 | 84 |
| No changes | 0 | 101 | 404 | 0.07 s | 16,880 | 84 |
| Replace one page | 1 | 101 | 401 | 0.13 s | 22,308 | 112 |
| Delete the replaced page | 0 | 100 | 400 | 0.08 s | 16,736 | 88 |
| Initial installed sample | 10 | 10 | 778 | 0.94 s | 25,012 | 496 |
| No changes to installed sample | 0 | 10 | 778 | 0.01 s | 16,452 | 496 |

All measured passes had zero skipped and stale sources. GNU time reports peak individual process RSS. Disk usage includes the active generation after each commit. These samples verify incremental work and do not estimate full-corpus release performance. The [M1.6 tests](M1-Implementation-Plan.md#m16-incremental-updates-and-status) also exercise failed scans, retries and recovery.

## Local readiness check before M1.7

On 23 December 2026 the X240 built [M1.6](https://github.com/alianwaar73/manrag/commit/04c0b716463f4d710fc9dcbe440914913b42efc5) offline in development and release profiles. All 55 tests, formatting, Clippy, rustdoc and [Rust CI](https://github.com/alianwaar73/manrag/actions/runs/51336354283) passed. The release build used one low-priority Cargo job and a partially populated build cache. It took 263.74 seconds with peak process RSS of 994,916 KiB. The lowest sampled available memory was 4,436,848 KiB.

The release binary indexed private temporary copies of the ten source manuals needed for the cases above, preserving two command aliases. Both sections of printf were available. The initial run took 0.85 seconds at 21,700 KiB peak process RSS. The unchanged pass took 0.01 seconds at 12,036 KiB and rendered zero sources. Neither pass reported stale pages, skipped sources or scan errors.

All 1,121 stored passages had distinct chunk IDs and complete citation fields. The indexed option fields included the expected test flags with their original case. The invented negative-case flag was absent. The temporary index occupied 800 KiB. These checks establish input coverage only. The next run covers ranking on the full index.

## M1.7 ranked search, 23 December 2026

Release build in the local working tree following [M1.6](https://github.com/alianwaar73/manrag/commit/04c0b716463f4d710fc9dcbe440914913b42efc5). ThinkPad X240, i5-4300U, 7.1 GiB RAM, Ubuntu 26.04.1, Rust 1.100.1, man-db 2.13.1 and Tantivy 0.27.0. One Cargo job at a time.

The installed build indexed 10,231 pages and 147,841 passages in 13 min 14.71 s. Peak process RSS was 64,152 KiB and the index occupied 88 MiB. The run reported 159 skipped pages, 15 scan issues and zero stale pages. The transcript lacks details for the warnings.

| Cases above | First useful rank | Evidence |
| --- | ---: | --- |
| 1–5 | 1 each | Time rounding, recursive flag, both archive operations, symbolic permissions and unit filtering. The second archive operation appears at rank 3. |
| 6 | 2 | Service manager operations at 2 and 4. The more general service page came first. |
| 7–9 | 1 each | Dry run, identity file and separate printf sections. Both sections appear in the first two hits. |
| 10 | No hits | Explicit no exact option match. |

All nine positive questions had relevant evidence in the top five. Mean reciprocal rank was 0.944. The negative case passed separately. Re-rendering cited sources verified all 41 citations. The ranking vocabulary was tuned on these ten questions, so the result describes this set only.

The home directory lock file was inaccessible to the development sandbox. Testing used a warm temporary copy of the full index in memory-backed storage. Median library search time was 2.34 ms across ten queries. Three passes in fresh CLI processes took a median of 4.70 ms per search with a 6.27 ms maximum. A separate CLI pass peaked at 15,712 KiB process RSS. Cold disk latency remains unmeasured.

All ten CLI outputs were identical with socket creation blocked per process. Formatting, Clippy, 60 tests including rustdoc examples, API documentation and an isolated installation passed. See [local verification](M1-Implementation-Plan.md#verify-m17-locally).
