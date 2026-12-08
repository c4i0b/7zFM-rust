# Roadmap (live)

High-level task list: what is done and what is planned, in the order it should be tackled. One line per task, no design detail here, that lives in the other docs.

## Maintenance rule

This doc moves in the same commit that lands, changes or drops a behavior: finished work moves from Planned to Done, new plans enter Planned at their priority spot. A PR that changes behavior and leaves this doc stale is incomplete. Task granularity stays at user-visible behavior, never internal refactors.

## Done

- tooling container, `just check` gate, CI, fixture capture (`just fixture`)
- core: `-slt` listing parser (`parse_slt`, `Entry`)
- core: listing runner (`list_archive`, `list_entries`) against real 7zz
- core: extract command builder and runner for selected paths
- GUI: archive shell — open by argument, Open button, file drop-in; entries grid with selection and drag; destination field with folder picker; drag-to-extract; async extract with status and error banner
- core: add-to-archive command builder and runner, full switch map, empty-paths guard
- GUI: add dialog — the full switch form with options summary, validation (archive path, files, password match) and async add
- GUI: command registry — named commands with a single `dispatch` path, widgets map to commands (kittest pins dispatch and effect)
- core: streaming 7zz runner (`sevenz_stream` with line/cancel/finish) and the `t` command builder/runner foundation
- release pipeline — on-demand workflow (`release.yml`), notes generator and idempotent publisher with post-publish verification
- hardening 1: update modes — the four upstream 7zFM modes, switches derived from upstream `k_ActionSet_*`, real 7zz tests assert archive contents and no stray files
- hardening 2: argument injection — `-spd` and `--` centralized in every command builder, real 7zz tests prove only intended entries are touched (`-aoa`, `@x.txt`, `*`, `a?b`, spaces, directory children)
- hardening 3: password handling — no safe non-argv channel exists (real 7zz probes), Debug redacted, passwords cleared after dispatch, `encrypt_filenames` without password refused (7zz would silently skip encryption), argv/memory limits documented
- hardening 4: GUI never blocks the frame — the five rfd dialog sites and archive listing run in worker threads, results land through channels with a repaint notification (100 ms poll as fallback); one slot per operation kind (dialog, listing, extract, add), a second op of the same kind is rejected with a visible message; `App::new` defers listing to the first frame; kittest pins every site through injectable dialog/lister/op-runner seams

## Hardening pass (blocking, before the planned items below; 1-4 done, see Done)

1. parser and process robustness — CRLF/newline/Unicode/edge-case `-slt` parsing (fixture from real 7zz), encoding flags evaluated with evidence, clear errors for password-required and overwrite prompts
2. bump simplification — Rust-only `cargo update` + `just check` + PR; remove image-tag/other-stack logic; fix workflow failure handling; tests on real captured cargo output
3. documentation and guardrails — roadmap/features/stack/testing/AGENTS/docs index corrected; SHA-pinning claim reconciled; enforceable guardrail rules added
4. architectural decision proposal — `docs/decisions.md` (CLI vs library FFI vs hybrid) indexed as `proposal`, no implementation

## Planned (in order, after hardening)

1. progress and cancel UI — stream 7zz output line by line into a progress dialog, cancel kills the process; wire the core streaming runner through the command registry
2. test operation UI — `7zz t` behind a toolbar action, reuses the progress dialog
3. language switch — TR/EN, the dialog strings only
4. Windows port — eframe already runs there, mostly packaging and path checks
5. file manager surface — dual panels, virtual folder navigation into archives, copy/move/delete, dialogs and settings; the whole 7zFM browsing side, last because it is the biggest and the dialogs must be solid first

## Out of scope

No archive logic in Rust: the 7zz contract (architecture.md) is fixed. No features beyond the as-is inventory in features.md.
