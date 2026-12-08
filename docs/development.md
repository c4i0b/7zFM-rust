# Development (live)

## Host contract

The host provides only `just`, `podman`, and `gh`. Everything the work needs (Rust toolchain, clippy, rustfmt, git, the official 7zz binary) is baked into the tooling image built from the Containerfile. GitHub operations (PRs, releases, workflow dispatch) run through the host `gh`.

Every recipe runs through the runner prefix (`podman compose run --rm tooling`). CI and other direct environments set `PROJECT_DIRECT=1` to run recipes host-side.

`just --list` is the command reference. Recipe names are not transcribed into docs: when a recipe is added or renamed, this file does not change, `just --list` already answers.

## Toolchain selection

The repo carries `rust-toolchain.toml`. The Containerfile installs the toolchain from the repo directory so rustup reads that file, then adds the components. Without this order the image looks complete but the first clippy run downloads a toolchain at runtime.

## 7zz single source

The 7zz version and digest live only in the Containerfile ARGs (`SEVENZ_VERSION`, `SEVENZ_SHA256`). `tools/install-7zz.sh` parses them, so CI installs the exact same binary the image bakes. Never transcribe the version or digest into another file: a second copy is drift scheduled.

## Credentials

Two mounts, both read-only:

- `~/.cargo/credentials.toml` into the image's cargo home, so `cargo publish` works from inside a run. `just auth-check` fails early when the host file is missing (a missing bind source becomes a directory and breaks publish confusingly)
- `~/.config/gh` into the ephemeral HOME, so containerized git operations can call gh and push from the container. The image bakes a repo-agnostic git identity and the gh credential helper. Normal development uses the host `gh`, not this mount

Pushes and keyring-based credentials stay host-side. Never bake tokens into the image.

## Weekly bump

`tools/bump.py` (from the dependency-bump skill) runs `cargo update`, fixes non-current image tags and opens a PR after the repo's cheap checks. Three surfaces, one flow:

- local: `just bump` (container, uses the gh mount)
- scheduled: `.github/workflows/bump.yml` (weekly, gate-in-job mode: GITHUB_TOKEN PR events do not trigger CI, so the job runs the checks itself and merges explicitly)
- `tools/bump.py` derives nothing from container-only paths, so all three stay interchangeable

What counts as current for an image tag is resolved live at bump time, not from a hand-maintained list: the official `library/*` families (rust, python, node, golang, debian, alpine) from the Docker Hub tags API, ubi from Red Hat's quay-backed registry (the pinned repo plus a probe of the next major). Offline or on registry failure the `CURRENT` fallback in `tools/bump.py` applies. Unit tests for the pure selection logic live in `tools/test_bump.py`.

## Development policy

- Test-first, always: the test is written or adjusted before or with the implementation. Code never lands bare
- Cheapest layer first: before writing a test, decide which pyramid layer sees the behavior (testing.md) and write it there and only there
- Refactor for testability: if a behavior can only be verified at an expensive layer, introduce the seam (constructor, port, injection) first. Modularity is the consequence, not the goal
- Warnings are fixed at root cause, dead code is deleted, nothing is commented out
- Fixes outlive the incident: one definition per repeated constant, and match-driven edits fail loud when the pattern drifts

## CI

`.github/workflows/ci.yml` is the change gate: direct mode (`PROJECT_DIRECT=1`) plus `tools/ci-setup.sh` (just and 7zz from the Containerfile ARGs). Actions are pinned by commit SHA.

`.github/workflows/release.yml` is the on-demand release: the build job runs the full gate then packages the stripped binary and the generated notes as an artifact; the release job publishes it through `tools/publish-release.sh` (create or update, then verify the shipped bytes). The notes come from `tools/release-notes.sh`, unit-tested in `tools/test_release_notes.py`.
