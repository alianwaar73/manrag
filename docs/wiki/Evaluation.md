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
