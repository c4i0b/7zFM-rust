# 7zFM-rust

A Rust GUI for 7-Zip modeled after the Windows 7zFM, driving the official 7zz CLI. All builds, tests and lints run in the ephemeral tooling container. The host provides only `just`, `podman`, and `gh`.

Prefer extending a linked doc over growing this file. Only behavioral rules an agent must follow every session live here.

## Rules

- Test-first, always: the test is written or adjusted before or with the implementation
- `just --list` is the command reference. `just check` before every commit; the pre-commit hook skips it only when its freshness marker proves this exact staged tree already passed
- English for code, commits and messages
- No comments in source
- Fixtures are captured from real 7zz output with `just fixture`, never invented or hand-edited
- Tests find 7zz on PATH. Override with `SEVENZ_FM_7ZZ` for direct runs
- Test pyramid: pure functions in the core crate at the unit layer, the 7zz runner at the integration layer, the GUI headless at the UI layer (egui_kittest), manual via `just run`. Each behavior is pinned at one layer only. The GUI crate stays thin
- Before replicating 7zFM behavior, clone the upstream source into /tmp and read the original dialogs and panels first, never guess (see features.md, Sources)
- Drift: live values (7zz version and digest, image tags, recipe names) are read from their source (Containerfile ARGs, `just --list`), never transcribed into docs, README or workflows
- Drift: every new doc ships with an index line and trust label in docs/README.md. An unlinked doc is dead
- Drift: update docs/roadmap.md in the same commit that lands, changes or drops user-visible behavior
- Name mapping: repo `7zFM-rust`, binary `7zfm-rust`, crates `sevenz-fm` and `sevenz-fm-core`

## Guardrails

One line each; the fuller statements and enforcement pointers live in docs/testing.md, Guardrails.

- A switch or option is verified only by an integration test against real 7zz asserting its effect; an argv-equality unit test is not verification and is never cited as such in documentation
- Every path or name originating from an archive or the user reaches 7zz after `--` and with `-spd`; no exceptions unless documented and covered by a real integration test
- No blocking call (dialogs, archive listing, process waiting) inside GUI render
- Secrets never appear in Debug output, logs, tracing fields or error messages
- Behavior is derived from reading upstream source or real 7zz output, never from memory; cite the upstream file in the commit body
- Documentation claims about 7zz behavior name the exact 7zz version tested
- The bump process modifies Cargo.lock only; any other version or file change requires the owner's explicit decision
- A failing automation step must fail the job; never convert an error into a successful "nothing to do" result
- A parity claim is a catalog row plus a real test; the generated checklist is verified by the gate (testing.md guardrail 15)

## docs/

- [docs/README.md](docs/README.md): the index, with content descriptions and trust labels
- [development.md](docs/development.md): consult before touching tooling, workflows or credentials
- [architecture.md](docs/architecture.md): consult before adding crates or moving logic
- [testing.md](docs/testing.md): consult before writing tests
- [features.md](docs/features.md): consult when planning UI work
- [stack.md](docs/stack.md): consult when adding GUI features or dependencies
- Doc growth: `tools/test_doc_size.py` (tools-test) fails on an oversized doc or one missing from the docs index; budgets and the task-file index are declared in the script and docs/README.md. Source growth: the same script fails on a `crates/*/src/**/*.rs` file over 1800 lines
