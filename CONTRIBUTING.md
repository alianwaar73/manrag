# Contributing to manrag

Start with the [development setup](README.md#ubuntu-2604-development-setup), [architecture](docs/ARCHITECTURE.md) and [roadmap](docs/ROADMAP.md). The [GitHub Wiki](https://github.com/alianwaar73/manrag/wiki) tracks progress and local verification.

## Start a topic branch

M1 merged in [PR #1](https://github.com/alianwaar73/manrag/pull/1). Open each new fix, feature or documentation change against `main`. Start from a clean checkout and use a short-lived branch for one focused change. Contributors with push access can run

```bash
git switch main
git pull --ff-only origin main
git switch -c fix/option-parsing
```

If you use a fork, clone your fork as `origin`. Add the project once with `git remote add upstream https://github.com/alianwaar73/manrag.git`, then use `git fetch upstream` and `git switch -c fix/option-parsing --no-track upstream/main`. Push the topic branch to your fork.

Use a descriptive name such as `fix/option-parsing`, `feat/search-filter` or `docs/install-guide`. Keep commits independently testable and avoid rewriting shared history.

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

1. Inspect `git status`, stage the intended files and run `git diff --cached --check` and `git diff --cached`. Commit the change, then use `git push -u origin HEAD` to publish the topic branch.
2. In GitHub, choose **Pull requests → New pull request**. Set **base** to `alianwaar73/manrag:main` and **compare** to your topic branch. Review **Files changed** for unrelated changes or generated content.
3. Give the PR a concise title. Describe the problem, behavior change, linked issue if applicable, commands run, results and remaining limitations. Use a draft while work is incomplete. Include [evaluation evidence](docs/EVALUATION.md) for ranking changes.
4. Mark it ready for review when the scope is complete. Request review from a collaborator when available. Push fixes to the same branch, answer comments and resolve conversations after addressing them. Request another review after substantial changes.
5. If the base has moved, fetch and merge the current base into the compare branch. Resolve conflicts there, repeat local checks and push. Close a superseded PR with a link to its replacement.

## GitHub Actions

The [Rust CI workflow](.github/workflows/ci.yml) tests the proposed merge when a PR targets `main` and runs again when new commits reach that PR. Pushing a topic branch alone does not trigger this workflow. A separate push run checks the resulting commit on `main`. Tags matching `v*` also trigger [release checks](docs/RELEASING.md).

Open **Checks → Rust checks** on the PR to inspect a failure. Read the first failing step, reproduce it locally and push a fix. Use **Actions → Re-run failed jobs** for transient runner or download failures. Verify the latest commit passed before merging. If a check is missing, check the base branch, merge conflicts, Actions permissions and any pending approval for a fork.

The job uses a read-only token and synthetic test data. It fetches locked dependencies before running Cargo checks offline. Keep action references pinned to reviewed commit SHAs. Never expose secrets to PR code or run untrusted PR code with `pull_request_target`.

## Merge and follow up

- Check the final diff, review conversations and latest **Rust checks** result. Where repository rulesets are available, require pull requests and the **Rust checks** status on `main` after its first successful run.
- Use **Create a merge commit** to preserve the individual commits. Verify the push run on `main`. Investigate failures before releasing. Merging a PR does not publish a release. Follow the [release guide](docs/RELEASING.md) for tags and publication.
- Once the topic is merged and no other PR relies on it, select **Delete branch** on GitHub. In a direct checkout, run the following with your actual branch name. If using a fork, pull from `upstream` instead of `origin` to update `main`.

```bash
git switch main
git pull --ff-only origin main
git fetch --prune origin
git branch -d fix/option-parsing
```

If Git refuses the deletion, inspect `git log --oneline main..fix/option-parsing` for work that still needs to be merged.

## Maintain the wiki

Keep setup instructions, architecture decisions, release policy and tests in this repository through PRs. Record milestone summaries, links to merged PRs and dated measurements in the [GitHub Wiki](https://github.com/alianwaar73/manrag/wiki). Omit local transcripts, personal paths and manual text.

Wiki editors can use the Wiki tab or clone its separate repository alongside the application. From the application root, run once

```bash
git clone https://github.com/alianwaar73/manrag.wiki.git ../manrag.wiki
```

In the wiki checkout, pull with `git pull --ff-only`, edit the Markdown, review the diff, then commit and push to its default branch. Changes there go live independently of application CI. Verify navigation and links on GitHub. Contributors without wiki write access can suggest edits in a project issue.
