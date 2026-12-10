# Development (live)

## Host contract

The host provides only `just`, `podman`, and `gh`. Everything the work needs (Rust toolchain, clippy, rustfmt, git, the official 7zz binary) is baked into the tooling image built from the Containerfile. GitHub operations (PRs, releases, workflow dispatch) run through the host `gh`. Windows CI jobs skip the container: the toolchain comes from the pinned action and the engine from the official release installer.

Every recipe runs through the runner prefix (`podman compose run --rm tooling`). CI and other direct environments set `PROJECT_DIRECT=1` to run recipes host-side.

`just --list` is the command reference. Recipe names are not transcribed into docs: when a recipe is added or renamed, this file does not change, `just --list` already answers.

## Toolchain selection

The repo carries `rust-toolchain.toml`. The Containerfile installs the toolchain from the repo directory so rustup reads that file, then adds the components. Without this order the image looks complete but the first clippy run downloads a toolchain at runtime.

## Gate freshness marker

A green `just check` writes a digest marker to `$(git rev-parse --absolute-git-dir)/sevenz-fm-gate-fresh`. The git directory cannot be committed and never shows in `git status`, and a linked worktree gets its own marker, so the marker can never be part of the digest it records.

The digest is a SHA-256 over a format version and two content listings:

- the index listing (`git ls-files -s -z`): the exact staged content a commit would record now
- the same listing from a throwaway copy of the index after `git add -A`: the working tree, including untracked non-ignored files with their contents and modes

On commit the hook recomputes the digest. Identical means the full gate already passed on exactly this staged tree and working tree, so the hook prints one line and skips it. Any difference re-runs the full gate, including a commit whose staged content differs from the tree the gate ran on; only a passing gate writes the marker. A first commit, a missing or unreadable marker and any tracked or untracked change always run the gate, and a failing gate still refuses the commit.

`SEVENZ_FM_GATE_CMD` overrides the gate command (default `just check`). `tools/test_gate_freshness.sh` uses it to inject a fake gate into throwaway repositories; it is a test seam, not part of the normal workflow.

The test script unsets `GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`, `GIT_OBJECT_DIRECTORY`, `GIT_ALTERNATE_OBJECT_DIRECTORIES`, `GIT_COMMON_DIR` and `GIT_CONFIG` before creating those repositories: a pre-commit hook inherits repository-location variables (a linked worktree sets `GIT_DIR` and `GIT_INDEX_FILE`), so an inherited `GIT_DIR` would make its `git init` and `git config` rewrite the host repo's config instead of the throwaway one. `tools/test_gate_freshness_git_env.sh`, wired into the tools tests, reruns it with all of those variables pointed at the host repository read-only and at a throwaway surrogate, and fails if either config changes. Its `SEVENZ_FM_T19_HOST_GITDIR` and `SEVENZ_FM_T19_HOST_WORKTREE` overrides redirect that host target to a surrogate so the red half of the regression can be run without touching the live config.

## 7zz single source

The 7zz version and digest live only in the Containerfile ARGs (`SEVENZ_VERSION`, `SEVENZ_SHA256`). `tools/install-7zz.sh` parses them, so CI installs the exact same binary the image bakes. Never transcribe the version or digest into another file: a second copy is drift scheduled.

## Credentials

One mount, read-only:

- `~/.cargo/credentials.toml` into the image's cargo home, so `cargo publish` works from inside a run. `just auth-check` fails early when the host file is missing (a missing bind source becomes a directory and breaks publish confusingly)

Pushes and GitHub operations stay host-side (`gh` on the host). Never bake tokens into the image.

## Weekly bump

`tools/bump.py` runs `cargo update`, and only `Cargo.lock` may change: a tree dirtied beyond the lockfile aborts the run, and a lockfile with no diff prints `nothing to bump` and exits 0 (no branch, no commit, no PR). When the lockfile moved, the script runs `just check` in the same job — GITHUB_TOKEN PR events do not trigger ci.yml, so the full gate must pass before the PR exists — then makes one commit containing only `Cargo.lock` on `bump/<YYYYMMDD>`, pushes the branch and opens the PR through `gh pr create` (body: the Updating/Adding/Removing lines filtered from the cargo output plus the diff stat). The script never merges; it writes `bumped=true` and `branch=` to `$GITHUB_OUTPUT` only after the PR exists, and any failure (cargo, gate, git, gh) exits non-zero so the job fails.

