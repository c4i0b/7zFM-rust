# Testing (live)

## Pyramid

- Unit: pure functions in the core crate against committed fixtures. The parser tests parse the captured `-slt` listing, not synthesized strings. Anything that needs no process and no window belongs here
- Integration: the process runner layer, real `7zz` on a real archive (the image provides the binary, CI installs it via `tools/ci-setup.sh`)
- UI headless: the GUI crate's render and behavior, tested with egui_kittest against the widget tree. No display, it runs in the tooling container and CI. It asserts rendering and interaction only, parser and command behavior stay at their layers (no overlap)
- Manual: the GUI, exercised with `just run path/to/archive.7z`

A behavior is pinned at the cheapest layer that can observe it. Nothing is tested twice on purpose.

## Planned: commands at the UI layer

If the command registry described in architecture.md lands, command dispatch is pinned at the UI layer: kittest tests assert that a widget interaction dispatched the expected command and that its effect rendered. Until then kittest drives the app through widget interactions directly.

## Fixtures

- Fixtures are captured from real 7zz output, never invented and never hand-edited. Regenerate with `just fixture`
- The capture runs the image's 7zz, so the fixture matches the engine version under test. When the image's 7zz version changes, regenerate and re-review the parser: format changes surface here first
- The listing fixture is committed, so parser tests run offline and on any machine without 7zz
