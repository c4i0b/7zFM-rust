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
- H7: documentation and guardrails (see roadmap hardening 7)
