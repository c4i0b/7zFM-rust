# Architecture (live)

## Workspace

Two crates, one boundary rule:

- `crates/sevenz-fm-core`: pure logic and native filesystem operations, no GUI dependencies. Everything testable at the unit layer lives here. Modules:
  - `parse.rs`: `Entry`, `-slt` field/block parsing (`parse_slt`), `child_entries`, the timestamp helper, `ProgressCounts` (file/error counts observed from 7zz progress lines)
  - `options.rs`: `Format`, `Level`, `Method`, `UpdateMode`, `OverwriteMode`, `AddOptions`, `ExtractOptions`, the manual redacted `Debug` impls, `validate_add_options`
  - `command.rs`: the only argv producer — `add_command`, `extract_command`, `list_command`, `test_command` and its password variant; every 7zz switch literal lives here; `extract_command` picks `x` or `e` from `ExtractOptions::path_mode`
  - `run.rs`: 7zz binary lookup, failure classification, the one-shot capture runner, `sevenz_stream`/`SevenzStream`, and the operation runners (`add`, `extract`, `list_*`, `test_*`)
  - `paths.rs`: archive extension/candidate detection, `mount_join`, `split_archive_target`, and the pure Add/Extract name derivation (`add_archive_name`, `extract_destination_name`)
  - `platform.rs`: the pure display-backend decision (`DISPLAY`, `WAYLAND_DISPLAY`, `WAYLAND_SOCKET`, `SEVENZ_FM_WAYLAND`) and whether the native-Wayland drop notice applies; the binary applies the X11 choice before eframe starts
  - `fsops.rs`: native filesystem operations — copy, move, delete, create folder, file info, conflict resolution
  - `model.rs`: pure panel/domain model — `FsEntry`, `SortKey`/`SortState` and `sorted_entries`/`apply_sort`, `Selection` (row selection, operated names, info target), `PanelTree`, path helpers, `format_modified`, `archive_entry_to_fs`, `copy_info`, folder-name validation and info-row mapping
  - `i18n/`: `mod.rs` holds the compiled `Str` key enum, `Locale` detection, the key/table glue and the accelerator map; `en.rs`, `pt_br.rs`, `es.rs`, `zh_cn.rs`, `ru.rs`, `de.rs` and `fr.rs` hold one static language table each; pure data, with the GUI holding the selected locale and the rendering snapshot
  - `lib.rs`: re-exports only; every public core path keeps working through it
- `crates/sevenz-fm`: the egui GUI, binary `7zfm-rust`. Rendering, dispatch and state glue only: `lib.rs` holds declarations, re-exports, constants and the CJK font installer; `op.rs` holds op/fs state and control types; `providers.rs` holds the real seams; `app.rs` holds `App` state, constructors, dispatch and the main render; `flows.rs` holds request/submit methods; `drains.rs` holds drain, retry and finish methods; `dialogs.rs` holds the prompt/dialog render methods; `command.rs` holds the `Command` enum, `ui_kit.rs`/`chrome.rs` the repeated components (including `ColumnLayout`, the order/width state owned by each panel for FS and archive surfaces and by `App` for the legacy view), `panel.rs` widgets and the panel shell, `main.rs` the binary entry; any pure logic that grows here moves down to `sevenz-fm-core::model` or `::i18n`

## Structural rules

- Sole argv producer: `core::command`. Every 7zz switch literal (`-spd`, `--`, `-o`, `-p`, `-ao`, ...) and every builder live there; no other module assembles argv. New operations add a builder there, never an ad-hoc `Command::new` with an archive-derived or user path.
- Responsibility map: core — `parse` (parser), `options` (options/validation), `command` (argv), `run` (process), `paths` (path helpers), `platform` (display-backend decision), `model` (pure panel/domain logic), `fsops` (native filesystem), `i18n` (strings/locales), `lib.rs` (re-exports only). GUI — `command.rs` (Command enum), `op.rs` (op/fs state), `providers.rs` (real seams), `app.rs` (state, constructors, dispatch, main render), `flows.rs` (requests), `drains.rs` (drains/retries), `dialogs.rs` (dialog renders), `ui_kit.rs`/`chrome.rs` (components), `panel.rs` (widgets), `main.rs` (binary entry), `lib.rs` (declarations and re-exports keeping every public path).
- Split trigger: a file over 1800 lines fails tools-test (see Source growth below); below that, size alone is not evidence. Split along one named seam: GUI `lib.rs` became op/providers/app/flows/drains/dialogs and `i18n.rs` became one table per locale, with no test or caption change.
- Source growth: every `crates/*/src/**/*.rs` file has an 1800-line budget declared in `tools/test_doc_size.py` and enforced by tools-test; the post-split maximum is core `model.rs` at 1762 lines and there are no generated-source exceptions.
- Pure logic lives in core, never in the GUI: sorting, selection, tree state, path helpers, formatting, row mapping and validation. A widget crate with no unit layer is a smell.
- One validation entry point per operation, called by production: `validate_add_options` for add, invoked by `add()` and by the GUI before `add_command` builds argv. The GUI does not re-implement the rule; new operations follow the same shape.

