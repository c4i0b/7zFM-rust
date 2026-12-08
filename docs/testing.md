# Testing (live)

## Pyramid

- Unit: pure functions in the core crate against committed fixtures. The parser tests parse the captured `-slt` listing, not synthesized strings. Anything that needs no process and no window belongs here
- Integration: the process runner layer, real `7zz` on a real archive (the image provides the binary, CI installs it via `tools/ci-setup.sh`)
- UI headless: the GUI crate's render and behavior, tested with egui_kittest against the widget tree. No display, it runs in the tooling container and CI. It asserts rendering and interaction only, parser and command behavior stay at their layers (no overlap)
- Manual: the GUI, exercised with `just run path/to/archive.7z`

A behavior is pinned at the cheapest layer that can observe it. Nothing is tested twice on purpose.

## Commands at the UI layer

The command registry (architecture.md) has landed: kittest tests in `crates/sevenz-fm/tests/ui.rs` assert that a widget interaction dispatched the expected command (`App::last_command`) and that its effect rendered. Dispatch and rendering are pinned at this layer; parser and command behavior stay at their layers.

## Guardrails

Each guardrail is a rule the codebase already enforces somewhere; this section states it so it stays enforced. AGENTS.md carries the one-line versions.

1. Effect verification, not argv equality: a switch or option is only verified when an integration test against real 7zz asserts its actual effect. An argv-equality unit test (comparing the built command vector) pins construction, not behavior, and may not be cited in documentation as verification. Enforced by the split between `tests/` (real 7zz, filesystem effects) and unit tests in the core crate; documentation follows this wording (features.md).
2. Paths after `--` with `-spd`: every archive path and every name originating from an archive or the user is a positional argument after `--`; the two builders that accept user paths (add and extract) also pass `-spd`. The order is switches, `--`, archive, then paths; `list` and `test` take no user paths, emit switches, `--`, archive and no `-spd`, and `-o<dest>` stays a switch before `--`. No exceptions unless explicitly documented and covered by a real integration test. Enforced centrally in the command builders in `crates/sevenz-fm-core/src/lib.rs`; effect-tested against real 7zz 26.06 in `crates/sevenz-fm-core/tests/path_safety.rs` with relative `-arc.7z`/`@arc.7z` archives, adversarial entry names, split volumes, and the password and overwrite variants. The argv-equality unit tests pin the shape only, not verification (guardrail 1).
3. No blocking call in render: dialogs (rfd), archive listing and process waiting never run inside the GUI render pass; they run in worker threads and land results through channels with a repaint notification. Enforced by the worker-slot design in `crates/sevenz-fm/src/lib.rs`, pinned in `crates/sevenz-fm/tests/ui.rs`.
4. No secrets in output: passwords never appear in `Debug` output, logs, tracing fields or error messages; the dialog's password fields are cleared after dispatch. Enforced by the manual `Debug` impl for `AddOptions` in the core crate and the same for the GUI dialog, pinned in `crates/sevenz-fm/tests/ui.rs` (`add_dialog_debug_never_leaks_the_passwords`, `request_add_clears_the_password_fields_after_dispatch`).
5. Upstream-derived behavior: behavior is derived from reading the upstream 7zFM source or real 7zz output, never from memory; the commit that lands it cites the upstream file in its body. Enforced by review and the Sources section in features.md.
6. Name the 7zz version: documentation claims about 7zz behavior name the exact 7zz version tested. The version itself is read from the Containerfile ARGs (development.md), never transcribed.
7. Bump touches Cargo.lock only: the weekly bump modifies `Cargo.lock` and nothing else; any other version or file change requires the owner's explicit decision. Enforced by the dirty-tree and staged-file checks in `tools/bump.py`, unit-tested in `tools/test_bump.py`.
8. Automation failures fail: a failing automation step must fail the job; an error is never converted into a successful "nothing to do" result. The only exit-0 no-op is a genuine empty diff (`nothing to bump`); every real failure (cargo, gate, git, gh) exits non-zero. Enforced in `tools/bump.py` and the workflow step conditions in `.github/workflows/bump.yml`.

## Fixtures

- Fixtures are captured from real 7zz output, never invented and never hand-edited. Regenerate with `just fixture`
- The capture runs the image's 7zz, so the fixture matches the engine version under test. When the image's 7zz version changes, regenerate and re-review the parser: format changes surface here first
- The listing fixture is committed, so parser tests run offline and on any machine without 7zz