Two surfaces, one flow:

- scheduled CI (`.github/workflows/bump.yml`, weekly and dispatchable) is the supported path: it runs the script and, when the run succeeded and a PR was created, merges it
- local: `just bump` runs the same script inside the tooling container, but the gate (`just check`) and the push/PR steps need host-side tools and credentials (the git ssh key, `gh`); a local run stops loudly at the first missing piece instead of silently skipping

`cargo update` does not cross the minor versions of eframe, egui_kittest and rfd (0.x semver); those moves are deliberate manual changes (see the note in stack.md). Unit tests for the flow (mocked cargo/git/gh, real captured cargo output in `tools/fixtures/cargo-update.txt`) live in `tools/test_bump.py`.

## Development policy

- Test-first, always: the test is written or adjusted before or with the implementation. Code never lands bare
- Cheapest layer first: before writing a test, decide which pyramid layer sees the behavior (testing.md) and write it there and only there
- Refactor for testability: if a behavior can only be verified at an expensive layer, introduce the seam (constructor, port, injection) first. Modularity is the consequence, not the goal
- Warnings are fixed at root cause, dead code is deleted, nothing is commented out
- Fixes outlive the incident: one definition per repeated constant, and match-driven edits fail loud when the pattern drifts

## Development workflow

Rules for how tasks are run and verified, not for the shipped build. Build and CI stay unchanged: no new recipes, cache tricks, workflow edits or action pin changes.

- Worktrees only for tasks with genuinely disjoint file scopes (core-only, tooling-only). Default to sequential main-tree work for GUI and doc tasks: every task edits its own `docs/tasks/<ID>.md`, the `docs/tasks.md` index, `docs/roadmap.md` and `docs/gaps.md`, so a worktree cherry-pick needs manual conflict resolution on those hunks
- One file per task: `docs/tasks/<ID>.md` holds status, purpose, scope, dependencies, DoD and the landing note; `docs/tasks.md` holds only the index row (id, title, status, priority, link). Landing notes and superseded prose do not go back into the maintained docs; `docs/parity-checklist.md` is generated and exempt from the prose budgets. `tools/test_doc_size.py` runs in `tools-test` and fails on an oversized or unindexed doc
- Iterate with focused tests; run one full `just check` immediately before commit. The freshness marker already stops the pre-commit hook from repeating it on the same tree
- Orchestrator verification is `git status --short`, `git log --oneline` and greps for the claimed artifacts. Re-run the gate only when a report is suspicious, never by default
- Fold small bookkeeping (new task blocks, decision notes) into the owning task's commit instead of separate docs-only commits

## Runtime smoke

`7zfm-rust --smoke` is headless: it makes a unique temp dir, adds a file to a real archive with 7zz, lists and extracts the entry, tests the archive, verifies the extracted bytes and prints `smoke ok: add, list, extract, test`. Any failure prints the error and exits non-zero; the argument does not affect normal GUI launches. The gate pins it with `cargo test --test smoke_cli`; `release.yml` runs the downloaded Linux artifact with a bounded timeout before publishing. The exact command inside the distrobox, running the same stripped binary and verified 7zz 26.06 that the GUI launch below uses, is:

    distrobox enter 7zfm-rust -- 7zfm-rust --smoke

It succeeds there (T9a); the binary and 7zz live in `/usr/local/bin` in that box.

Windows acceptance uses the same `--smoke` mode in `tools/wine-smoke.sh`. The script reads `SEVENZ_VERSION` from the Containerfile, downloads the matching official x64 installer, verifies its digest against the GitHub release metadata through `gh`, extracts `7z.exe`/`7z.dll` with 7zz, copies the shipped `.exe` into the work directory and runs the pinned wine image from the script (a dedicated wine container, nothing installed in the shared tooling image). The container gets `WINEPATH=Z:\work` so the binary's PATH-based `7z.exe` resolution is exercised rather than bypassed with an override. The container is bounded at 90 s inside a 300 s outer timeout that also covers the image pull; any non-zero exit, crash or timeout fails, and stdout must be exactly `smoke ok: add, list, extract, test`. The image used for this acceptance carries wine 11.0; the host's wine 11.22 was not used.

The Linux release asset is built inside the image named by the Containerfile `FROM`, not on the GitHub runner: the runner's glibc produced a binary requiring `GLIBC_2.43`, which cannot start on Debian trixie's `GLIBC_2.41` (release run 48173186739). The pinned image keeps the asset runnable in the tooling container and the `7zfm-rust` distrobox.