## The 7zz contract

All archive work is done by the official 7zz binary from the 7-Zip upstream. The GUI drives it through its CLI and parses its output. There is no Rust reimplementation of archive logic and none is wanted: the official engine carries full format parity, and native parsers carry their own vulnerability surface.

Where 7zz comes from:

- build and test: baked into the tooling image (see development.md, 7zz single source)
- runtime: PATH lookup, overridable with `SEVENZ_FM_7ZZ`. Linux returns bare `7zz` exactly as before. Windows checks the override first, then PATH for `7zz.exe`, then `7z.exe` (the console binary in the official Windows installer), then falls back to the bare name `7zz.exe`

## Password handling and its limits

Passwords travel to 7zz through argv (`-p<password>`), because 7zz 26.06 offers no safe non-argv channel: with a non-TTY stdin it never reads a password from a pipe (verified: `printf pw | 7zz a -mhe ...` silently created an unencrypted archive), `-p` with an empty value blocks on a TTY prompt, and `-p@file` is not a file-read syntax. Consequences, stated plainly:

- the password is visible to process inspection (`ps`) for the lifetime of the 7zz child; this is a real exposure, not a theoretical one
- `Debug` for `AddOptions`, `ExtractOptions`, `AddDialog`, the GUI `Op` enum and the password prompt prints `<redacted>` instead of the password; secrets never reach errors, logs or status text
- the GUI clears the dialog's password fields and the password prompt's field as soon as the operation is dispatched to the worker
- a failed open, extract or test that reports a password error opens the password prompt with that failure text; a submitted password retries the same operation through the centralized builders with `-p<password>`, a wrong password re-prompts with the 7zz message, and Cancel aborts without retrying; the password that opened an archive is remembered in memory for that archive for the session, upstream's per-archive behavior
- `validate_add_options` refuses `encrypt_filenames` without a password, and both `add()` and the GUI's add path call it: 7zz 26.06 with null stdin silently creates an unencrypted archive in that case, which would silently defeat the user's intent
- memory: no zeroization. Rust `String`s move and reallocate, so wiping them is not guaranteed without unsafe code or a new dependency; the password stays in memory (and the remembered per-archive copy does too) until the owning value is dropped. If this becomes unacceptable, a dedicated secret type with an unsafe zero-on-drop implementation is the next step, as an explicit decision

## Overwrite handling in extraction

7zz 26.06 cannot be asked per file without a terminal: with null stdin an extraction that hits an existing file prints "Would you like to replace the existing file:" and aborts (exit 255), which the runner maps to "destination file already exists". Non-interactively the `-ao{mode}` switch decides for the whole extraction, verified with real 7zz (see features.md for the probe results): `-aoa` replaces the existing files, `-aos` keeps them and extracts only the new ones, `-aou` keeps them and renames the extracted files (`name_1.ext`), `-aot` writes the extracted files and renames the existing ones (`name_1.ext`). The GUI mirrors the upstream "Confirm File Replace" dialog (`CPP/7zip/UI/FileManager/OverwriteDialog.rc`) choices Yes / Yes to All / Auto Rename / No / No to All / Cancel: a retry is one non-interactive 7zz run, so Yes takes the same `-aoa` as Yes to All and No the same `-aos` as No to All, Auto Rename maps to `-aou` (renaming the extracted file, as upstream does), and Cancel aborts without retrying. The choice applies to that extraction only; no global setting is stored.

## Path safety in command construction

