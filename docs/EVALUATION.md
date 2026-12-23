# Evaluating local retrieval

## Small hand-written benchmark

Test: `find` recent files, `grep -r` recursive search, `tar` create/extract, `chmod` symbolic permissions, `journalctl -u` service logs, `systemctl` start/restart, `ssh` identity file, `rsync` dry run, `printf(1)` vs `printf(3)`, and a nonexistent option.

For each query record: expected manual(s)/section(s), section-heading evidence, retrieved top-5 results, citation correctness, unsafe/unbacked command claims, time-to-first-answer, total response time, and RSS. Store benchmarks as JSON once stable. No fabricated benchmark claims.

## Key checks

- Retrieval recall@5 and MRR from annotated evidence.
- Answer attribution and abstention for missing/ambiguous content.
- Tests with network disconnected (after local setup).
- Repeatable tests after `apt upgrade` changes man-page corpus.
- Hardware note: capture `lscpu`, `free -h`, available space with `df -h`, and `man --version` from the actual X240 before model decisions.

## Reproduce the M1 check

With dependencies cached and an up-to-date local index, run these sequentially. The [evaluation example](../examples/evaluate.rs) contains the ten fixed questions in table order. Keep the report private because it contains local paths.

```bash
cargo build --release --locked --offline --bin manrag --example evaluate
target/release/manrag status
report_dir=$(mktemp -d)
target/release/examples/evaluate > "$report_dir/results.json"
/usr/bin/time -v target/release/manrag search 'What does -r do for grep?'
```

If using an isolated index, pass the same `--data-dir DIR` to all three executables or subcommands. Use the same manual roots as the indexer. After timing each search, the example rediscovers and renders cited sources, then checks each path, name, section, locale, heading and chunk ID. Inspect any `verified: false` entries for missing or changed sources. The report omits passage text. Run `search` for each question to judge whether the excerpt actually provides the expected evidence.

## M1.7 local run, 23 December 2026

Release build from the M1.7 working tree following `04c0b71`. ThinkPad X240, Intel Core i5-4300U, 7.1 GiB RAM, Ubuntu 26.04.1 LTS, Rust 1.100.1, Tantivy 0.27.0 and man-db 2.13.1. One Cargo job at a time.

The installed M1.6 build indexed 10,231 pages into 147,841 passages in 13 min 14.71 s. The index used 88 MiB on disk. GNU time reported peak process RSS of 64,152 KiB. The run exited successfully with 159 skipped pages, 15 scan issues and zero stale pages. The transcript lacks individual warnings, so the causes remain open.

The development sandbox could read the index but could not open its lock file for writing. Search used a private copy of that full index in a warm memory-backed directory. Each of the ten CLI searches produced identical output when repeated with socket creation blocked by a process-level Linux seccomp filter. The host network configuration stayed unchanged.

| Case | First useful rank | Manuals in rank order, up to five | Evidence checked |
| --- | ---: | --- | --- |
| Recent files | 1 | find(1) ×5 | EXPRESSION, `-mtime` and rounding |
| Recursive grep | 1 | grep(1) | OPTIONS, `-r` and symbolic links |
| Tar operations | 1 | tar(1) ×5 | DESCRIPTION, extract at 1 and create at 3 |
| Owner execute permission | 1 | rust-chmod(1), chmod(2), visudo.ws(8), cpio(1), fdfind(1) | EXAMPLES, `u+x` |
| Service logs | 1 | journalctl(1) ×2, systemctl(1) ×3 | FILTERING OPTIONS, `--unit` |
| Service start and restart | 2 | service(8), systemctl(1) ×4 | systemctl COMMANDS at 2 and 4 |
| Preview transfer | 1 | rsync(1) ×5 | OPTIONS, `--dry-run` |
| Identity file | 1 | ssh(1) ×5 | DESCRIPTION, `-i` |
| Separate printf sections | 1 | rust-printf(1), printf(3), rust-printf(1), printf(3), rust-printf(1) | NAME and SYNOPSIS for both sections via the section 1 alias and section 3 provider |
| Invented grep option | — | No hits | Explicit no exact match |

All **9/9 positive cases** had useful evidence in the top five. Mean reciprocal rank was **0.944** using the first relevant passage per positive question. The negative case passed separately. All **41/41 returned citations** matched sources on re-rendering. Citation checks establish provenance, while the table records relevance judgments. The [ranking rules](adr/0005-ranked-search.md) were tuned on these same cases. This clears the exploratory 8/10 gate. Use additional unseen questions to estimate general performance.

One timed library call per question, including opening the index, took 1.06–4.46 ms with a median of 2.34 ms. Three sequential passes over the ten questions in new CLI processes with stdout discarded took a median of 4.70 ms per invocation and a maximum of 6.27 ms. The highest peak process RSS from a separate GNU time pass was 15,712 KiB. Cold disk latency and time to first printed line were not measured. M1 produces excerpts only.
