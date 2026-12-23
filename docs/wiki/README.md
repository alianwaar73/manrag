# manrag project wiki

`manrag` is an offline Rust CLI for exploring the Linux manuals installed on your machine. Its first target is a Lenovo ThinkPad X240 running Ubuntu. The project wiki tracks what we are building, how it works and what we have verified.

**M1.7 passed local checks.** [Ranked search and evaluation](M1-Implementation-Plan.md#m17-ranked-search-and-evaluation) are ready for review in the local working tree. The milestone PR, merge and first release are pending.

## Start here

| If you want to… | Open |
| --- | --- |
| Follow the work or pick up the next increment | [M1 implementation plan](M1-Implementation-Plan.md) |
| Learn how a passage becomes a search result | [How Tantivy fits into manrag](Tantivy.md) |
| Check retrieval quality and laptop resource use | [M1 evaluation on the ThinkPad X240](Evaluation.md) |
| Install and try the current CLI | [Project README](../../README.md) |

## What works today

`manrag doctor` checks the local manual tools and paths. `manrag page --section 5 passwd` displays a specific installed manual. `manrag find 'network'` searches names and short descriptions using `apropos`.

From M1.6 onward, `manrag index` builds or refreshes the index. `manrag status` inspects the last committed counts and any stale sources. Use `manrag index --rebuild` to replace the whole index from the current manual roots. See [how Tantivy works](Tantivy.md) and [X240 measurements](Evaluation.md).

In the M1.7 checkout, `manrag search 'what does -r do for grep?'` shows ranked excerpts with the manual, section, heading, source path and chunk ID. The existing M1.6 index works without a rebuild.

## Before releasing 0.1.0

Review the [local evaluation](Evaluation.md#m17-ranked-search-23-december-2026), commit and push the implementation, and open the milestone PR into `main`. Verify the PR and merged commit in GitHub Actions before tagging. See [the plan](M1-Implementation-Plan.md#m17-ranked-search-and-evaluation) for local checks and versioning.

The index lives in the user's XDG data directory. Retrieval must work offline without a model, elevated privileges or a background service. The [roadmap](../ROADMAP.md) places optional answer generation in M2.

## Keeping the wiki current

Open a page on GitHub and use the pencil button to edit it. Preview the links and tables, then commit with a short description of what changed. The file's **History** view shows previous revisions.

- When work starts, update the next step here. When an increment passes its checks, tick it on the [plan](M1-Implementation-Plan.md) and link the commit or pull request.
- When a design choice becomes permanent, record the reasons in [docs/adr](../adr/) and link the decision from the relevant page.
- When a benchmark changes a proposed setting, add the measurement to the [evaluation page](Evaluation.md) and explain the adjustment.

The [architecture](../ARCHITECTURE.md), [first design decision](../adr/0001-rust-bm25-first.md) and [M1 task](../CODEX_TASK_01.md) describe the constraints behind the plan.