Archive entry names, archive paths and destination paths are untrusted input and can look like options (`-aoa`), listfiles (`@x.txt`) or wildcards (`*`, `a?b`). `crates/sevenz-fm-core/src/command.rs` is the only module that produces 7zz argv: the `-spd`, `--`, `-o`, `-p` and `-ao` literals live there and nowhere else in the crate. Every runner calls a builder; none assembles argv. The two protections are verified against real 7zz 26.06 by effect-based integration tests in `tests/path_safety.rs` (unit tests in the core crate pin argv shape only, never behavior):

- `-spd` disables wildcard matching for the user paths on the two builders that take them (add and extract)
- `--` terminates switches, and the archive itself is a positional path after it, before any selected entries. A relative archive named `-arc.7z` must not reach 7zz as a switch: with the old order 7zz 26.06 reported `Unknown switch: -arc.7z`

Exact order emitted by each builder:

- `add_command` (called by `add`): `a -spd <switches> -- <archive> <paths>`
- `extract_command(&ExtractOptions)` (called by `extract` and by the GUI streaming runner): `x -spd <switches> -o<dest> -- <archive> <paths>`; `-p<password>` and `-ao<mode>` are switches before `--`, and `-o<dest>` stays a switch because 7zz has no positional destination
- `list_command` (called by `list_archive` / `list_entries` and their password variants): `l -slt [-p<password>] -- <archive>`
- `test_command` / `test_command_with_password` (called by `test_archive` and its password variant): `t [-p<password>] -- <archive>`

`list_command` and the test builders take no user paths, so they do not pass `-spd`; their archive is still after `--`. New operations must build commands through `core::command` — never assemble archive-derived or user paths into argv directly. Known limitation (pinned by tests, not an exception): `-spd` disables wildcard selection for the user too; selecting by pattern is not supported through these builders.

## Data flow

archive path → a background worker runs `list_archive` (`7zz l -slt`) → `parse_slt` turns the output into `Entry` values → the worker sends them through a channel, notifies the UI with a repaint, and the GUI applies them on drain. Listing is one command today. The add-to-archive dialog from the feature inventory is served by the pure command builder (`AddOptions`, `add_command`) plus the same spawn layer. `validate_add_options` is the single production gate: `add` calls it, and the GUI calls it before the streaming runner builds argv (bare `7zz a` silently adds the whole working directory; an empty `-p` waits on a TTY; `-mhe` without a password silently creates an unencrypted archive). Dialogs (rfd), listing, extract and add each run as one worker thread per active operation. Streaming operations share one `Option<BTreeMap<OpKind, RunningOp>>` slot keyed by kind: a second operation of the same kind is rejected with that kind's visible message, different kinds may overlap, and a worker that dies without reporting surfaces an error instead of silence. Each `RunningOp` owns its progress lines, cancel sender, retry value and password-remember attempt; one drain loop, one progress render loop and one cancel dispatch serve every kind, and `OpKind` carries the done status and reject message. Extract and add stream: the op worker runs the core streaming runner (`sevenz_stream` on the argv from the centralized builders) and forwards each output line through the op channel; the Progress dialog shows the operation description and the last 10 lines, and the Cancel command (`RequestCancel`) signals the worker, which kills and reaps the 7zz child and reports the cancellation. The streaming runner gives 7zz a null stdin, so interactive prompts end immediately at EOF instead of hanging on an open pipe, and it captures stdout and stderr to classify a failed run with the same mapping as the one-shot runner: a prompt failure becomes "password required" or "destination file already exists", which the GUI turns into the password or overwrite dialog with a retry; any other failure keeps the 7zz message. A single `Retry` value on the running op/result feeds the prompts, which share only the `offer_retry`/`take_retry`/`clear_retry` transitions over `(open, message, retry)` and the `ExtractJob` payload; their widgets stay distinct, and the filesystem overwrite flow keeps its separate per-file blocking answer and `FileOverwrite` choices. Accepted passwords live in a per-archive map: two encrypted archives remember independent passwords and a wrong password forgets only its own archive.

Panel-driven Add and Extract are front-ends to that same pipeline, not a second one: the toolbar/menu action branches on which browsing surface is active (legacy archive view or focused panel), the panel selection is resolved into the same `AddOptions`/`Op::Extract` payloads, and both submit through `RequestAdd`/`start_extract_job` into the one `OpKind` slot. The extract dialog's path mode is execution context on `OpControl`, so retries carry it without changing the public `Op` shape; the legacy view keeps its own `dest` field and entry selection unchanged.

