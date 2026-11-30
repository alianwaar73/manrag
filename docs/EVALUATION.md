# Evaluation protocol (initial)

## Small hand-written benchmark

Test: `find` recent files, `grep -r` recursive search, `tar` create/extract, `chmod` symbolic permissions, `journalctl -u` service logs, `systemctl` start/restart, `ssh` identity file, `rsync` dry run, `printf(1)` vs `printf(3)`, and a nonexistent option.

For each query record: expected manual(s)/section(s), section-heading evidence, retrieved top-5 results, citation correctness, unsafe/unbacked command claims, time-to-first-answer, total response time, and RSS. Store benchmarks as JSON once stable. No fabricated benchmark claims.

## Key checks

- Retrieval recall@5 and MRR from annotated evidence.
- Answer attribution and abstention for missing/ambiguous content.
- Tests with network disconnected (after local setup).
- Repeatable tests after `apt upgrade` changes man-page corpus.
- Hardware note: capture `lscpu`, `free -h`, available space with `df -h`, and `man --version` from the actual X240 before model decisions.
