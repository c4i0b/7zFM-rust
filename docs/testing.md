# Testing (live)

## Pyramid

- Unit: pure functions in the core crate against committed fixtures. The parser tests parse the captured `-slt` listing, not synthesized strings; the pure error predicates (`is_password_error`, `is_overwrite_error`), `validate_add_options` and `child_entries` filtering are pinned here too. Anything that needs no process and no window belongs here
- Integration: the process runner layer, real `7zz` on a real archive (the image provides the binary, CI installs it via `tools/ci-setup.sh`). This layer owns 7zz effects: the `-ao` modes, password success/failure through both runners (including the streaming mapping in `process_errors.rs`), explicit directory entries in the listing, and the add-dialog switch effects. argv equality in a unit test pins construction only, never an effect
- UI headless: the GUI crate's render and behavior, tested with egui_kittest against the widget tree. No display, it runs in the tooling container and CI. It asserts dispatch, dialogs, status, worker slots and rendered state only. File operations run through a recording `fs_ops` fake that captures the `FsOp` and the chosen `FileOverwrite` instead of touching disk; exactly one real-FS smoke per family (copy, delete) pins the real provider wiring. File contents, pure predicates, validation and `child_entries` filtering are not asserted here
- Manual: the GUI, exercised with `just run path/to/archive.7z`

A behavior is pinned at the cheapest layer that can observe it. No behavior is tested twice on purpose: each real-FS effect has one core integration pin, each pure check one core unit pin, and each UI-only claim one kittest pin.

## Commands at the UI layer

The command registry (architecture.md) has landed: kittest tests in `crates/sevenz-fm/tests/ui.rs` assert that a widget interaction dispatched the expected command (`App::last_command`) and that its effect rendered. Dispatch and rendering are pinned at this layer; parser and command behavior stay at their layers. File-operation tests drive the same registry through the recording `fs_ops` fake, so they pin the dispatched `FsOp`, the overwrite choice, the dialog, status and slot without duplicating the core filesystem effects.

## Guardrails

Each guardrail is a rule the codebase already enforces somewhere; this section states it so it stays enforced. AGENTS.md carries the one-line versions.

1. Effect verification, not argv equality: a switch or option is only verified when an integration test against real 7zz asserts its actual effect. An argv-equality unit test (comparing the built command vector) pins construction, not behavior, and may not be cited in documentation as verification. Enforced by the split between `tests/` (real 7zz, filesystem effects) and unit tests in the core crate; documentation follows this wording (features.md).
2. Paths after `--` with `-spd`: every archive path and every name originating from an archive or the user is a positional argument after `--`; the two builders that accept user paths (add and extract) also pass `-spd`. The order is switches, `--`, archive, then paths; `list` and `test` take no user paths, emit switches, `--`, archive and no `-spd`, and `-o<dest>` stays a switch before `--`. No exceptions unless explicitly documented and covered by a real integration test. Enforced centrally in `crates/sevenz-fm-core/src/command.rs`, the only module that produces argv; effect-tested against real 7zz 26.06 in `crates/sevenz-fm-core/tests/path_safety.rs` with relative `-arc.7z`/`@arc.7z` archives, adversarial entry names, split volumes, and the password and overwrite variants. The argv-equality unit tests pin the shape only, not verification (guardrail 1).
3. No blocking call in render: dialogs (rfd), archive listing and process waiting never run inside the GUI render pass; they run in worker threads and land results through channels with a repaint notification. Enforced by the worker-slot design in `crates/sevenz-fm/src/lib.rs`, pinned in `crates/sevenz-fm/tests/ui.rs`.
4. No secrets in output: passwords never appear in `Debug` output, logs, tracing fields or error messages; the dialog's password fields are cleared after dispatch. Enforced by the manual `Debug` impls for `AddOptions` and `ExtractOptions` in the core crate and the same for the GUI dialog, pinned in `crates/sevenz-fm/tests/ui.rs` (`add_dialog_debug_never_leaks_the_passwords`, `request_add_clears_the_password_fields_after_dispatch`).
5. Upstream-derived behavior: behavior is derived from reading the upstream 7zFM source or real 7zz output, never from memory; the commit that lands it cites the upstream file in its body. Enforced by review and the Sources section in features.md.
6. Name the 7zz version: documentation claims about 7zz behavior name the exact 7zz version tested. The version itself is read from the Containerfile ARGs (development.md), never transcribed.
7. Bump touches Cargo.lock only: the weekly bump modifies `Cargo.lock` and nothing else; any other version or file change requires the owner's explicit decision. Enforced by the dirty-tree and staged-file checks in `tools/bump.py`, unit-tested in `tools/test_bump.py`.
8. Automation failures fail: a failing automation step must fail the job; an error is never converted into a successful "nothing to do" result. The only exit-0 no-op is a genuine empty diff (`nothing to bump`); every real failure (cargo, gate, git, gh) exits non-zero. Enforced in `tools/bump.py` and the workflow step conditions in `.github/workflows/bump.yml`.
9. One behavior, one layer: the same given/when/then at two layers is a tax, not safety. Red: a cheap-layer pin was added while the expensive one stayed, so the claim had two owners. Enforced by the pyramid above and the duplicate-removal DoDs in tasks.md.
10. Pure logic and validation never go through the widget layer; a widget crate with no unit layer is a smell. Pure predicates, sorting, selection and validation are pinned in core; the UI suite asserts only dispatched commands, rendered state and worker slots. Enforced by `sevenz-fm-core::model`/`options` unit tests and `crates/sevenz-fm/tests/ui.rs`.
11. The UI layer asserts dispatch, render and state, not file contents or 7zz effects: exactly one real end-to-end smoke per family covers the real adapter. Enforced by the recording `fs_ops` fake and the single copy/delete smokes in `crates/sevenz-fm/tests/ui.rs`.
12. Committed fixtures derived from each other need an agreement test, or they drift silently. Enforced by `the_committed_slt_fixture_agrees_with_real_7zz` in `crates/sevenz-fm-core/tests/list.rs`.
13. Async seams must terminate: fakes never leave a worker blocked on a gate, split them by capability (completing vs cancelable), bound every wait and make its failure diagnosable, and give temp paths unique RAII cleanup. Red: a cancel test blocked because its fake joined a completing worker's gate. Enforced by the two op-runner fakes in `ui.rs`, `wait_for`'s deadline and `tests/common::TempDir`.
14. A deleted duplicate pin must name the surviving pin in the commit body. Red: coverage was silently lost when the expensive test was removed. Enforced by review against the deletion list in the commit message.

## Fixtures

- Fixtures are captured from real 7zz output, never invented and never hand-edited. Regenerate with `just fixture`
- The capture runs the image's 7zz, so the fixture matches the engine version under test. When the image's 7zz version changes, regenerate and re-review the parser: format changes surface here first
- The listing fixture is committed, so parser tests run offline and on any machine without 7zz
- `crates/sevenz-fm-core/tests/list.rs` pins agreement between the committed text fixture and the real 7zz listing of the committed archive: `parse_slt(list_archive(sample.7z))` must equal `parse_slt(sample.slt.txt)` (header paths differ by invocation, entry fields must not). Drift fails there first; regenerate with `just fixture`, never by hand