The exact local acceptance command (the Windows binary was cross-compiled from this tree in a throwaway container with `x86_64-pc-windows-gnu` and mingw-w64 added there: no published Windows asset existed and ci.yml had no Windows artifact before this change):

    PATH=/tmp/opencode/t9b/bin:$PATH WINE_RUNTIME=podman \
      tools/wine-smoke.sh /tmp/opencode/t9b/acceptance \
      /tmp/opencode/t9b/7zfm-rust.exe

It printed `smoke ok: add, list, extract, test` on stdout and exited 0. The `7zz` on that PATH was a one-line wrapper invoking the tooling container's verified 7zz; CI gets it on PATH from `tools/ci-setup.sh` instead. CI runs the same script on `ubuntu-24.04` against the Windows artifact uploaded by the Windows job (`.github/workflows/ci.yml`), and `release.yml` gates publication on the same check against its packaged Windows asset.

GUI-start under wine is not part of the acceptance floor. Under Xvfb with software rendering, including a throwaway container with the lavapipe Vulkan ICD installed, the binary panics in winit's window creation on `RegisterDragDrop` with `E_NOINTERFACE` (0x80004002) before egui/wgpu renders. `xwininfo` shows only small helper windows, never the 900x600 viewport. This is a wine/winit drag-and-drop limitation, not proof of GUI parity; T9c decided GUI-under-wine out of scope for the as-is release, with the evidence and reason recorded in docs/decisions.md, and the headless smoke remains the acceptance floor.

