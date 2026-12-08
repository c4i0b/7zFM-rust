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
- H4: GUI never blocks the frame (see roadmap hardening 4 for what landed)
- H5: parser and process robustness (see roadmap hardening 5 for what landed)
- H6: bump simplification (see roadmap hardening 6)
