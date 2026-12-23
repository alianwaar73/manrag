# Releasing manrag

This guide uses **0.1.0** as the first release example. [M1 merged in PR #1](https://github.com/alianwaar73/manrag/pull/1). The version in [Cargo.toml](../Cargo.toml) identifies a build. Publication requires a separate tag and GitHub release. A development build can already report 0.1.0.

## Choose a version

Use [Semantic Versioning 2.0.0](https://semver.org/) with a numeric `MAJOR.MINOR.PATCH` in Cargo and a matching `vMAJOR.MINOR.PATCH` Git tag. The compatibility surface includes documented CLI commands, flags, exit behavior, citation fields and public Rust APIs. Document index migrations separately from the package version.

| Change | After 1.0.0 | During initial 0.x development |
| --- | --- | --- |
| Compatible bug fix | Patch, e.g. 1.2.3 → 1.2.4 | 0.1.0 → 0.1.1 |
| Compatible feature or deprecation | Minor, e.g. 1.2.3 → 1.3.0 | 0.1.0 → 0.2.0 |
| Breaking change | Major, e.g. 1.2.3 → 2.0.0 | Bump the minor version and include migration steps |

Major zero signals an evolving interface. The 0.x rules above are project policy. Declare 1.0.0 when the documented interface and [public release criteria](ROADMAP.md#definition-of-done-for-public-10) are stable. Choose the largest applicable bump and reset lower components to zero. Milestone numbers do not determine version numbers.

## Prepare the release PR

1. Update the package version and [changelog](../CHANGELOG.md) together. For M1 retain the existing 0.1.0. Finalize the release heading with the planned date during review. Include upgrade instructions, limitations, supported platforms and any required index rebuild.
2. Run `cargo check --offline` after a version change and review `Cargo.lock`. Commit the lockfile with the manifest. Avoid unrelated upgrades.
3. Run the [contribution checks](../CONTRIBUTING.md#prepare-a-change) and `cargo build --locked --offline --release` sequentially. Check `target/release/manrag --version`. Exclude manual bodies, transcripts, generated indexes and model files.
4. Open the release PR from a topic branch into `main`. For 0.1.0, link the [offline evaluation](EVALUATION.md), including the 8/10 evidence gate, citations, negative case and X240 resource use. Resolve failures before merging. Verify the push run on the exact commit intended for release, including any fixes since the milestone merge.

## Tag and publish

Only a maintainer publishing an approved release should run these commands. From a clean checkout, verify the exact merged commit and confirm that the tag is unused. For 0.1.0 the commands are

```bash
git switch main
git pull --ff-only origin main
git log -1 --oneline
git ls-remote --tags origin refs/tags/v0.1.0
git tag -a v0.1.0 -m "manrag 0.1.0" HEAD
git push origin refs/tags/v0.1.0
```

Stop before tagging if the commit differs from the reviewed merge or the tag exists. The [Rust CI workflow](../.github/workflows/ci.yml) runs on `v*` tag pushes, checks the stable version format and membership in the history of `main`, repeats the Rust checks and compares the release executable's version with the tag. The workflow has read-only permissions. Wait for the exact tag run to pass.

In GitHub, open **Releases → Draft a new release**. Select the existing verified tag, title it **manrag 0.1.0**, and use the changelog entry, installation instructions, evaluation link and known limitations as notes. Review the draft before publishing. This process publishes source on GitHub. It does not upload to crates.io, deploy software or update existing local installs.

Verify the release points to the reviewed commit and test a clean checkout of the tag with `cargo install --path . --locked`. Record the release link in the wiki. Never move a published tag. Fix defects in a new release and document the affected version.
