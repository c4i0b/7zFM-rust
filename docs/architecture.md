# Architecture (live)

## Workspace

Two crates, one boundary rule:

- `crates/sevenz-fm-core`: pure logic, no GUI dependencies: the `-slt` listing parser (`parse_slt`, `Entry`), the 7zz command layer and future command builders. Everything testable at the unit layer lives here
- `crates/sevenz-fm`: the egui GUI, binary `7zfm-rust`. Rendering and events only: any logic that grows here moves down to the core crate

## The 7zz contract

All archive work is done by the official 7zz binary from the 7-Zip upstream. The GUI drives it through its CLI and parses its output. There is no Rust reimplementation of archive logic and none is wanted: the official engine carries full format parity, and native parsers carry their own vulnerability surface.

Where 7zz comes from:

- build and test: baked into the tooling image (see development.md, 7zz single source)
- runtime: PATH lookup, overridable with `SEVENZ_FM_7ZZ`

## Path safety in command construction

Archive entry names are untrusted input and can look like options (`-aoa`), listfiles (`@x.txt`) or wildcards (`*`, `a?b`). Every command builder in `sevenz-fm-core` centralizes the two protections, verified against real 7zz 26.06 (integration tests in `tests/path_safety.rs` assert extracted filesystem effects):

- `-spd` disables wildcard matching for user paths
- `--` separates switches from positional paths, so leading `-`/`@` names are literal

`extract_command` emits `x -spd <archive> -o<dest> -- <paths>`; `add_command` emits `a -spd <switches> <archive> -- <paths>`; `list_archive` emits `l -slt -- <archive>`; `test_command` emits `t -- <archive>`. New operations must build commands through the same builders — never assemble archive-derived or user paths into argv directly. Known limitation (pinned by tests, not an exception): `-spd` disables wildcard selection for the user too; selecting by pattern is not supported through these builders.

## Data flow

archive path → `list_archive` spawns `7zz l -slt` → `parse_slt` turns the output into `Entry` values → the GUI renders them. Listing is one command today. The add-to-archive dialog from the feature inventory is served by the pure command builder (`AddOptions`, `add_command`) plus the same spawn layer (`add`, which refuses empty paths: bare `7zz a` silently adds the whole working directory).

## Command registry (planned)

Not current code, a design direction for how the GUI crate should evolve. Today the widgets call core functions and mutate App state inline inside `render`. That holds while the surface is small. As it grows, every user-visible action (open archive, extract selection, cancel operation, browse for folder) should become a named command: a small enum or struct with parameters, dispatched through one registry instead of ad-hoc logic scattered across the rendering code.

Consequences of that shape:

- the GUI stays a thin shell: widgets map to commands, commands hold the behavior
- commands are callable headlessly, so UI tests can drive real behavior through the registry instead of only poking widgets
- the command set is front-end agnostic: any future surface beyond this window reuses it

It does not replace the kittest mechanism described in testing.md: kittest would then assert that a command was dispatched and its effect rendered, not just that a button was clicked.
