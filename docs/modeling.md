# Modeling and delegation rules (live)

How the vanilla rewrite is built. Read before picking up any task in `docs/tasks.md`; the task owns the behavior, this doc owns the shape.

## Shape of the port

- One panel only. No F9, dual panels, tree pane or breadcrumb; the owner removed the right-side address arrow.
- Stock egui 0.38 and fastframe v0.20.0. No egui fork, no `[patch.crates-io]`, no extra look: `Look::studio().with_theme(Theme::studio())` only, `Automatic`/`Light`/`Dark` via `egui::ThemePreference`, zoom 1.15.
- Linux only. No Windows/macOS work, no wine GUI, no `--smoke` path.
- Icons are Remix glyphs from `iconflow` with the pack font embedded. No host icon lookup, no desktop/theme names in code; Outline in light mode, Filled in dark, drawn in the theme foreground.

## Test pyramid

- Pure behavior in `sevenz-fm-core` at the unit layer: sorting, selection, paths, validation, formatting.
- Real 7zz effects in core integration tests. An argv-equality assertion is not effect verification and is never cited as such.
- GUI behavior in `sevenz-fm-next` with `egui_kittest`: AccessKit queries, `insta` textual snapshots and `Rect` structural assertions. No screenshot gate, no visual snapshot as a pass criterion.
- One behavior pinned at one layer only. Do not duplicate a core effect at the UI layer or vice versa.

## Non-negotiable seams

- No blocking call in render: no dialogs, process waits, archive listing or filesystem walks. Workers + channels + a repaint notification.
- Every path or name from the archive or the user reaches 7zz after `--` and with `-spd` where the command supports it; the core command builders are the sole argv producer.
- Secrets never appear in `Debug`, logs, tracing fields, errors or status text; redaction is unit-pinned.
- Behavior comes from the upstream source or real 7zz output, never memory; cite the upstream file in the commit body.
- Documentation claims about 7zz name the exact version tested; live values are read from their source, not transcribed.

## TDD and delegation

- A subagent writes or adjusts the test before the implementation, then runs the tests related to its task.
- After those tests pass, run the full gate: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, tools-test and parity. `just check` is the reference.
- Commit and push once the related tests and the full gate are green; never push a red tree.
- One commit per task, with a body that cites upstream evidence and the validation run.
- Update the task file status and the `docs/tasks.md` row in the same commit; update `docs/roadmap.md` when user-visible behavior lands or is dropped.
- Tasks marked `deferred` need owner review before work starts. Ask the owner before touching the non-goals above.
- The compose container cannot see a linked worktree `.git`, so the pre-commit hook fails there: run the full gate manually, then commit with `--no-verify`. Say so in the commit body.
