# 7zFM-rust

A Rust GUI for 7-Zip modeled after the Windows 7zFM, driving the official 7zz CLI. All builds, tests and lints run in the ephemeral tooling container. The host provides only `just`, `podman`, and `gh`.

Prefer extending a linked doc over growing this file. Only behavioral rules an agent must follow every session live here.

## Rules

- Test-first, always: the test is written or adjusted before or with the implementation
- `just --list` is the command reference. `just check` before every commit (the pre-commit hook enforces it)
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

## docs/

- [docs/README.md](docs/README.md): the index, with content descriptions and trust labels
- [development.md](docs/development.md): consult before touching tooling, workflows or credentials
- [architecture.md](docs/architecture.md): consult before adding crates or moving logic
- [testing.md](docs/testing.md): consult before writing tests
- [features.md](docs/features.md): consult when planning UI work
- [stack.md](docs/stack.md): consult when adding GUI features or dependencies
