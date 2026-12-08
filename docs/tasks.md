# Tasks (live)

Orchestration queue for delegated work. One block per task: scope, Definition of Done, status. Subagents own a task end to end (TDD, `just check`, commit, push) and flip the status when their DoD is met. New tasks enter at their priority spot. High-level ordering stays in roadmap.md; this file adds delegation detail.

## Workflow for every task

- Read `AGENTS.md` first and follow it strictly
- TDD: write/adjust the failing test before the fix, red then green
- `just check` must pass before committing; one focused commit per task
- Push to `origin main` when the DoD is met
- Update `docs/roadmap.md` (and the doc the task touches) in the same commit
- Never start a post-hardening roadmap feature while hardening tasks remain open here

## Open

### H4: GUI never blocks the frame

Status: open. Blocks: none.

Move every blocking call out of `App::render` in `crates/sevenz-fm/src/lib.rs`:

- the five `rfd::FileDialog` sites (top Open, extract Browse, add-dialog archive Browse, Add files…, Add folder…) become background dialog workers that deliver results through a channel; a dialog outcome maps to a registry `Command` (add the missing variants: dialog request, set add-dialog archive path, add files to dialog, add folder to dialog)
- `open_archive`/`reload` (currently `7zz l -slt` on the UI thread) becomes a background listing worker with a pending status; results land through a channel
- workers call `ctx.request_repaint()` when delivering (capture the `egui::Context` once in render; keep the existing 100 ms poll as fallback, not the only mechanism)
- concurrent-operation policy: reject (visible error message) a second op of the same kind while one is running — extract, add, listing and dialog each have one slot; results of one op must never overwrite another's state
- injectable seams (pub fields, defaulting to the real rfd/7zz calls) so kittest can drive dialog outcomes, listing results and op results headlessly without real dialogs or process timing races
- disconnected channels (worker died without reporting) surface an error, not silence

DoD:

- `App::render` contains no `rfd`, no `list_entries`, no process waiting; all five dialog sites and listing go through workers
- kittest UI tests pin: browse buttons do not block render; dialog outcome dispatches the right command; cancelled dialog dispatches nothing; listing is async (pending status, then entries); a second listing is rejected; a second extract/add while one runs is rejected with a visible message; worker success and error delivery; worker completion after UI state changes does not clobber the newer state
- existing tests keep passing (adjust only where the behavior legitimately changed)
- `just check` green, one commit, roadmap updated, pushed

### H5: Parser and process robustness

Status: open. Blocks: none.

- `parse_slt` in `crates/sevenz-fm-core/src/lib.rs`: stop splitting on `"\n\n"`; parse line-by-line handling LF and CRLF, empty input, empty directories, missing/optional metadata, malformed output predictably, and entry names containing newlines (7zz `l -slt` mangles these: verify with real 7zz how a newline filename is listed before coding)
- capture fixtures with `just fixture` from real 7zz, including a difficult filename with a newline and non-ASCII names; never hand-edit; add regression tests on the captured fixture
- evaluate `-sccUTF-8` / `-scsUTF-8` against real 7zz with non-ASCII filenames for listing and add; adopt only with evidence (record evidence in the commit body), otherwise do not add
- `run_sevenz` errors: distinguish "password required" (7zz exit 2 + stderr wording) and overwrite-prompt failures; surface clear specific errors; record the remaining interactive-prompt limitation in `docs/roadmap.md`

DoD: real-7zz fixture-backed parser tests for LF, CRLF, newline names, Unicode, empty input, empty dirs, missing metadata, malformed input; encoding switches decided on evidence; clear password-required/overwrite errors with tests; `just check` green, one commit, roadmap updated, pushed.

### H6: Bump simplification

Status: open. Blocks: none. Do not modify `Containerfile`, `compose.yml`, `rust-toolchain.toml`.

Rewrite `tools/bump.py` (keep path, keep `just bump` recipe, stdlib only, ~100 lines max) to exactly: `cargo update` (only Cargo.lock may change) → if no diff, print `nothing to bump` and exit 0 (no branch/commit/PR) → run `just check` (reuse the recipe; fail the script loudly on gate failure, no commit, no PR) → branch `bump/<date>`, one commit containing only Cargo.lock → push + `gh pr create` with the Updating/Adding/Removing lines from real cargo output and `git diff --stat` → write `bumped=true` to `$GITHUB_OUTPUT` only after the PR exists; the script never merges.

Remove: image-tag logic, Docker Hub/quay lookups, `CURRENT` table, other package managers, manifest edits, auto-merge, `--dry-run`, `--no-pr`, `--no-merge`, SKILL.md references.

First capture a real `cargo update` output (tooling container) as a fixture; rewrite `tools/test_bump.py` against it (mock external git/gh/gate; real captured cargo text for summary parsing); test: no-change, changes, summary lines, gate failure (no commit/PR), git failure, gh failure, `$GITHUB_OUTPUT`, only-Cargo.lock-modified.

Fix `.github/workflows/bump.yml`: no if/else exit-code trick — the step runs `python3 tools/bump.py` so any error fails the job; merge step gated on the `bumped` output only; remove the `gh pr view "bump/<date>"` guessing; keep permissions, concurrency, SHA-pinned checkout. Note in `docs/development.md` (weekly bump section rewritten) and `docs/stack.md` (the eframe/egui_kittest/rfd 0.x lockstep note). Local `just bump` stays usable: it runs bump.py in the container but the script's git/gh calls require host-side credentials — if broken in practice, report evidence, do not add just/podman/gh to the image.

DoD: rewritten script ≤ ~100 lines; tests as listed; workflow fails on real errors; docs accurate; `just check` (incl. tools-test) green, one commit, roadmap updated, pushed.

### H7: Documentation and guardrails

Status: open. Blocks: H8 index entry can be written when H8 lands.

- roadmap.md: command registry in Done (already), GUI non-blocking and parser/process gaps recorded per items 4-5 (covered by H4/H5 commits; verify), no unfinished work marked done
- features.md: update-mode table uses the four upstream names (done in H1; verify), remove any blanket "verified" claim — distinguish implemented/tested/unverified
- development.md: reconcile the SHA-pinning claim with `dtolnay/rust-toolchain@stable` in ci.yml/release.yml (pin the action or fix the claim; prefer pinning with the real SHA)
- docs/README.md: index every doc with trust labels
- testing.md: add a `Guardrails` section; AGENTS.md: add one concise rule per item (the 8 guardrails: real-7zz effect verification vs argv equality; `--` + `-spd` for every archive/user path; no blocking call in render; no secrets in Debug/logs/errors; upstream-derived behavior with citation; 7zz claims name the tested version; bump touches Cargo.lock only; failing automation fails the job)

DoD: docs match reality, every claim verified, guardrails present in both files, `just check` green, one commit, pushed.

### H8: Architectural proposal (write only, no implementation)

Status: open. Blocks: none.

Create `docs/decisions.md`: CLI vs 7z.so/library FFI vs hybrid, short and decision-oriented (benefits, limitations, risks per option; migration path sketch). Index in docs/README.md with trust label `proposal`. Stop after the proposal — the decision is the user's.

DoD: doc exists, indexed as `proposal`, no backend code touched, `just check` green, one commit, pushed.

## Done

- H1: update modes (commit 9109a7c)
- H2: argument injection (commit a6c39d5)
- H3: password handling (commit a22bda7)