Interactive testing uses the distrobox `7zfm-rust` (Debian trixie, matching the tooling image's glibc), holding the stripped release binary and the verified 7zz 26.06 in `/usr/local/bin`. Since T29, when `DISPLAY` is available and `SEVENZ_FM_WAYLAND` is not `1`, startup removes `WAYLAND_DISPLAY` and `WAYLAND_SOCKET` before eframe creates the event loop, so winit 0.30.13 selects X11/XWayland and file drop-in works. The plain launch therefore already picks the working backend:

    distrobox enter 7zfm-rust -- 7zfm-rust

The equivalent manual launch, useful when testing an older build that predates that default, is:

    distrobox enter 7zfm-rust -- env -u WAYLAND_DISPLAY DISPLAY=:0 7zfm-rust

T34 re-verified this exact command with host `DISPLAY=:0` and `WAYLAND_DISPLAY=wayland-1`: it added a real `7zFM-rust` window `0x01400002 ... 7zFM-rust` to `wmctrl -l` (the earlier T29 observation on 2026-12-08 was `0x01800002 ... 7zFM-rust`). The X11 path needs the X11 client libraries in the box: `libxkbcommon-x11-0` was installed for it, matching the required-X11-libraries list in WordCraft's README, the reference project whose XWayland DnD path T29 followed.

Native Wayland is opt-in, not the default, and not a supported drop target:

    distrobox enter 7zfm-rust -- env SEVENZ_FM_WAYLAND=1 7zfm-rust

It shows a short in-app notice that file drop needs XWayland; use File > Open archive or a panel there. The decision to default to X11/XWayland and leave native Wayland opt-in is T29 Part B in [docs/tasks/T29.md](tasks/T29.md): winit 0.30.13 delivers `DroppedFile`/`HoveredFile` only on its X11 backend (storytold/photocraft issue #386, emilk/egui issue #8805), and the winit backport/fork or an egui upgrade to winit 0.31 needed for native-Wayland DnD and OS-level drag-out is deferred. The T34 check confirmed the native failure too: even with `WAYLAND_DISPLAY=wayland-1`, the launch produced no new `wmctrl` window and exited immediately with only `libEGL warning: egl: failed to create dri2 screen`. Winit 0.30 removed `WINIT_UNIX_BACKEND`, so unsetting the Wayland variables is the supported way to select X11 without a fork. Native Wayland DnD is not claimed to work.

## Desktop integration

The Linux GUI can be exported as a desktop app from the `7zfm-rust` distrobox. Run this on the host (the script needs the distrobox CLI, `python3` and a built binary; it never creates or removes a box and fails loudly when the box, a source file or a required command is missing):

    tools/install-desktop.sh 7zfm-rust /path/to/7zfm-rust

The first argument is the box name (default `7zfm-rust`), the second the binary to install (default `target/release/7zfm-rust`, i.e. a release build made inside the tooling container; a downloaded Linux release asset can be passed instead). The 7zz copy comes from `SEVENZ_FM_7ZZ` when set, otherwise from PATH; it and the binary are installed into `/usr/local/bin` in the box. `python3` converts the committed `crates/sevenz-fm/src/assets/fm48.rgba` with the standard-library `zlib`/`struct` modules into `${HOME}/.local/share/icons/7zfm-rust.png` — the user icon directory, because `/usr/local/share/icons` in the box was not writable. The script writes `${HOME}/.local/share/applications/7zfm-rust.desktop` in the shared home, calls `distrobox-export --app` on its absolute path and prints the resulting host entry `${HOME}/.local/share/applications/7zfm-rust-7zfm-rust.desktop`. Re-running rewrites those same files instead of adding a second entry; `tools/test_install_desktop.sh` pins that behavior with fake `distrobox`, `distrobox-export` and `python3` commands, including loud failures on a missing binary, 7zz or box.

The desktop Exec line is `env -u WAYLAND_DISPLAY DISPLAY=:0 /usr/local/bin/7zfm-rust` because of the T29 decision above: winit 0.30.13 delivers drop events only on X11, so the entry forces XWayland for file drop-in, while native Wayland stays opt-in and is not a drop target. `StartupWMClass=7zFM-rust` matches the window title set in `main.rs`, so the generated PNG is attached to the running window.

The manual host fix that preceded the script converted the same RGBA asset to `${HOME}/.local/share/icons/7zfm-rust.png`, wrote the entry with that XWayland Exec, exported it with `distrobox-export --app` and corrected `StartupWMClass` afterwards. That fix was applied on the host only and is NOT in git; the script is the reproducible repo-side form of it, and those manual steps remain a fallback when the script cannot run.

## CI

`.github/workflows/ci.yml` is the change gate: its two check jobs use direct mode (`PROJECT_DIRECT=1`). On `ubuntu-latest` it runs the full `just check` gate with `tools/ci-setup.sh` (just and 7zz from the Containerfile ARGs); on `windows-latest` it runs the Rust part of the gate (fmt, clippy, tests) and a release build with the official 26.06 `7z.exe` installed by `tools/install-7zz-windows.ps1` and uploads that binary as a run artifact. The POSIX-only tool tests stay on Linux; the Windows job runs the real-7zz integration suite against the installed engine. Linux `sh` is dash in CI, so each tool script runs under the interpreter declared in its shebang (`bash` for the wine smoke test, `sh` for the POSIX gate-freshness and desktop-install tests), and `tools/test_shell_script_interpreters.py` fails when the recipe's interpreter drifts from that declaration. GUI tests that assert joined paths derive the expected strings from `std::path::PathBuf::join` instead of hard-coded separators, so one assertion covers both the Linux and Windows jobs. A third job on `ubuntu-24.04` runs the uploaded Windows binary under the wine container; it uses host-side tools only. The pin avoids the Docker 29 seccomp profile on `ubuntu-latest` (Ubuntu 26.04 / Linux 7.0) that refuses the socket call wine 11.0 makes during prefix creation and prints `wine: socket : Function not implemented`. The engine setup script previously failed to parse at line 17: `$asset:` inside a double-quoted string is not a valid PowerShell variable reference. It is now `${asset}:`; the digest check still throws on mismatch, and the stdlib unittest in `tools/test_install_7zz_windows.py` (part of `tools-test`) fails on any unbraced colon-variable interpolation in the script's double-quoted strings. The fix landed and remote runs get past Setup. T22 made every fake path in `crates/sevenz-fm/tests/ui.rs` platform-neutral through one `PathBuf::join` helper (the 31 separator failures in run 48175211747 are the red); run 48295143251 (https://github.com/c4i0b/7zFM-rust/actions/runs/48295143251) confirms `check (windows)` uploaded the artifact and the wine job passed the exact `smoke ok: add, list, extract, test` assertion on that pinned image. Every step that calls `tools/ci-setup.sh` receives `GH_TOKEN`, and `tools/install-7zz.sh` authenticates the release-asset download through `gh release download` with a bounded retry and a direct-URL fallback; the Containerfile `sha256sum -c` check still rejects a wrong binary. This replaced the bare `curl` of `https://github.com/ip7z/7zip/releases/download/$version/$asset`, whose unauthenticated redirect to `release-assets.githubusercontent.com` was rate-limited to HTTP 403 on shared runner IPs (run 48315248082). `tools/test_install_7zz.py` pins the authenticated path, the retried 403, the exhausted-403 failure, the untouched digest check and the token wiring. Run 48348065878 hit the other bare download: `https://just.systems/install.sh` itself, whose installer then fetched the just release without a token. `tools/ci-setup.sh` now downloads that installer to a temp file with three bounded retries, so a failed curl cannot be swallowed by a pipeline, passes `GH_TOKEN` to the installer as `GITHUB_TOKEN` for its own GitHub download, executes it with `bash` (run 48350989148 failed at the installer's array syntax under `sh`) and fails loud when the retries are exhausted; `tools/test_ci_setup.py` pins the retry, the token, the bash-only installer, the exhausted failure and the skip when just is already present. Actions are pinned by commit SHA. A blocking `parity` job on the same triggers regenerates the checklist, validates its test and command evidence against `cargo test -- --list`, and fails on a stale generated artifact (`git add -N .` plus `git diff HEAD --exit-code`); its PR feedback goes to `$GITHUB_STEP_SUMMARY` and one optional sticky comment whose failure never blocks. `.github/workflows/upstream-freshness.yml` is report-only, monthly and manually dispatchable: it compares the pinned upstream tag/commit and engine version, retries bounded reads, reports `UP_TO_DATE`, `UPSTREAM_CHANGED` (one bot-author-scoped deduplicated investigation issue) or `UPSTREAM_UNAVAILABLE` (inconclusive), and never gates a PR or updates the pin.

`.github/workflows/release.yml` is the on-demand two-platform release with two build jobs and two smoke jobs: Linux runs the full gate and packages the stripped `7zfm-rust-<tag>-linux-x86-64`, Windows runs the Rust gate and packages `7zfm-rust-<tag>-windows-x86-64.exe`, each into its own artifact. The `release` job waits for `build`, `linux-smoke`, `build-windows` and `windows-smoke`, requires both asset files and their named digest lines, composes notes for both assets and publishes both through `tools/publish-release.sh` (create or update, then verify every shipped byte). Any failed gate fails the release job: a red Windows build or wine smoke can never publish a one-asset release. The notes come from `tools/release-notes.sh`, unit-tested in `tools/test_release_notes.py`; it reads the exact 7zz version from the Containerfile ARG and the measured parity counts from `docs/parity.md`, names the wine smoke as the headless Windows floor and does not claim GUI parity. `tools/test_release_workflow.py` pins the four-job graph, both digest lookups, both notes arguments and both publisher asset paths. The publisher's create/update/verify path for multiple assets is pinned by `tools/test_publish_release.py` through a fake `gh` on PATH: both assets on create and update, a stale asset removed only after a successful query, a SHA-256 digest checked for each asset, and a non-zero exit with a message whenever an asset, its digest, a query or an upload is missing or fails. The stale-asset query is captured in a command substitution before the loop, because a failure inside a process substitution would not fail the job. The release job reads each artifact's digest with `tools/sha256-digest.sh`, which accepts both the standard `hash  name` line and Git Bash's binary-mode `hash *name` with CRLF and fails loud on a missing name; `tools/test_sha256_digest.py` pins both forms. The Windows engine version comes from the Containerfile ARG; its digest is read from the release asset metadata, so no digest is transcribed. The Linux build feeds a `linux-smoke` job that downloads the packaged artifact, runs `--smoke` against real 7zz with a bounded timeout and gates the release job; the Windows build feeds a `windows-smoke` job that runs the wine acceptance against its packaged asset with a bounded timeout and also gates the release job, without claiming GUI parity (T9c). `.github/workflows/ci.yml` uploads the Windows build's binary and runs that wine job on every PR/push. T40 completed the remote verification in run 48356226445 (https://github.com/c4i0b/7zFM-rust/actions/runs/48356226445): all five jobs were green and `https://github.com/c4i0b/7zFM-rust/releases/tag/v0.2.0` now carries both assets with SHA-256 digests matching the run artifacts and the notes. The Linux asset was rebuilt from the dispatch commit `5541e2d`, so its digest is `bf6c6b5669dea54a1326a8e1b6cc9a9f50fbb3be8b42cddedb236adcfbd44fb8` rather than the older T10 value; the Windows asset is `abe8f8fbfd48840472bc100de4a91813736026bfaf36ef8b1f689aac0308f8bb`.
