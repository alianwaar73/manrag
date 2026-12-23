# Contributing to manrag

Start with the [development setup](README.md#ubuntu-2604-development-setup), [architecture](docs/ARCHITECTURE.md) and [M1 acceptance criteria](docs/ROADMAP.md#m1--local-document-ingestion-and-lexical-retrieval). The [project wiki](https://github.com/alianwaar73/manrag/tree/docs/project-wiki/docs/wiki) tracks progress and local verification.

## Choose the pull request base

During M1, `m1-retrieval-engine` collects the ingestion and retrieval work. Before M2 begins, merge the completed milestone into `main` through one pull request.

| Change | Base | Compare |
| --- | --- | --- |
| A focused M1 contribution | `m1-retrieval-engine` | Your topic branch |
| Complete M1 milestone | `main` | `m1-retrieval-engine` |

The maintainer can continue pushing tested increments to `m1-retrieval-engine`. For a separate contribution, start from the current integration branch. For example, to work on option parsing from a clean checkout, run

```bash
git fetch origin
git switch -c fix/option-parsing origin/m1-retrieval-engine
```

Use a descriptive branch name and small, independently testable commits. Avoid rewriting shared branch history.

## Prepare a change

- Preserve the offline runtime and existing CLI behavior. Pass program arguments through `std::process::Command` and treat manual text as untrusted data.
- Add synthetic fixtures for changed behavior, including relevant error cases. Keep installed manuals, indexes, model weights and generated Rust documentation out of Git.
- Document public Rust APIs with rustdoc. Record important design decisions in [docs/adr](docs/adr/) and explain dependency costs on the ThinkPad X240. Commit `Cargo.lock` when dependencies change.
- Report resource measurements for changes to ingestion or retrieval. Include the build profile, machine, workload, elapsed time and peak RSS.

Run these checks at the repository root with Rust, rustfmt, Clippy, man-db, groff, gzip, xz and coreutils available.

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
git diff --check
```

`cargo test` includes rustdoc examples. Use `cargo doc --no-deps --open` to inspect the API. For offline verification on x86_64 Linux, first fetch dependencies with `cargo fetch --locked --target x86_64-unknown-linux-gnu`, then run `cargo test --locked --offline`.

## Open and manage a pull request

1. Inspect `git status` and the staged diff. Commit the intended files, then use `git push -u origin HEAD` to publish a new topic branch.
2. In GitHub, choose **Pull requests → New pull request**. Check the base and compare branches against the table above. Review **Files changed** for unrelated changes or generated content.
3. Give the PR a concise title. Describe the problem, behavior change, linked issue if applicable, commands run, results and remaining limitations. Use a draft while work is incomplete. Keep a single milestone PR open as new M1 commits arrive.
4. Mark it ready for review when the scope is complete. Request review from a collaborator when available. Push fixes to the same branch, answer comments and resolve conversations after addressing them. Request another review after substantial changes.
5. If the base has moved, fetch and merge the current base into the compare branch. Resolve conflicts there, repeat local checks and push. Close a superseded PR with a link to its replacement.

## GitHub Actions

The [Rust CI workflow](.github/workflows/ci.yml) runs on pushes to either shared branch and on pull requests targeting either branch. A push checks the branch itself. A PR run checks the proposed merge. Both can appear for an open milestone PR.

Open **Checks → Rust checks** on the PR to inspect a failure. Read the first failing step, reproduce it locally and push a fix. Use **Actions → Re-run failed jobs** for transient runner or download failures. Verify the latest commit passed before merging. If a check is missing, check the base branch, merge conflicts, Actions permissions and any pending approval for a fork.

The job uses a read-only token and synthetic test data. It fetches locked dependencies before running Cargo checks offline. Keep action references pinned to reviewed commit SHAs. Never expose secrets to PR code or run untrusted PR code with `pull_request_target`.

## Merge and follow up

Follow the [release guide](docs/RELEASING.md) for version selection, tag checks and publication. The first planned release is `v0.1.0` from the completed M1 merge on `main`.

- Check the final diff, review conversations and latest **Rust checks** result. Where repository rulesets are available, require pull requests and the **Rust checks** status on `main` after its first successful run.
- For a focused topic PR, merge into `m1-retrieval-engine` and delete the topic branch once its work is included.
- For the milestone PR, attach the [offline evaluation](docs/EVALUATION.md), including the 8-of-10 evidence target, citation checks and X240 measurements. Verify the M1 [task deliverables](docs/CODEX_TASK_01.md). Use **Create a merge commit** to retain the individual M1 commits on `main`.
- Verify the post-merge run on `main`, update the wiki with the PR link and results, and sync locally with `git switch main` followed by `git pull --ff-only origin main`. Start M2 from the updated `main` once M1 is accepted.