A new panel navigation, mount or flat-view re-list drops the panel's pending receiver and clears `pending_path`; the worker's later send fails harmlessly and the drain only applies results for the receiver still installed (T67). Panels use the same per-panel worker for virtual folders. A mount request names the physical archive file, the display path, the inner folder and an optional nested source (parent archive, entry path, parent password). The mount provider lists the archive with `list_entries_with_password`; for a nested archive it first extracts that one entry with the centralized extract builder into a unique temp directory, lists the extracted file, and returns the directory so the panel frame owns it and removes it when the frame closes. The panel keeps one flat listing per mounted archive and filters direct children with the pure core function `child_entries`; entering or leaving inner folders is a local operation, never a new 7zz run. The display path is composed as `logical archive path/inner folder` (upstream `LoadFullPath`), and navigation that leaves the top archive goes through the normal filesystem worker.

## Command registry

Landed. Every user-visible action (open archive, extract selection, browse for folder, the add dialog's interactions) is a named command: the `Command` enum with parameters, dispatched through the single `App::dispatch` path instead of ad-hoc logic scattered across the rendering code. Widgets map to commands; `dispatch` holds the behavior and mutates App state. `last_command` records the most recent dispatch for the UI tests.

Consequences of that shape:

- the GUI stays a thin shell: widgets map to commands, commands hold the behavior
- commands are callable headlessly, so UI tests drive real behavior through the registry instead of only poking widgets
- the command set is front-end agnostic: any future surface beyond this window reuses it

It does not replace the kittest mechanism described in testing.md: kittest asserts that a command was dispatched and its effect rendered, not just that a button was clicked.
## UI surface ownership
Every render surface maps to one row: a component in `ui_kit.rs`/`chrome.rs`, or an inline site with its reason. `tools/test_ui_surface_map.py` checks the named components exist, the row set stays complete and no `egui::Window`/`egui::Popup` is re-inlined in `lib.rs`, `app.rs`, `dialogs.rs` or `panel.rs`.

| Surface | Owner |
|---|---|
| Menu bar shell | inline — kittest pins one menu node; wrapping the top panel in a helper duplicates it |
| Menu bar entries, accelerators, popups | `menu_bar`, `menu_entry`, `plain_menu_entry`, `popup` |
| Toolbar row, icons, captions, frame | `toolbar_panel`, `toolbar` |
| Status cells, error and notice text | `status_panel`, `status_bar`, `error_label` |
| Central panel and in-app drop zone | inline — stateful command routing, no repeated layout |
| Panel focus state | inline — scope id and focus state unique to each panel; no decorative frame or focus box (T67) |
| Address row, combo dropdown, pending label | `panel_header`, `address_row`, `path_choice`, `parent_arrow`, `combo_arrow`, `path_combo_surface` |
| Sidebar fill, sections, rows, icons | `sidebar_pane`, `section`, `sidebar_row`, `icon` |
| Tree row, expansion, pending toggle | `tree_row`, `chevron` + inline — recursion owns the PanelTree state |
| Detail column measurement | `detail_widths` (content measurement plus ColumnLayout overrides) |
| Detail header and sort triangle | `detail_header` (divider resize/reorder/auto-fit) and `column_header` (stable per-column drag ids) |
| Detail row name and value cells | `detail_row`, `detail_name_cell`, `detail_value_cell` |
| Selection band, grid stripe, separators | `detail_band`, `full_row_selection`, `row_separator`, `column_divider` |
| Column visibility popup | `column_menu` |
| Icon and list view rows | inline — selectable button with per-view min size |
| Modal window shell (all dialogs) | `window`, `prompt_window` |
| Dialog label, field and browse rows | `dialog_field_row`, `unlabeled_field_row`, `named_field_row` |
| Masked password fields | `masked_field` |
| Choice button rows | `choice_row` |
| Combo choice rows | `combo_field` |
| Progress body, counts, line stream | `progress_body`, `output_lines` |
| Properties and Messages grids | `key_value_grid` |
| Folder history rows | `history_row` |
| About body | inline — fixed upstream caption and hyperlink order |
| Options pages | inline — page-specific controls, no repeated layout |
| Add dialog option group | inline — four fixed-width fields unique to Add |
| Overwrite detail panes | inline — maps 7zz text; upstream detail pane not parsed |
| Bevel seams | `bevel_frame` |
