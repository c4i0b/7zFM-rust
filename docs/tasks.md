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

Owner direction: continue to the as-is release with the original project's features (usability, layout, icons included), on the current CLI backend. Decision recorded in docs/decisions.md: Option A for the as-is wave; the proposal stays open for later revisiting, FFI is out of scope for these tasks.
The G1–G3 golden-image work is a comparison phase, not a gate; no visual snapshot test is committed to CI.

## Parallelization map (orchestrator note, updated after T11)

Owner priority update: LINUX PARITY FIRST; Windows is second plan. The Windows tasks (T9d, T9c) keep running because they are already in flight in isolated worktrees, but they do NOT gate the Linux as-is release. Do not start any new Windows work until the Linux parity wave is done.

Wave 1 (running): T9d Windows CI fix (worktree t9d-windows-ci), T15 default panel count (main tree), T18 engine/switch surface (worktree t18-engine), T9c wine GUI scope decision (worktree t9c-wine-gui). Scopes are disjoint: workflows/tools vs GUI state vs core crate vs docs/decisions.

GUI parity tasks T13 (context menu), T14 (menus/accelerators), T16 (dialogs/toolbar), T17 (settings/messages) share crates/sevenz-fm/src/lib.rs, command.rs, i18n, parity/catalog.toml and ui.rs. They are NOT safe to run in parallel in one tree — run them ONE AT A TIME in the main tree; each regenerates docs/parity-checklist.md via `just parity`.

T19 (gate-freshness Git env isolation) is a small guardrail to run before T10 — a hook-time GIT_DIR leak once corrupted the host repo config. T12 (test-name cleanup) touches every test file and the catalog's cited test names. Run it LAST, after all GUI tasks, so names are stable and no rename has to be repeated.

Worktree integration: cherry-pick each local commit into main one at a time, expect doc hunks in roadmap/tasks/gaps/features, regenerate `just parity`, then run the full gate before the next cherry-pick. A failed cherry-pick is resolved by hand, never by dropping evidence.

T10 (as-is release) is now LINUX-FIRST: publish and verify the Linux asset with the runtime smoke once the Linux parity wave and T12 are done and the parity doc honestly states what remains. The Windows asset is second plan: include it only if T9d/T9c have landed and their gates are green, otherwise document the Windows gap explicitly instead of blocking the Linux release. Linux acceptance tools already exist: distrobox `7zfm-rust`, `7zfm-rust --smoke`, `just parity`.

Every file-manager task MUST read the upstream source first (clone into /tmp as the read base, never commit it), cite the upstream files in the commit body, and follow the AGENTS.md guardrails (real-7zz effect verification for any 7zz switch; `--` + `-spd` for every archive/user path; no blocking call in render; no secrets in output; 7zz claims name 26.06).

### O1: pre-commit gate freshness marker

Status: done (see roadmap Done for what landed). Blocks: none. Delegate when no other agent is working (touches .githooks and AGENTS.md, disjoint from GUI work but shares the commit gate).

The pre-commit hook re-runs the full `just check` even when the gate already ran green on the exact same tree state minutes earlier — the single largest avoidable latency per commit (measured: the gate is minutes, the container overhead is ~0.35s per run). Add a freshness marker: when the gate passes, record a digest of the tree state (tracked diff + untracked file list + relevant env, the marker file itself excluded) next to the hook; on commit, the hook recomputes the digest and skips the gate only when it is identical — any difference re-runs the full gate. Semantics preserved: a commit is still guaranteed green for exactly the state being committed.

DoD: marker logic unit-tested (identical state skips, any tracked/untracked change re-runs; the marker file itself never contributes to the digest); the hook still enforces the full gate on first commit and after any change; AGENTS.md wording updated to describe the freshness behavior accurately; `just check` green; one commit; roadmap/tasks updated; pushed.

### T1: progress and cancel UI

Status: done (commit follows in this task's landing). Blocks: T2 (reuses the dialog).

Wire the existing core streaming runner (`sevenz_stream`: line/cancel/finish) through the command registry into a progress dialog: extract/add/test operations stream 7zz output line by line into a modal (last N lines, non-blocking via the existing worker/channel/repaint architecture from hardening 4), a Cancel button kills the process (core `cancel`), finish/error land in status/error as today. Read upstream progress wording in `CPP/7zip/UI/FileManager` (e.g. App.cpp / Panel messages) for the dialog's shape.

DoD: kittest tests pin dispatch of an operation showing the progress state, streamed lines rendered, cancel path kills and reports, finish and error paths; the op-runner seam drives it without real timing races; `just check` green, one commit, roadmap+tasks updated, pushed.

### T2: test operation UI

Status: done (see roadmap Done for what landed). Blocks: none.

`7zz t` behind a toolbar action using the progress dialog (T1); result ("OK" / errors) surfaced. DoD: kittest pins dispatch + progress reuse; real-7zz integration coverage for test success/failure already exists in core — do not duplicate, assert effects at the UI layer through the seams only; `just check` green, one commit, docs updated, pushed.

### R1: effect-verify the add-dialog switches

Status: done (see roadmap Done for what landed). Blocks: T7 (archive flows build dialogs on these switches).

features.md labels format, level, method, dictionary, threads, solid and split as "implemented and argv-pinned only". Close the debt: real-7zz integration tests (26.06) asserting each switch's EFFECT (archive type, compression ratio/size ordering per level, method visible in `l -slt` metadata where 7zz exposes it, solid block count, split producing `.001` parts and rejoining, dict/threads accepted without error and sane output), including zip-format interactions (`-tzip` ignoring 7z-only switches such as `-mhe` — verify what 7zz actually does, per upstream docs/help, never guess). Update features.md status labels from argv-pinned to effect-tested where the tests land; anything untestable stays labeled honestly.

DoD: integration tests against real 7zz for every switch in the add dialog; features.md labels reflect exactly what is pinned; `just check` green, one commit, docs updated, pushed.

### T3: shell layout — menu bar, toolbar with icons, status bar

Status: done (see roadmap Done for what landed). Blocks: T4 (panels mount into the shell).

Replicate the 7zFM shell: menu bar (File/Edit/View/Favorites/Tools/Help per upstream resource), toolbar with icon buttons (upstream toolbar actions and bitmaps in `CPP/7zip/UI/FileManager/resource` — embed adapted icons, cite the source files), status bar (current path, item counts, op status). Keyboard shortcuts per upstream (F2 rename, F5 copy, F6 move, F7 mkdir, F8 delete, F9 panels, Enter/Backspace navigation) — implement the bindings that have an action yet, no dead keys. Every button maps to a registry Command.

DoD: kittest pins menu/toolbar rendering, icon presence, each implemented action dispatches its command, F-key bindings dispatch; no blocking calls; `just check` green, one commit, docs updated, pushed.

### T4: panel component — dual panels, filesystem browsing

Status: done (see roadmap Done for what landed). Blocks: T5, T6.

The panel: tree + list view, browses the real filesystem (Path/Dir listing), F9 toggles dual/single panel, selection (single, range, invert, select-all per upstream), sort by name/size/date (upstream sort modes), address bar per panel, panel focus. Non-blocking (listing a big directory never runs in render — extend the worker architecture; the filesystem read is a worker like the 7zz listing). Read upstream `Panel.cpp`/`Panel.h` and `App.cpp` for behavior.

DoD: kittest pins dual/single toggle, navigation into/out of directories, selection modes, sort orders, focus; directory listing is async with pending state and reject policy; `just check` green, one commit, docs updated, pushed.

### R2: password prompt for encrypted archives

Status: done (see roadmap Done for what landed). Blocks: none (T5 and T7 reuse the prompt).

Hardening deliberately deferred password dialogs; the runner currently surfaces "password required" as an error. Build the prompt: a dialog shaped on the upstream 7zFM password dialog (read `CPP/7zip/UI/FileManager` password dialog source first, cite it), collected before the operation, passed through the existing argv channel with the documented exposure; retry-on-wrong-password per upstream behavior (7zz exit 2, "Wrong password?"); secrets never in Debug/logs/errors; redaction rules apply. Effects pinned with real 7zz (encrypted fixtures already exist in `process_errors.rs` patterns).

DoD: opening/extracting an encrypted archive prompts, a wrong password re-prompts with the 7zz error surfaced, a right one succeeds — all pinned by real-7zz-backed tests through the GUI seams; guardrail 4 compliance tested; `just check` green, one commit, docs updated, pushed.

### T4b: panel tree pane

Status: done (see roadmap Done for what landed). Blocks: T6 (the tree is the second navigation surface the panel operations act on). Closes the one T4 gap: the list view landed, the tree did not.

Upstream 7zFM panels show a tree plus a list. Add the tree pane (folders only, expand/collapse, current-folder marker, follows and drives the panel path) shaped on upstream `CPP/7zip/UI/FileManager/TreeView.cpp` / `PanelTree.cpp` (read and cite). Lazy-load children per expanded node, async through the existing panel lister worker/seam, no blocking in render.

Landing note: the named upstream tree files do not exist in ip7z/7zip 26.06, and the FileManager has no tree pane (the upstream request is open since 2003), so the pane ships as a documented extension with the layout and laziness model recorded in features.md; the navigation behavior it drives follows the real upstream panel files (`Panel.cpp`, `PanelFolderChange.cpp`, `PanelKey.cpp`, `App.cpp`).

DoD: kittest pins tree rendering, expand/collapse laziness (children requested only on expand), clicking a node navigates the panel (through the registry), the tree follows external navigation, and the reject policy holds; `just check` green, one commit, docs updated, pushed.

### T5: virtual folder navigation into archives

Status: done (see roadmap Done for what landed). Blocks: T6.

Panels open archives as folders (Enter on an archive mounts it; Backspace leaves): entries listed as virtual contents, navigation into subfolders inside the archive, nested archives per upstream behavior (read `Panel`/`FolderInterface` upstream code for what really happens before coding). Reuses the core listing runner; only what 7zz `l` can express — no invented capabilities.

DoD: real-7zz-backed tests (through the seams) pin: archive mounts and lists, subfolder navigation, leaving the virtual folder restores the real folder, nested archive behavior matches upstream (cite files); `just check` green, one commit, docs updated, pushed.

### R3: overwrite dialog for extraction

Status: done (see roadmap Done for what landed). Blocks: T7 (extract dialog must resolve destination conflicts).

Hardening deferred overwrite dialogs; the runner surfaces "destination file already exists". Build the upstream Overwrite dialog decision set (read the upstream dialog source first, cite it), mapped to what 7zz actually supports non-interactively: verify the `-ao` switch semantics against real 7zz 26.06 with effect tests (a<mode> overwrite behavior — never guess), pass the chosen mode through the centralized command builders. Effect-pinned: yes/no/always/skip/auto-rename as 7zz really behaves for each.

DoD: real-7zz effect tests for every offered choice; dialog dispatches the choice through the registry; the "destination file already exists" error path remains for the ask-me default; `just check` green, one commit, docs updated, pushed.

### T6: panel operations — Copy, Move, Delete, Info + dialogs

Status: done (see roadmap Done for what landed). Blocks: T7.

File-to-file Copy/Move (within/between panels), Delete (to nothing, matching upstream), Info (properties dialog), each with its upstream dialog shape (Copy, Overwrite, Messages) — no password dialog (out of scope, recorded). Operations run as workers with progress (T1) where long. Upstream: `CPP/7zip/UI/FileManager/Panel*Copy.cpp`, `App.cpp`, dialog sources.

DoD: kittest + seam-driven tests pin each operation's effect on panel state and filesystem (temp dirs), overwrite path shows the dialog decision, errors land in Messages-style surface; no blocking; `just check` green, one commit, docs updated, pushed.

## Refactor wave (owner-requested pause before T7; audits at 3cdffb3; closed with R9)

Two read-only audits (test pyramid, modularity) produced these. Every R block below is done; the temporary validator rule retired with R9. Ordering is dependency-driven: fix the safety bug first, then cheap test cleanup, then the core restructure, then the domain move, then the GUI split, then the rules that prevent recurrence. Every item must be individually committable, must not reduce coverage (a duplicate may be deleted only when the same given/when/then stays pinned at the cheaper layer), and must not add dependencies, frameworks, schedulers or trait layers. Nothing speculative: each change names its red.

### R4: archive path safety (BUG, do first)

Status: done (see roadmap Done for what landed). Blocks: nothing; fixed the guardrail-2 violation shipped since hardening.

`add_command` and the extract builders place the archive before `--`, so a relative archive named `-arc.7z` or `@arc.7z` is parsed as a switch or listfile (verified on 7zz 26.06: `Unknown switch: -arc2.7z`; `errno=2` for the `@` form). Absolute paths hide it; the add-dialog field and the CLI argument expose it.

DoD: builders emit every switch, then `--`, then archive, then paths where 7zz accepts it (verify per operation: add, extract, list, test, split `-v`; the audit confirmed the safe forms); real-7zz effect tests with relative `-arc.7z`/`@arc.7z` archives for all four operations plus add-file names (`-aoa`, `@list.txt`, `*`, `a?b`); update the argv unit tests to the new order; correct the path-safety claims in features.md, testing.md and architecture.md; `just check` green; one commit; pushed.

### R5: test pyramid cleanup — remove duplicate pins, move pure checks down

Status: done (see roadmap Done for what landed). Blocks: none (the fake recorder is available for R6).

Same-claim duplicates measured: file-op effects pinned in both core `fileops.rs` and UI; `process_errors.rs` fully duplicated by `password_prompt.rs`/`overwrite.rs`; `is_password_error`/`is_overwrite_error`/add-validation pinned at the integration layer; `child_entries` at three layers; `request_add_rejects_encrypt_filenames_without_password` duplicating the core guard.

DoD: file-op UI tests assert dispatch/dialog/status/slot through a recording fake `fs_ops` (new minimal seam) instead of file contents, keeping exactly one real-FS smoke per family (copy, delete); delete the duplicate UI/core tests whose claim remains pinned cheaper; move the pure predicates/validation to core unit tests (spread over one commit only where it stays small); add the fixture-agreement test (`parse_slt(list_archive(sample.7z))` equals `sample.slt.txt`); no behavior loses its pin; `just check` green; one commit; pushed.

### R7: core modularity — split lib.rs, ExtractOptions, move path helpers

Status: done (see roadmap Done for what landed). Blocks: none; R6 lands into the final module layout.

Core `lib.rs` mixes parser, options, builders, runner, streaming and helpers, and 43% of it is tests. The extract API has 8 entry points for 2 optional dimensions, 11 of 12 with zero production callers; `add()`'s real validation is never called in production while the GUI re-implements it.

DoD: split into `parse`, `options`, `command` (the only place `-spd`/`--`/`-p`/`-ao` literals live), `run`, `paths`; `lib.rs` re-exports so existing public paths keep working; `ExtractOptions` replaces the 8 extract functions (manual redacted `Debug`, one builder + one runner + optional streaming runner) with path-safety/password/overwrite integration suites passing (call-site rewrites only); move `mount_join` and `split_archive_target` from the GUI into `core::paths` with unit tests (`..` cannot escape, first real archive prefix, nested suffix, non-archive → None); make `add()` the single validation entry point used by production (GUI stops re-implementing it); update the architecture workspace/module map and the core description (it also owns native fs ops now); `just check` green; one commit; pushed.

### R6: move the pure panel/domain model into core, unit-pin it, harden the seams

Status: done (see roadmap Done for what landed). Blocks: none (R8 can start).

Pure logic currently lives in the GUI with no unit layer at all (GUI has no `#[cfg(test)]`): sorting/comparator, selection state, `PanelTree`, path helpers, `virtual_display`, `format_modified`, `archive_entry_to_fs`, copy-info/operated-names/info-target, new-folder validation, info-row mapping.

DoD: move that logic to core (no egui dependency) with unit tests covering dirs-first, case-insensitivity, first-click-descending and tie reversal, shift range excluding `..`, ctrl toggle, select-all/invert, tree reveal/toggle/cache/fail, timestamp round-trip, path join/parent/ancestor, copy-info sizes, invalid folder names; remove the now-duplicated pure assertions from `ui.rs` keeping dispatch/render/pending/reject pins; split the blocking `streaming_runner` fake into `emit_then_complete` and `cancelable` so non-cancel tests never leave a blocked worker; replace fixed `/tmp/sevenz-fm-*` dirs in core tests with RAII unique dirs (std only); add the real-7zz streaming password test (none/wrong/right, mapped error, no password echo) replacing the deleted `process_errors.rs`; `just check` green three times (flake check); one commit; pushed.

### R8: one op slot + unified retry state

Status: done (see roadmap Done for what landed). Blocks: none. Landed after R6 (pure domain logic moved out of the GUI).

The measured pain, not file size: three streaming slots named at 24 lines of lib.rs; a 4th streaming op currently touches 10 grouped sites; the password and archive-overwrite retry flows duplicate payload/state and transitions for ~250 lines. The 9-module split proposed by the audit is DROPPED: it fixes no measured failure, moves ~3k lines across 9 files and risks 458 UI test touchpoints on public App/Panel fields. Revisit only with a measurable trigger after R6+R8 (a file still over ~600 lines, split along one named seam).

Scope:
- replace `extract_op`/`add_op`/`test_op` with one `Option<BTreeMap<OpKind, RunningOp>>` (keep the per-kind reject policy and the three existing reject messages — cross-kind overlap stays allowed, per the current contract from H4)
- one `drain_op`, one progress render loop, one cancel dispatch arm; move `done_status`/reject strings onto `OpKind`; delete `take_finished` and the three result drains
- share ONLY the retry transitions (offer/take/clear) and collapse the duplicated retry payload; keep both dialog render functions byte-identical and keep the filesystem overwrite flow separate (different semantics)
- add the two-encrypted-archives memory pin (the current implementation has a single `Option<(archive, password)>` slot) and fix if it fails
- update architecture.md data-flow wording; no `Command` changes beyond what the slot requires

DoD: `crates/sevenz-fm/tests/ui.rs` passes with ZERO edits (new tests allowed, none about slot internals); grep shows no `extract_op|add_op|test_op`; a 4th streaming op needs <=4 sites, listed in the commit body; debug redaction pin green; two encrypted archives remembered independently; password and overwrite retry tests pass untouched; `just check` green; roadmap/tasks/architecture updated; one commit, pushed.

### R9: encode the anti-recurrence rules in the docs

Status: done (docs-only rules landed in this commit; `just check` green; pushed). Blocks: none.

DoD: testing.md gains the enforceable layer rules that the audits needed (one behavior one layer with the duplicate examples named as reds; pure logic and validation never pinned through kittest; UI layer asserts dispatch/render/state, not file contents, except the single smoke per family; fixtures must agree with each other), plus the async-seam rule (fakes must not leave blocked workers); architecture.md gains the structural rules (builders are the only argv producers and every user-originated path goes after `--`; module responsibility table; a file over ~600 lines must be split along a named seam; pure logic lives in core, never in the GUI); AGENTS.md gains at most one line per rule pointing there, keeping it lean; features.md/roadmap.md corrected for anything the audits found stale (file ops no longer planned, split presets, render-only claims); `just check` green; one commit; pushed.

## Audit backlog (both read-only audits at 3cdffb3)

Specific findings that do not fit a single task block above. The task that owns the area closes its entries; anything left after R4-R9 must be promoted to its own task, never dropped silently. Coverage rule for every deletion: the same given/when/then stays pinned at the cheaper layer. Every finding may close with a pin OR generate a new task with its own scope and DoD — never force-close a gap just to empty the backlog. Record both outcomes in the tasks file.

### Promised behaviors with no pin (owner: the task that owns the surface)
- drag-and-drop extraction and drop-in archive open: only the drop-zone label is tested
- address bar **Enter** navigation (only Go is covered)
- sort ties reversing under the descending flag (closed by R6: `sorted_entries_reverse_ties_with_the_descending_flag`)
- tree hidden inside virtual folders; current tree node no-op beyond focus
- nested mount temp-directory removal on leave (fakes return `temp_dir: None`)
- typed path into a nested archive stopping at the first real archive prefix (closed by R7: `core::paths::split_archive_target` unit pin)
- **add** cancel in the progress dialog (only extract/test are pinned)
- per-archive password memory: the implementation stored one `Option<(archive, password)>` slot, so two encrypted archives were not remembered independently; closed by R8 (`two_encrypted_archives_are_remembered_independently`) with a per-archive map and a wrong password clearing only its own archive
- invalid `-md`/`-mmt` text is silently ignored (`parse().ok()`), no validation or test
- split presets: closed by R9 — the dialog offers only a raw text field; features.md now says so (no KB/MB/GB presets)
- Del and other unbound keys: closed by T6 — Del is bound and pinned (`delete_key_confirms_and_removes_the_selected_file`); the no-dead-F-key test covers F2/F5/F6/F7/Enter/Backspace and asserts no command dispatches without one
- copy/delete/new-folder rejected inside an archive (refusal is implemented, unpinned)
- Yes-to-All / No-to-All UI mapping; panel refresh after copy/delete (destination shows the copy, source row disappears)

### Error paths with no pin (owner: R6 for core, R8 for GUI)
- generic `7zz exited with N` text (only non-emptiness asserted); non-password list failure; non-password extract failure
- `file_info` on a missing/unreadable path; `copy_items` with one source missing mid-run; `create_folder` with a missing parent
- tree-listing failure state (closed by R6: `panel_tree_fail_marks_the_node_and_clears_pending`); real nested-mount failure cleanup; `split_archive_target` malformed input

### Adapters that must gain a cheap pin (owner: R6 for the remaining items)
Closed by R7 with unit pins in `core::paths`: `mount_join` (`..` cannot escape the base) and `split_archive_target` (prefix/suffix, non-archive input). Closed by R6: `format_modified` (round-trip on fixture timestamps) and the streaming password/classification path (the surviving real-7zz `process_errors.rs` test). Still open: `real_lister` mapping and `real_mount`.

### Fixture discipline (owner: R5; closed)
`crates/sevenz-fm-core/tests/list.rs` asserts `parse_slt(list_archive(sample.7z))` equals `parse_slt(sample.slt.txt)`, so the two committed fixtures can no longer drift silently. UI mount entries and the CRLF input are synthetic by design; keep them labeled as such.

### Tooling gap found by the T9 validator (owner: before T10)
The multi-asset create/verify flow in `tools/publish-release.sh:40-88` had no automated pin. Closing it needs a fake-`gh` shell harness wired into `tools-test` — larger than a small correction, so the validator deliberately did not attempt it. Closed by T28: `tools/test_publish_release.py` drives a fake `gh` through create and update with both assets, checks each SHA-256, and fails loudly on a missing asset, a missing or wrong digest, a failed create/upload and a failed stale-asset query; the red case exposed the process-substitution query whose failure was swallowed, now a command substitution.

### Owner decision: tree pane extension vs strict parity (resolved by T11)

The tree pane is this build's extension — upstream 7zFM 26.06 has no tree pane (no `TreeView.cpp`/`PanelTree.cpp` in `CPP/7zip/UI/FileManager`). Decision for the as-is release: keep the extension; removing working navigation is a feature change outside the audit. Evidence and the revisitation are in docs/decisions.md and docs/parity.md; shape and laziness stay in features.md (Panels).

### Owner decision: the dual browsing model (F2, resolved for the as-is release by T11)
`App` still carries the legacy archive view (`archive`, `entries`, `selected`, `dest`) beside the panel model. T7 added panel-driven Add/Extract that share the legacy view's dialogs, op slot and runners; Test still runs against the legacy view only. Upstream `Panel.cpp`/`PanelItemOpen.cpp` opens archives inside a panel (one browsing surface), so this split is a deviation. Decision for the as-is release: keep the archive view as the archive-work surface and panels as the filesystem/in-panel archive surface; unify after release in its own task. Recorded in decisions.md with the source citations. The mechanical first step (extract `ArchiveView` into its own struct) remains deferred with the unification task, not silently dropped.

### Explicit non-goals (the audits say leave alone; do not churn)
- the flat `Command` enum with `panel: usize` variants
- the `fsops` callback API and the `real_*` provider closures (they are the test seams)
- string-prefix error routing (`is_password_error`, `is_overwrite_error`)
- the `justfile` recipes and the pre-commit hook layout
- memory zeroization for passwords (documented limitation, needs an explicit decision)

### T7: archive flows through the panels — Add/Extract with dialogs

Status: done (`crates/sevenz-fm/tests/panel_archive_flows.rs` plus `crates/sevenz-fm-core/tests/path_mode.rs`; see roadmap Done for what landed). Blocks: none.

Selecting files in a panel + Add opens the existing add dialog pre-filled; Extract opens an extract dialog shaped on upstream (destination, selected items, store-full-paths option), running through the progress dialog. Reuses existing core runners (they already carry the path-safety and password behavior).

DoD: kittest pins pre-fill, dispatch, async run through the seams, cancel and error paths; `just check` green, one commit, docs updated, pushed.

### T8: language switch — EN, pt-BR, es, zh-CN, ru, de, fr

Status: done (language tables, locale seam, settings switch and CJK font landed; see roadmap Done). Blocks: none. Owner decision (2026-12-08): EN (default and authoring language) plus pt-BR, es, zh-CN (Simplified Mandarin — the dominant written form), ru, de, fr; ja and zh-TW are trivial later additions once the table exists.

One string table per language, runtime switch through a settings entry; every user-visible string goes through the table (no hardcoded strings in render code by the end of the task). On startup the app detects the system locale and auto-selects it when a supported table exists (standard locale detection: LANG/LC_* env on Linux, the platform API through eframe/egui where available); the fallback and default is always EN. The settings entry still allows manual override, persisted for the session. Upstream reference for the mechanism: 7zFM embeds English and loads other languages externally from a `Lang/` directory (`CPP/7zip/UI/FileManager/LangUtils.cpp`, `CLang::Open`) — this project stays simpler: static tables compiled in, EN as the source of truth, translations authored per table.

Mandatory zh-CN enabler: the egui default font (Ubuntu-Light subset) has no CJK glyphs (observed in hardening 5: kittest panicked on a CJK character). The task must load a CJK-capable font (embedded or system fallback, licensing checked) when a CJK language is active, and the kittest language tests must keep the default font for non-CJK assertions (or install the CJK font in the harness) — no font panics in the suite.

DoD: kittest pins default EN (no locale / unsupported locale), auto-selection of the system locale when a supported table exists (locale injection seam in tests), the manual switch to each language, and a representative string pair per surface; a missing translation fails loud (no silent EN fallback in a shipped table); CJK rendering works in-app without tofu; no hardcoded user-visible strings left; `just check` green, one commit, docs updated, pushed.

### T9: Windows port

Status: done (see roadmap Done for what landed). Blocks: none.

eframe runs on Windows: packaging (GitHub Actions windows runner producing the asset alongside linux), path checks (path separators, `--`/`-spd` unchanged), CI matrix. 7zz on Windows is 7z.exe/7zz.exe — resolve the binary portably (PATH first, documented fallback), no behavior change on Linux.

DoD: CI builds a Windows asset; tests that assert path behavior pass cross-platform (or are gated with explicit reasoning); release workflow produces both assets; `just check` green, one commit, docs updated, pushed.

### T9a: Linux runtime smoke + distrobox

Status: done (see roadmap Done for what landed). Blocks: T9b (shares the `--smoke` mode and the acceptance pattern).

The gate runs unit/integration tests but never executes the shipped Linux binary end to end. Add the headless `--smoke` mode first (open a real archive, list, extract one entry, test it with the real 7zz, exit 0; invisible in normal use), then make the release/CI build job run that binary from the artifact with a bounded timeout and assert exit code and expected output. No wine here — this is the floor T9b builds on.

After the smoke works, install the binary in a NEW distrobox (name `7zfm-rust`, Debian-based image matching the tooling image's glibc; do NOT touch the existing `cachy-noctalia` box) so the owner can test interactively while later tasks proceed: copy the built `7zfm-rust` and the verified 7zz 26.06 into it, verify `distrobox enter 7zfm-rust -- 7zfm-rust --smoke` succeeds, and report the exact GUI launch command (host DISPLAY=:0 / WAYLAND=wayland-1 are available and distrobox forwards them). Fix whatever the in-box run reveals before marking the task done.

DoD: `7zfm-rust --smoke` succeeds in the tooling container against real 7zz 26.06; CI runs it on the packaged Linux asset and fails on crash/timeout/wrong output; the same binary + 7zz run `--smoke` inside the new distrobox and the GUI launch command is recorded in docs/development.md; `just check` green; one commit; tasks/roadmap updated; pushed.

### T9b: Windows runtime smoke via wine (acceptance for T9)

Status: done (local acceptance and CI wiring landed; T9d currently blocks the CI job from producing the Windows artifact, so the wine job is skipped until that fix lands). Blocks: none; T9c records the GUI-start limitation. Follow-up from T9: CI builds and tests on `windows-latest`, but nothing proves the shipped `.exe` actually starts and drives `7z.exe`. Host has `wine 11.22 (Staging)`; the tooling container has no wine — run wine in an ephemeral container (dedicated wine image or one-off install in a throwaway container), do NOT add wine to the shared tooling image unless the task proves it necessary.

Scope: add a headless `--smoke` mode to the Windows binary (no GUI thread) that opens a real archive, lists it, extracts one entry and tests it using the resolved 7zz/7z.exe, then exits 0; keep it invisible in normal use. Add a CI job (ubuntu-latest + wine container) that downloads the Windows artifact built by `release.yml`/`ci.yml`, installs the official 7z.exe alongside it, and runs the smoke under wine with a bounded timeout. Also attempt a GUI-start smoke under wine with software rendering and report honestly whether it works (wgpu/D3D under wine may not be available) — if it cannot work, document the limitation and keep the headless smoke as the acceptance floor.

DoD: the Windows artifact starts under wine in a container, completes the add/list/extract/test smoke with the real 7z.exe and exits 0; the CI job runs this on every PR/push and fails on crash/timeout/wrong output; docs/development.md records the wine acceptance command and the GUI limitation; `just check` green; one commit; roadmap/tasks updated; pushed. Results may generate follow-up tasks (wine/GUI-render limitations, missing runtime deps): report the evidence and queue a task with its own DoD. Do not paper over a failure to make the acceptance green.

### T9c: GUI startup under wine (follow-up from T9b)

Status: done (owner decision recorded in docs/decisions.md: GUI-under-wine is out of scope for the as-is release; no wine command produced a frame). Blocks: none; the T9b headless smoke remains the Windows acceptance floor, so this does not block T10.

T9b's wine acceptance proved the headless binary runs, but GUI start does not. In the pinned wine 11.0 container with Xvfb, both without and with a throwaway lavapipe Vulkan ICD install plus `LIBGL_ALWAYS_SOFTWARE=1`, the binary panics before rendering: winit `window.rs:1194` asserts `RegisterDragDrop(...) == S_OK` and gets `E_NOINTERFACE` (0x80004002). `xwininfo` shows only 1x1 and 116x27 helper windows, never the 900x600 viewport, so no egui/wgpu frame was produced. This is a wine drag-and-drop/OLE limitation in winit's window creation, not a measured failure of this build's render path; software rendering does not change it.

Scope: decide whether GUI-under-wine is a supported target. If yes, find a wine configuration that satisfies winit's drag-drop registration (a wine build or prefix with working shell OLE drag-drop, or an explicitly justified build-time change) and then verify an actual frame renders with software Vulkan/OpenGL; if no, record the decision as out of scope with the reason. Do not change app behavior to work around wine without that decision, and do not claim GUI parity from a headless pass.

DoD: either a reproducible wine command that creates the 900x600 window and renders at least one egui frame (screenshot or equivalent evidence, exact wine version and renderer recorded) with a bounded-time CI or documented manual check, or an owner decision in decisions.md/features.md marking GUI-under-wine out of scope with this evidence; tasks/roadmap updated; `just check` green; one commit; pushed.

Result: the owner decision is out of scope for the as-is release, recorded in docs/decisions.md with wine 11.0, the winit `window.rs:1194` `RegisterDragDrop` panic site and `E_NOINTERFACE` (0x80004002). It is a wine/winit OLE gap, not a measured failure of this build's render path; no build-time change, app workaround or workflow change was added, and the headless smoke is not claimed as GUI parity.

### T9d: Windows CI setup fails to parse install-7zz-windows.ps1

Status: done locally (fix, regression pin and docs committed in the worktree); remote CI verification is pending the orchestrator's cherry-pick. Blocks: the Windows artifact upload and therefore the `smoke-windows-wine` job in ci.yml and `windows-smoke` in release.yml; T10 cannot publish an unsmoked Windows asset until the remote run confirms it.

Evidence: CI run 48146130149, job `check (windows)`, step `Setup 7zz` failed in one second with a PowerShell `ParserError` at `tools/install-7zz-windows.ps1:17`: `throw "digest mismatch for $asset: expected $expected, got $actual"` — `$asset:` is parsed as a variable with an invalid scope/drive qualifier ("Variable reference is not valid. ':' was not followed by a valid variable name character. Consider using ${} to delimit the name."). The format/lint, test and build steps were skipped, no artifact was uploaded, and the wine job was skipped. Earlier ci.yml runs show the same pre-existing failure; this is not caused by the wine job.

Scope: fix the PowerShell interpolation (delimit the variable before the colon, and check the whole script for the same pattern) with a regression pin that runs the script's parse step or otherwise fails on the pattern; do not silence the job or bypass the digest verification. Confirm a Windows CI run produces the artifact, the wine smoke job runs and exits 0 with the exact output, then update the CI/release docs to say the gate is live.

DoD: a red test for the parser failure and a green fix; a successful ci.yml run showing `check (windows)` and `smoke-windows-wine` both completed, with the wine smoke output `smoke ok: add, list, extract, test`; docs/development.md, roadmap.md and tasks.md updated; `just check` green; one commit; pushed.

### T11: upstream parity comparison — exact-replica audit, generated and CI-enforced

Status: done (catalog, generated checklist, gates and report landed; see roadmap Done). Blocks: none. After: T7, T8, T9a, T9b.

Landing: 495 catalog rows derived from ip7z/7zip `d3296e39e1f1f92c7b41c0c3848e65640428d42d` and 7zz 26.06; 229 applicable (19 effect-pinned, 92 wired, 7 intentional-diff, 111 gaps). The generator and validator are stdlib-only, `just check` includes the parity gate, CI has a blocking parity job and a report-only monthly upstream-freshness workflow. Every owner-observed divergence has a citation and either a task (T13-T18) or an explicit decision; the two previously open decisions are recorded in decisions.md. No feature implementation was part of this task.

Owner goal: an EXACT replica of the original 7zFM for the features that matter, with evidence instead of memory. Our advantage over clean-room clones: ip7z/7zip is open source, so the upstream inventory can be DERIVED from source rather than reconstructed by observation.

Method (researched; keep it small — no hosted tool, no C++ AST parser, no new deps):

1. Three independent inventories, never conflated: (a) upstream-extracted features, (b) Rust-registered commands, (c) executable test evidence. Status per row: `catalogued` → `wired` (command dispatched / widget present) → `effect-pinned` (integration test asserts the real effect). `wired` is NOT a final state. Add `intentional-diff` and `gap` as terminal states with a citation/decision.
2. One catalog file (TOML, stdlib-only script), one generator (`just parity`), one validator in CI. The generator extracts from upstream: `resource.rc` (menus, accelerators, string tables, bitmap refs, dialog includes), `resource.h` and `*Res.h` ID defines, `en.ttt` numeric menu strings, `CPP/7zip/UI/FileManager` C++ sources, the GUI dialog `.rc` files, and `7zz -h`. Each row keeps the resource/command ID, caption, parent, accelerator, source file and line, plus conditional-compilation context. Regex extraction is incomplete by nature — dynamic C++ menus must be handled explicitly and the limitation recorded in the doc; do not parse a full C++ AST just for this.
3. Freshness: pin the upstream commit SHA and the tested 7zz version in the catalog; `just parity` regenerates and fails CI when the checked-in generated checklist is stale or when a row claims `effect-pinned` but its cited test name is absent from `cargo test -- --list` or its command is absent from the registry. This is the executable form of AGENTS.md guardrails 1/5/6 — a claim without an existing test is not a claim. No hand-editing the generated checklist.
4. Report artifacts (indexed in docs/README.md with trust labels): `docs/parity.md` (authoritative assessment: dimensions with weights, measured vs estimated columns, "was" column, explicit list of what was NOT compared, honest coverage estimate, short revision history); `docs/parity-checklist.md` (GENERATED, one row per upstream item with status + evidence pointers); `docs/gaps.md` (ranked work list, each gap with evidence, affected surface, hours estimate and its task). `docs/ATTRIBUTION.md` only if upstream-derived assets are embedded.
5. Visual parity: prefer numeric assertions (widget `Rect` gaps, icon dimensions, AccessKit tree) over image snapshots. If an image baseline is truly needed for icon spacing, ONE low-resolution `egui_kittest` snapshot generated inside the pinned tooling container — never a wgpu-heavy screenshot framework across the whole suite. Cross-machine font rasterization noise is a documented reason to generate baselines in the same container. Do NOT add `cargo-llvm-cov`, mutation testing, a hosted dashboard, full i18n tooling (we already have a completeness test), or a second catalog format.

Additional concrete mechanisms worth folding into the validator (from the research, all stdlib-sized):
- Test-name tags: a row's cited test must carry the row ID in its name; validate `cargo test -- --list` names against the catalog grammar (the tallyline pattern, roughly 100 lines of std Rust). Reject an ID that is absent from the catalog or a qualifier that is not listed.
- CI gates in the refeff style: fail on missing fixtures and on ignored/skipped parity rows — an ignored row is an open gap, not a pass.
- Runtime oracle: 7zz 26.06 is the behavioral oracle, as upstream's own suite is for coreutils-tracking. Record the DENOMINATOR (applicable upstream feature count) with every percentage so the number is reproducible; an upstream bump changes the denominator, not just the numerator.
- Snapshot acceptance: if an image baseline is used, accept it only after two agreeing runs and mask unstable regions; fix the clock where time-dependent regions appear (gh-lazy's lessons).

Workflow mechanics (from the CI/workflow research — small, concrete, no hosted services):
- Generated-artifact gate: regenerate with `just parity`, then `git add -N . && git diff HEAD --exit-code` (plain `git diff --exit-code` misses new/deleted files); regenerate twice and require identical output. PR/push blocking. Pin the toolchain/container so output is reproducible.
- Evidence gate: `cargo test --workspace -- --list` (stable output) parsed by the stdlib validator; every `effect-pinned` catalog row must cite a real test name carrying the row ID, and a cited command must exist in the registry. No nightly JSON output, no separate i18n tool.
- Scheduled upstream freshness: ONE monthly + manual-dispatch job, REPORT-ONLY, never a PR gate. Three outcomes: `UP_TO_DATE`, `UPSTREAM_CHANGED` (success + investigation issue), `UPSTREAM_UNAVAILABLE` (retry/timeout; inconclusive, not a failure). Only fail if every upstream read failed; dedupe the issue with a marker scoped to the bot author (body markers alone are spoofable); never auto-update the pin. This is the report-only 7zz/upstream notification, kept out of normal CI so a GitHub outage cannot break the build.
- PR feedback: write the parity delta (applicable / wired / effect-pinned / new gaps) to `$GITHUB_STEP_SUMMARY`; optionally ONE sticky comment via `gh pr comment --edit-last --create-if-none` with details collapsed, comment failure logged as a warning and never blocking.
- Skip explicitly: hosted sticky-comment actions, repository_dispatch trackers, auto-merge sweeps, screenshot-approval workflows, a separate tracking repo, multiple scheduled jobs, and any new dependency.

MANDATORY owner-observed divergences (verify each against upstream source; the owner may be right or wrong — cite evidence either way):
- default panel count: owner reports the original does NOT open in dual-panel mode; our T4 defaults to dual. Resolve from upstream settings/registry/App.cpp, then change the default or record the decision with the citation (resolved by T15: one panel by default, `FM.cpp:129`)
- right-click context menu on files: upstream has panel context menus, ours has none. Map the full upstream menu (PanelMenu.cpp, resource.rc) and enumerate every missing entry
- toolbar icon spacing/sizes: compare upstream bitmaps/layout constants with our embedded RGBA and egui spacing; quantify the difference
- missing menu items: compare our File/Edit/View/Tools menus with the upstream menu tree (resource.rc, MyLoadMenu.cpp) and list every omission
- everything else the comparison finds: dialogs and exact strings/button order, selection/sort/navigation, virtual archive folders, Add/Extract/Test/Copy/Move/Delete/Info, drag-and-drop, settings pages, language handling, packaging and binary resolution

Research references (patterns and provenance for this design; read before implementing):
- storytold/wordcraft, photocraft, pdfcraft, designcraft, soundcraft: `docs/target-app-parity.md` + generated `docs/parity-checklist.md` + ranked `docs/gaps.md`, `cargo xtask parity` (PdfCraft rejects a `shipped` row whose cited command/test does not exist; its `parity/*.toml` uses P0/P1/P2), `cargo xtask scorecard` (measured CI numbers separate from estimates). Their caveat: "live" rows counted as broken basics users hit — wiring is an upper bound.
- a-poor/open-cypher: pinned upstream revision in `spec/UPSTREAM.toml`, witness mappings executed by `cargo xtask spec verify`, scheduled upstream comparison.
- TysAIs/xPST: `cargo xtask parity` fails CI when upstream grows a command and the checked-in manifest is stale.
- Ameyanagi/refeff: `--fail-on-missing-fixtures`, `--fail-on-ignored-parity` CI gates.
- tallyline PR #35: test-name tags validated against a requirements catalog via `cargo test -- --list`, std-only xtask.
- uutils/coreutils-tracking: run the upstream suite against the clone; record the denominator when the reference changes.
- gizmo385/gh-lazy: parity matrix rows with Issue/Notes/Status; masks unstable snapshot regions and requires agreeing runs.
- emilk/egui `egui_kittest`: image snapshots are slower/brittle; prefer Rust/AccessKit/Rect assertions, small low-res baselines from a pinned environment. `thomaskrause/egui-screenshot-testing` is old (0.3.1) — not a dependency here.
- Upstream extraction: ip7z/7zip `CPP/7zip/UI/FileManager/resource.rc`, `resource.h`, `*Res.h`, `en.ttt`, GUI dialog `.rc` files; `resinator` exists as an .rc parser but is not needed for a small extractor.

DoD: the catalog and generated checklist exist; `just parity` is wired into `just check` and rejects stale/unsupported claims in CI; every owner-observed divergence is resolved and recorded; every gap becomes a task block in docs/tasks.md with scope and DoD or an explicit owner decision in docs/gaps.md; no feature marked `replicated` on resemblance — cite upstream source and observed behavior; no implementation in this task; `just check` green; one commit; roadmap/tasks updated; pushed. Revisit the two open owner decisions (tree pane extension vs strict parity; dual browsing model F2) with this comparison in hand before T10.

### T19: gate-freshness test must not inherit Git env

Status: done locally (one commit in worktree t19-git-env; push pending the orchestrator). Found during the wave-1 integration (real incident: the main repo's `.git/config` was briefly set to `core.bare=true` with a worktree's hooksPath and `gate-test` identity when a pre-commit hook inherited `GIT_DIR` and `tools/test_gate_freshness.sh` ran while the hook was active). No history was lost; the orchestrator restored `core.bare=false`, `core.hooksPath=.githooks` and the original user identity, and T9d reset its worktree HEAD.

Evidence: `git rev-parse --local-env-vars` and `git help git` ("The Git Repository") were checked for every Git variable that relocates repository, index, object or config files; the script now unsets `GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`, `GIT_OBJECT_DIRECTORY`, `GIT_ALTERNATE_OBJECT_DIRECTORIES`, `GIT_COMMON_DIR` and `GIT_CONFIG` before its first `git init`. A probe in a temporary linked worktree confirmed a pre-commit hook inherits `GIT_DIR` and `GIT_INDEX_FILE` pointing at the worktree gitdir. Red (guard removed, targets were throwaway copies of the config): `hooksPath`, `user.name` and `user.email` were rewritten and the child script failed with `fatal: pathspec 'a.txt' did not match any files`. Green: `tools/test_gate_freshness_git_env.sh` passes for both the throwaway surrogate and the live host paths, with the host's `core.bare`, `core.hooksPath`, `user.name` and `user.email` read before and after and unchanged. `tools-test` and `just check` are green with the host `.git` mounted read-only into the tooling container; the gate's freshness semantics and the hook are untouched.

Scope: at the top of `tools/test_gate_freshness.sh`, clear the inherited Git environment (`GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`, `GIT_OBJECT_DIRECTORY`, `GIT_ALTERNATE_OBJECT_DIRECTORIES`, `GIT_COMMON_DIR`) before creating throwaway repos, so `git -C "$repo"` can never write to the host repository. Add a cheap regression pin: run the script with a deliberately polluted `GIT_DIR` pointing at the host repo and assert afterwards that the host's `core.bare`, `core.hooksPath`, `user.name` and `user.email` are unchanged. NO behavior change to the gate itself; TDD red (with the guard removed the config changes) then green.

DoD: the polluted-env test passes and cannot alter host config; `tools-test` and `just check` green; one commit; docs/tasks updated; pushed. Run this before T10 so the final release gate cannot be corrupted by its own tests.

### T12: test-name cleanup (owner follow-up, bookkeeping)

Status: done (bookkeeping only; no behavior change). Blocks: none. Owner-requested follow-up to T11.

Some tests were named with task labels (for example names containing `t11`) instead of describing the behavior they pin. A later agent must grep all test names across crates (`#[test]` functions, Python `test_*` methods, shell test scripts) for task labels and generic names, rename them to state the observable behavior (the guardrail rule: the test name is the claim) and review other unclear or duplicated test names for consistency. Catalog validation must keep working while tags are reconciled with the renamed tests; update `parity/catalog.toml` cited test names if needed, but do not change statuses or evidence to make a rename pass.

DoD: a grep over all test names finds no task-label names that do not describe behavior; every rename states the given/when/then claim; no test is deleted and no assertion is weakened; catalog validator and `just check` green; one commit; docs updated if needed; tasks/roadmap updated; pushed.

Landing note: 70 Rust test functions carried `t11_` evidence tags; every one now carries the neutral `parity_<row id>` tag after a behavior-describing prefix, and the one ambiguous prefix `test_button_dispatches...` became `test_toolbar_button_dispatches...`. `tools/parity.py` derives tags from `parity_<row id>` and rejects any `t<number>_` task label in a test name, including in a cited test; TDD red was two failing validator tests on the old grammar (plus three grammar failures) and green all 17 after the change. Every `test` field and evidence citation in `parity/catalog.toml` was updated to the renamed tests with no status, evidence or assertion change; `docs/parity-checklist.md` was regenerated by `just parity`. No test was deleted and no behavior changed. Similar-looking names with different claims (archive vs standard toolbar `Rect` gaps, selective vs aggregated Properties rows, extract vs test progress) were kept distinct; Python `test_*` methods and behavior-describing Rust names without task labels were left alone.

### T22: Windows UI path-neutral assertions (bookkeeping, owner follow-up)

Status: done (test assertions are platform-neutral; the remote Windows gate is verified in T28). Blocks: none. No implementation in T16; queued from CI evidence.

Evidence: CI run 48155913504, job `check (windows)`, failed 27 UI tests in `crates/sevenz-fm/tests/ui.rs`; runs 48162418234 (29 failures) and 48175211747 (31 failures) show the same class of POSIX expectations against Windows-joined paths — panel navigation, tree labels and lister fixture keys, recorded `FsOp` paths, mount requests, status/header labels and create-folder/rename error text. The app derives these paths with `std::path::Path::join`, so they become `/fake/root\sub` on Windows while the fixtures said `/fake/root/sub`.

Scope: make those assertions platform-neutral through `PathBuf`/`std::path::MAIN_SEPARATOR` (or narrowly justified `#[cfg]` with equal coverage), covering every failing assertion in that test file. Do not delete or weaken a test, do not add a dependency, and leave existing task-label names to T12.

Landing note: one `fake_path(&["root", "sub", ...])` helper folds `PathBuf::from("/fake")` through `join`, so every fake panel path, tree node, lister key, dispatched command, status/label and error expectation follows the native separator; nested archive logical paths keep the literal `/` that `open_panel_entry` uses after the platform-joined base. The new `fake_paths_follow_the_native_separator_used_by_panel_joins` pin failed to compile before the helper (red) and now agrees with `core::child_path` on both platforms. No test was deleted, no assertion weakened and no `parity_<row id>` tag changed. `cargo check --target x86_64-pc-windows-gnu --tests` passed locally; the authoritative remote gate is in T28.

DoD: both platform gates pass, `just check` green, one commit, docs/tasks updated.

### T13: upstream panel context menu

Status: done (File-menu subset wired, dynamic-verb limitation recorded; see roadmap Done). Blocks: none. Gap cluster ranked 1 in docs/gaps.md; seven new `CTX-*` rows moved `gap → wired`, the two dynamic rows remain gaps with citations.

Wire a right-click menu on the panel list shaped on upstream `CPP/7zip/UI/FileManager/PanelMenu.cpp::CPanel::OnContextMenu` (1083-1160) and `MyLoadMenu.cpp::CFileMenu::Load` (588-739): the statically enumerable part is the File-menu subset (Open, Open Inside, View/Edit, Rename, Copy To, Move To, Delete, Properties, Create Folder, CRC entries where their commands exist), plus a columns submenu (`ShowColumnsContextMenu`). Dynamic Shell/7-Zip verbs are not statically enumerable and must stay an explicit limitation, not an invented menu.

DoD: kittest pins that a right-click opens the menu, that every offered entry dispatches its existing registry command and that unsupported upstream-only entries are absent rather than dead; the dynamic-verb limitation is cited in features.md; no blocking work in render; real-7zz effects stay at their existing layer; `just check` green; one commit; roadmap/tasks/gaps updated; pushed.

Landing note: the popup uses egui's `Popup::context_menu` on each panel row (no render-side state or blocking), and dispatches Open/Open Inside/Copy To/Move To/Delete/Properties/Create Folder for the clicked panel through the existing registry. Upstream-only items and the column-header menu are absent; `CTX-7Z` and `CTX-COLUMNS` stay `gap` with their dynamic limitations cited. The kittest suite pins rendering, every dispatch, absent entries, unchanged focus/selection on Escape, and that no file-dialog worker starts on right-click.

### T14: menu and accelerator parity

Status: done (24 rows `gap → wired`; the remaining rows carry upstream-cited decisions in docs/gaps.md; see roadmap Done). Blocks: none. Was gap cluster ranked 3 in docs/gaps.md (61 catalog rows).

Enumerate the upstream menu/accelerator/panel-key omissions from `docs/parity-checklist.md` and implement the ones with a real command or a CLI-expressible effect: View, Favorites and Help menu bars, rename (F2), select/deselect by type and mask, split/combine menu entries, folders history, refresh, flat view and view modes where they have meaning here, plus the upstream panel navigation keys. Items with no implementable command stay `gap` with a decision, never a dead key or dead menu item.

DoD: each implemented row moves from `gap` to `wired` (and to `effect-pinned` only with a real effect test carrying its row ID); kittest pins dispatch and rendering for each menu/key; unbound keys still dispatch nothing; `just check` green; one commit; roadmap/tasks/gaps/features updated; pushed.

Landing note: 24 rows moved to `wired` with kittest pins in `crates/sevenz-fm/tests/ui.rs`: the View/Favorites/Help bars, refresh, folders history (Alt+F12), F2 rename through the `FsOp::Rename` worker, Edit > Select/Deselect/Deselect All/Select by Type/Deselect by Type and the numpad +/- keys, flat view, List/Details view modes, Open Root Folder, Up One Level and Up/Down focus keys. Rename keeps its filesystem effect pinned by the core `rename_item` integration test; raw-file Split stays a decided gap because 7zz 26.06 only splits archives (`PanelSplitFile.cpp:242`, `add_switches.rs`). Selection dialog uses upstream's exact `IDS_SELECT_MASK "Mask:"` (`resource.rc:240`), and the other captions follow the menu resources as corrected after owner review. The remaining menu/key rows carry per-row citations in docs/gaps.md; no key or item is dead.

### T15: default panel count

Status: done (one-panel startup, F9 toggle intact; see roadmap Done for what landed). Blocks: none. Was gap cluster ranked 1 in docs/gaps.md (1 catalog row `CFG-PANEL-DEFAULT`), now closed.

Upstream opens with one panel (`CPP/7zip/UI/FileManager/FM.cpp:129`, applied at `FM.cpp:315-326`); this build started two. Owner decision for the as-is release: change the default to one panel as an exact match, not a new deviation. `App::empty` now starts one panel; F9 still toggles dual and back; tests that model a dual session opt in explicitly. No other behavior changed.

Landing note: `fresh_app_starts_with_one_panel_parity_cfg_panel_default` pins the default, `f9_toggles_between_dual_and_single_panel_parity_m_view_two_panels` pins the round trip, and the catalog row cites both the upstream source line and the owner decision. The parity validator now accepts a `gap -> wired` transition so a closed gap can be recorded truthfully instead of rewriting its history.

DoD: the chosen default is pinned by a kittest assertion, the catalog row carries the decision citation, docs state the upstream default with its source line, `just check` green; one commit; roadmap/tasks/gaps updated; pushed.

### T16: dialog and toolbar detail parity

Status: done (8 rows `gap → wired`, 8 rows decided with citations; see roadmap Done). Blocks: none. Was gap cluster ranked 4 in docs/gaps.md (16 catalog rows).

Close the upstream dialog and toolbar detail gaps: About, Edit, Link, Messages, Split and the aggregated List-view Properties dialog; the information strings attached to them; and the standard toolbar's bitmaps for Copy/Move/Delete/Info plus native-vs-egui button metrics (`App.cpp:185-249`, `resource.rc` bitmaps). Quantify spacing numerically with widget `Rect` assertions before considering any image baseline; a baseline, if truly needed, is one low-resolution kittest snapshot generated in the pinned container.

DoD: each implemented row reaches `wired` (or `effect-pinned` with a real test carrying its row ID); dialog captions and button order cite the upstream `.rc`; numeric icon/`Rect` assertions pin the toolbar; no new runtime dependency; `just check` green; one commit; roadmap/tasks/gaps/features updated; pushed.

Landing note: `D-ABOUTDIALOG`, `D-LISTVIEWDIALOG`, `BM-COPY2`, `BM-MOVE2`, `BM-DELETE2`, `BM-INFO2`, `CFG-TOOLBAR-SPACING` and `S-CANNOT-CREATE-FOLDER` moved to `wired` with kittest pins in `crates/sevenz-fm/tests/ui.rs`. The About window follows `AboutDialog.rc:17,20-25` and `C/7zVersion.h:1-13`; the aggregated Properties rows follow `ListViewDialog.rc:8-13`, `PanelMenu.cpp:268-295` and `PropertyName.rc:38-39`; all seven icon assets derive from the upstream 24x24 bitmaps in `App.cpp:185-197,225-268` with `Rect` gaps measured numerically; the create-folder error uses `CPP/7zip/UI/GUI/Extract.rc:8`. Edit, Link, LangPage, Messages, Split and three strings stay decided gaps with citations in docs/gaps.md. No image baseline or new dependency was added.

### T17: settings and Messages pages

Status: done (6 rows `gap → wired`, 2 rows decided with citations; see roadmap Done). Blocks: none. Gap cluster ranked 4 in docs/gaps.md (8 catalog rows).

Implement the upstream Options entry and its system/folders/edit/menu/view pages (`MenuPage.rc`, `SystemPage.rc`, `FoldersPage.rc`, `SettingsPage.rc`, `EditPage.rc`, `LangPage.rc`) and the Messages dialog (`MessagesDialog.rc`), or record an explicit decision for each page that has no meaning on Linux. This build's session-only Tools > Language entry stays distinct from upstream's external `Lang/` files.

DoD: every offered page has a cited upstream source and a kittest pin for open/close and persistence where applicable; remaining pages carry decisions in gaps.md; `just check` green; one commit; roadmap/tasks/gaps updated; pushed.

Landing note: `M-OPTIONS`, `S-OPTIONS`, `D-FOLDERSPAGE`, `D-SETTINGSPAGE`, `D-LANGPAGE` and `D-MESSAGESDIALOG` moved to `wired` with kittest pins in `crates/sevenz-fm/tests/ui.rs`. Options follows `OptionsDialog.cpp:31-64` and the child-page resources `FoldersPage.rc:7-8`, `FoldersPage2.rc:1-10`, `SettingsPage.rc:7-8`, `SettingsPage2.rc:8-15` and `LangPage.rc:9-15`; its upstream-exact captions are "Options", "Folders", "Settings", "Language" and "Language:". The working folder persists for the session and reaches `MountRequest.temp_base`, view toggles change the panel, and the Language page switches the compiled tables while Tools > Language stays distinct. The Messages window follows `MessagesDialog.rc:7-13` and `MessagesDialog.cpp:17-24,40-52` and shows the error text of a real failed operation. `D-MENUPAGE` and `D-SYSTEMPAGE` stay decided gaps for Windows registry/shell state (`MenuPage.cpp:132-183`, `SystemPage.cpp:156-224`), `D-EDITPAGE` keeps T16's external-tool decision, and `M-DIFF`/`M-TEMP-DIR` gained citations in docs/gaps.md.

### T18: engine command and switch surface

Status: done (`crates/sevenz-fm-core/tests/engine_surface.rs`; see roadmap Done for what landed). Blocks: none. Gap cluster ranked 5 in docs/gaps.md (24 catalog rows).

Evaluate the 7zz 26.06 commands and switches that this build does not expose (benchmark, delete/rename in archive, hash/CRC algorithms, format info, external viewer/editor, combine) against the CLI contract. Implement only what 7zz 26.06 can express non-interactively; record the rest as intentional differences with a citation. Any new switch goes through `core::command` and gets a real-7zz effect test, never an argv-equality claim.

Landing: 18 rows reached `effect-pinned` (`b`, `d`, `h`, `i`, `rn`, benchmark and all `-scrc` algorithms) through core builders/runners and real-7zz 26.06 effect tests; 6 rows became cited `intentional-diff` (combine, comment, F3/F4 viewer/editor and their string, the upstream checksum-dialog title). No GUI crate was touched; T18b owns the call sites. `just check` green; committed in this worktree for the orchestrator to cherry-pick.

DoD: each implemented row reaches `effect-pinned` with a test carrying its row ID; every rejected row has a decision in gaps.md; guardrails 1 and 2 hold for new builders; `just check` green; one commit; roadmap/tasks/gaps/features updated; pushed.

### T18b: GUI call sites for the new engine commands

Status: open. Blocks: none. Follow-up from T18; no core work remains.

Wire the T18 core surface into the GUI: a Tools > Benchmark action, panel/File-menu entries that call `delete_from_archive` and `rename_in_archive` on selected archive members, a checksum dialog that calls `hash` for each offered algorithm and shows the digest, and an Options/Info surface that calls `format_info` if the upstream menus are wired by T14. Read the upstream menu/dialog sources for each entry before adding it, keep every archive/user path behind `--` with `-spd` through the central builders, and pin dispatch/render with kittest while leaving the real-7zz effects at the core layer.

DoD: each offered GUI action dispatches through the registry and is pinned at the UI layer; no new 7zz effect test duplicates a core pin; no dead menu entry; `just check` green; one commit; roadmap/tasks/gaps/features updated; pushed.
### T20: tools-test must use the shell declared by each test script

Status: done (regression pin and recipe fix landed locally; pending the orchestrator's cherry-pick). Blocks: none.

Evidence: CI run 48151935143, job `check`, step `Full gate` printed `sh tools/test_wine_smoke.sh`, `tools/test_wine_smoke.sh: 4: Bad substitution`, `FAIL: exact-output: expected pass, got exit 127`, `bash: //tools/wine-smoke.sh: No such file or directory`, and `error: recipe 'tools-test' failed on line 26 with exit code 1`. The script is bash (`#!/usr/bin/env bash`, `${BASH_SOURCE[0]}`, `$'\n'`), so under dash `${BASH_SOURCE[0]}` expands empty and the computed root becomes `/`; the fake smoke call then exits 127 and the exact-output case fails. Reproduced locally in the tooling container where `/bin/sh -> dash` with the same three lines; after the fix the same container prints all five `ok:` cases. `tools/test_gate_freshness.sh` is POSIX (`#!/bin/sh`, no bash-only constructs) and passes under dash unchanged.

Scope: invoke `tools/test_wine_smoke.sh` with `bash` from the recipe and keep `sh` for `tools/test_gate_freshness.sh`. Add a stdlib unittest that reads each directly invoked shell script's shebang and fails when the recipe picks a different interpreter, plus pins that the wine smoke script keeps its bash-only features and the gate-freshness script stays POSIX. No gate semantics changed and the wine smoke test keeps every assertion.

DoD: the pin fails on the old recipe with `justfile:26: sh tools/test_wine_smoke.sh but declares bash` and passes after the fix; the exact CI failure is green in the dash container; `just check` green; docs/tasks.md and docs/roadmap.md updated; one commit, no push.

### T21: panel archive flow tests must assert platform-shaped paths

Status: done (fixture fix, docs and cross-compile check landed locally; pending the orchestrator's cherry-pick and a fresh Windows CI run). Blocks: none.

Evidence: CI run 48151935143, job `check (windows)`, reported `test result: FAILED. 1 passed; 8 failed; 0 ignored; 0 measured; 0 filtered out` for `crates/sevenz-fm/tests/panel_archive_flows.rs`. The assertions used POSIX fixture paths while the app joins through `std::path`, so Windows produced `left: "/fake/root\\alpha.txt"` against `right: ["/fake/root/alpha.txt"]`, `left: "/fake/root\\sample.7z"` against `right: "/fake/root/sample.7z"`, and `No nodes found matching the query: By { label_contains: "Extract : /fake/root/sample.7z" }` in the kittest dialog lookups. All eight failures are the same separator mismatch, not a behavior regression.

Scope: derive every expected child path and the extract window title in that test file from one `PathBuf::from("/fake/root").join(name)` helper, so assertions follow `std::path::MAIN_SEPARATOR` on both platforms. Synthetic panel roots and the filesystem-lister fixture keys stay literal because they are inputs, not joined paths. No test is deleted or weakened, no `#[cfg(windows)]` duplicate is added, no dependency is added, and the existing task-label test name is left for T12 to rename together with the rest of the suite.

DoD: no hard-coded `/fake/root/<name>` expectations remain in the file; all nine tests pass on Linux; `cargo check --target x86_64-pc-windows-gnu --test panel_archive_flows` passes; docs/tasks.md and docs/roadmap.md updated; `just check` green; one commit, no push.

### T10: as-is release

Status: done (Linux-first release published and verified; Windows second plan stays in T28). Blocks: none; T22/T28 own the Windows gate.

Final pass: features.md verified against what actually ships (status labels honest), README feature list current and no screenshots committed, version bump, dispatch the on-demand release workflow, verify the published asset and notes.

Landing note: at T10 the release job waited only for `build` and `linux-smoke`; the Windows build and wine smoke jobs were independent gates. T38 changed that to gate publication on both smokes and publish both assets. The notes generator reads the 7zz version from the Containerfile ARG and the parity counts from docs/parity.md, and disclosed the Windows gap while only one asset shipped (commit 80c26ae). Version 0.2.0 gives a fresh tag because v0.1.0 is already published. Run 48173186739 published an asset built on the GitHub runner that required `GLIBC_2.43` and failed the in-box smoke on Debian trixie's `GLIBC_2.41`; commit 071e824 moved the Linux build into the pinned Containerfile image, and run 48175211747 (https://github.com/c4i0b/7zFM-rust/actions/runs/48175211747) republished it in place. The tag `v0.2.0` points at 071e824; https://github.com/c4i0b/7zFM-rust/releases/tag/v0.2.0 ships one asset, `7zfm-rust-v0.2.0-linux-x86-64`, SHA-256 `5265afbe67b3c534bc9d389caeb27a5b527f93ec4e5b202c85eb4134ddfb6eff`, verified by independent download and by the same digest in the installed distrobox binary. Both runs' Windows build jobs failed 31 UI tests and the wine smoke was skipped, so no Windows asset is claimed; T28 owns that second plan.

DoD: release tag published with verified Linux asset and accurate notes, docs truthful, Windows gap documented instead of blocking; `just check` green, docs/version commit pushed.

## Post-pause parity tasks (DO NOT START until the owner resumes)

Queued from the parity catalog after T12; T23–T39 have landed; T40 is the next open task. Gaps requiring in-process APIs (raw split/combine, external viewer/editor, Win32 reparse points, dynamic Shell verbs, registry/shell pages) stay decided in docs/gaps.md — reopening them needs an explicit owner decision.

### T23: View modes, toolbar toggles and column visibility (P1)

Status: done (ten rows `gap → wired` with tagged kittest pins; see roadmap Done). Blocks: none. T24 follows it.

Rows: `M-VIEW-LARGE-ICONS`, `M-VIEW-SMALL-ICONS`, `M-VIEW-ARCHIVE-TOOLBAR`, `M-VIEW-STANDARD-TOOLBAR`, `M-VIEW-TOOLBARS`, `M-VIEW-TOOLBARS-LARGE-BUTTONS`, `M-VIEW-TOOLBARS-SHOW-BUTTONS-TEXT`, `M-VIEW-ARANGE-BY-TYPE`, `M-VIEW-ARANGE-NO-SORT`, `CTX-COLUMNS`.

Scope: implement these as UI state plus render: icon/list modes, toolbar visibility and button presentation, sort by type and unsorted through the existing core comparator, and per-column visibility for the panel list. Cite `resource.rc:97-122`, `MyLoadMenu.cpp:861-894`, `PanelMenu.cpp:1087` and `PanelItems.cpp:1396-1443`. No new deps and no blocking call in render; the existing command registry remains the dispatch path.

DoD: each listed row moves `gap → wired` with a kittest pin tagged `parity_<row_id>`; numeric `Rect` assertions pin icon/button metrics; `just parity` regenerates the checklist; gaps/features/parity/roadmap/tasks updated in the landing commit; `just check` green; one commit; pushed.

### T24: Keyboard navigation and selection bindings (P1, after T23)

Status: done (seven rows wired or effect-pinned with tagged kittest/core pins; four rows stay decided gaps with citations; see roadmap Done). Blocks: none. T29 follows it.

Rows: `K-LEFT`, `K-RIGHT`, `K-INSERT`, `K-MULTIPLY`, `K-DIVIDE`, `K-NEXT`, `K-SHIFT`, `K-DELETE-2`, `A-VK-F1`, `M-HELP-CONTENTS`, `M-CREATE-FILE`.

Scope: bind the keys whose actions already exist — focus movement, extend/invert selection, the delete variant, create empty file and help — verifying each from `PanelKey.cpp` and citing the exact lines. No dead keys: an unimplemented row stays a decided gap in docs/gaps.md with its citation rather than a binding that dispatches nothing.

DoD: kittest dispatch pins tagged `parity_<row_id>` cover every bound row; a core effect test pins create-file through the real filesystem; the remaining rows stay decided gaps with citations; `just parity`, docs and `just check` green; one commit; pushed.

### T25: Settings, time, temp and stranded strings (P2)

Status: done (six rows wired with upstream-cited pins; see roadmap Done and the landing note below). Blocks: none. Landed after T36.

Rows: `S-ERROR-RENAMING`, `S-FOLDERS-HISTORY`, `M-VIEW-TIME`, `M-VIEW-TIME-POPUP`, `M-TEMP-DIR`, `A-VK-F12` where it maps to About.

Scope: wire the upstream-exact strings at `resource.rc:213` and `resource.rc:243` into the existing rename error and folders-history surfaces; expose the session-only temp-folder and time settings under the T17 Options window; map the accelerator to the existing About command. No new settings persistence beyond the session and no behavior change outside these rows.

DoD: kittest pins tagged `parity_<row_id>` cover each wired row; `just parity` regenerates the checklist; docs updated; `just check` green; one commit; pushed.

Landing note: all six rows moved `gap → wired`. `S-ERROR-RENAMING` prefixes rename worker failures with upstream's `IDS_ERROR_RENAMING "Error Renaming File or Folder"` (`CPP/7zip/UI/FileManager/resource.rc:213`); `S-FOLDERS-HISTORY` is the pinned title of the existing history window (`resource.rc:243`); `M-VIEW-TIME`/`M-VIEW-TIME-POPUP` expose the upstream DAY/MIN/SEC levels (`resource.rc:111,113`, `MyLoadMenu.cpp:451-500`, `CPP/Windows/PropVariantConv.h:12-17`, panel default MIN at `Panel.h:619`) on Options > Settings with a current-day caption and `sevenz_fm_core::format_time` changing panel Modified cells; `M-TEMP-DIR` is the session-only Options > Folders working/temp folder (`FoldersPage2.rc:1-9`) replacing upstream's Win32 `MyBrowseForTempFolder` (`MyLoadMenu.cpp:931-940`); and `A-VK-F12` is pinned to the existing `OpenFoldersHistory` dispatch because `resource.rc:11` maps Alt+F12 to `IDM_FOLDERS_HISTORY`, never to About (`resource.rc:159`, `MyLoadMenu.cpp:924`). NTFS/NS precision needs sub-second metadata absent from 7zz text output and the UTC checkbox (`MyLoadMenu.cpp:503`) stays an intentional difference. Counts 156→162 wired, 31→25 gaps, same 238 applicable, 38 effect-pinned and 13 intentional differences.

### T26: GUI surface for effect-tested engine commands (P2, after T18b)

Status: done (the T18 engine call sites are wired with tagged kittest pins; see roadmap Done). Blocks: none. Closes T18b.

Scope: add menu/toolbar actions that call the existing core runners for `b`, `h`, `i`, `d`, `rn` and the hash algorithms through the command registry and the progress dialog. Cite `MyLoadMenu.cpp:763-773` and `MyLoadMenu.cpp:917`. No new builders, no argv construction in the GUI and no new real-7zz effect test: those effects stay pinned at the core integration layer.

DoD: kittest dispatch pins cover each new action; no argv or switch literal appears in the GUI crate; `just parity`, docs and `just check` green; one commit; pushed.

Landing note: File > CRC offers the eleven upstream `resource.rc:56-68` algorithm captions through `MyLoadMenu.cpp:763-773` and dispatches `RequestHash` into a checksum progress window and result window using `resourceGui.rc:11-13`; Tools > Benchmark opens an options dialog for the existing `core::benchmark` runner (`resource.rc:146`, `MyLoadMenu.cpp:798-802,917`, `CompressCall.cpp:332-341`); Tools > Show information about supported formats and File > Delete/Rename files in archive call the existing format-info, delete and rename runners (captions from `Main.cpp:137,142,144`, with no upstream FileManager menu item). Targets come from selected files in the focused panel, the open legacy archive, selected entries inside a mounted archive or one selected archive file whose member name is entered in the dialog; hashing in-archive entries is refused because `h -scrc` only hashes on-disk paths. Every operation reuses the one-op slot, progress dialog and cancel confirmation, with no new 7zz effect test. `S-CHECKSUM-CALCULATING`, `S-CHECKSUM-CRC-DATA` and `S-CHECKSUM-INFORMATION` move to `wired`, the last one revisiting its earlier decision; counts 162→165 wired, 238→240 applicable, 38 effect-pinned unchanged, 13→12 intentional differences, 25 gaps unchanged.

### T27: wired → effect-pinned conversion (P1, after the UI gaps)

Status: done (29 rows converted; see the landing note). Blocks: none (T23, T24, T25 and T26 landed).

Scope: convert at least 15 high-use `wired` rows to `effect-pinned` with observable real-7zz or filesystem effects (open, list, extract, add, copy, move, delete, rename, info and panel navigation). One pin per behavior at its existing layer; argv-equality unit tests are never cited as effect verification. Update each row's history and `test` tag and regenerate the generated checklist. No behavior change.

DoD: at least 15 rows carry `effect-pinned` with a real pinned test whose name carries its `parity_<row_id>` tag; no duplicate pins; `just parity`, docs and `just check` green; one commit per coherent batch; pushed.

Landing note: 29 rows moved `wired → effect-pinned` with no behavior change — copy/move/delete/rename/Create Folder/Properties surfaces cite the real-filesystem tests in `crates/sevenz-fm-core/tests/fileops.rs`, the Copy-dialog and Delete-key smokes keep their one-per-family real-FS UI provider pins, panel parent-folder and folder-history rows cite kittest state/render effects, and File > Open plus toolbar Add/Extract/Test cite the existing real-7zz 26.06 core effects (list/add/extract/test) with added row tags. Every original dispatch/render pin stays in the row's evidence; no effect was re-pinned at a second layer. Counts 165→136 wired, 38→67 effect-pinned, 240 applicable, 12 intentional differences and 25 gaps unchanged. Rows whose evidence is dispatch-only or whose rendered-state pin already exists stay `wired` with the reasons in docs/gaps.md#T27-conversions-and-rejected-rows.

### T28: Windows second plan (P3, never before the Linux release)

Status: done (Windows gate and wine smoke green in CI run 48295143251; the Windows release asset is a separate dispatch after the release job consumes two assets). Blocks: none. T10 published the Linux asset first as decided.

Scope: bundle T22 (Windows UI path-neutral assertions, CI run 48155913504; the assertion change landed separately), remote confirmation that `check (windows)` uploads the artifact and `smoke-windows-wine` prints `smoke ok: add, list, extract, test`, and the publisher multi-asset pin for `tools/publish-release.sh:40-88` with a fake-`gh` harness. Do not add wine GUI support: T9c decided it out of scope with the winit `RegisterDragDrop` evidence in docs/decisions.md.

DoD: both platform gates pass with cited CI runs; the multi-asset create/verify flow has an automated pin that fails when either asset or digest is missing; docs updated; `just check` green per sub-item; one commit per sub-item; pushed.

Landing note (Windows virtual folders): run 48201574254 moved the remaining failures to seven UI tests whose lister workers received virtual paths (`/fake\root\arc.7z\dir`). `App::navigate_within_archive` stripped only a literal `/` after the mounted archive's logical path, while `child_path` appends the native separator on Windows, so in-archive navigation fell through to a real listing. `core::strip_archive_prefix` now accepts both separators and is unit-pinned by `archive_inner_suffix_accepts_both_native_and_archive_separators`. Run 48203035777 then reduced the failures to six: the dispatched `NavigatePanel` path uses `child_path` (native separator) but `Panel::apply_archive_frame` renders `panel.path` through `virtual_display` (literal `/` after the logical archive path), so the panel-path and status/header expectations now use the same `virtual_display` helper. One op-recorder assertion waits for the worker to append its entry instead of racing it. Run 48204251293 left four failures: two op-recorder assertions raced the worker (now bounded by `wait_for`), `open_root_folder...` dispatched while the first listing was still running (now waits for `list_rx` to clear), and mounted-archive Test targets used `mount_join`'s native separator (`dir\nested.txt`) although 7zz member paths stay `/`-separated. `core::archive_member_path` now normalizes mounted member names from `frame.inner`/`name` to `/` for both Test and Delete/Rename-in-archive, with a unit pin. Run 48205727922 left three scheduler races: eight op-recorder assertions read the `Vec` before the worker could append, and `open_root_folder...` dispatched a second navigation while the first listing was still running. Every such assertion now waits for the recorder to hold its entry and for the listing slot to clear; the claimed command/op values are unchanged. Run 48206793425 left one failure: the refresh test captured its baseline while panel 1 still held a listing slot, so `RefreshPanels` restarted only one panel. The test now waits for both panels' `list_rx` to clear before the baseline; the claim that both listings restart stays exact. Run 48207919122 finally ran the core unit suite on Windows (earlier runs stopped at the UI binary): the UI binary passed 196/196, while two core unit fixtures were POSIX-shaped. `parses_the_same_entries_from_crlf_output` now normalizes line endings before adding CRLF (Git for Windows checks the fixture out as CRLF), and `flat_entries_lists_files_from_nested_folders_with_relative_names` derives its fake lister keys with `child_path`. Run 48209320945 then left one failure in each platform gate: the refresh assertion read the call counter before both worker threads invoked the lister (it now waits for the count to reach the exact expected value before asserting equality), and the Linux relative-name suite still collided because `path_safety.rs` and `engine_surface.rs` each had a process-local cwd lock in separate test binaries. Both tests now share `tests/common/cwd.rs`, whose lockfile serializes cwd changes across processes; two consecutive `just test` runs leave no stray relative-name files. Run 48280049908 left one Windows failure: `the_parent_row_navigates_up_like_backspace` clicked `..` while the subfolder listing still held the slot, so the rejection recorded the earlier command. It now waits for `list_rx` to clear before the click; the expected parent navigation is unchanged. Run 48281444344 left one Windows failure in `panel_archive_flows.rs`: the Extract op recorder was read after the "extracting" status but before the worker appended; it now waits for the recorded entry with the same expected op. Run 48282883350 (parity hit a transient 403 in ci-setup) left one Windows failure: `backspace_navigates_to_the_parent_folder` read stale rows while the subfolder listing was pending and before the parent listing landed; it now waits for both transitions. Run 48283791222 finally reached the core integration suite on Windows, where the two zip-invalid-switch tests only checked for the Linux `E_INVALIDARG` text; real 7zz 26.06 on Windows reports "System ERROR: The parameter is incorrect." for the same exit-2 rejection, so both tests now accept either phrase while still asserting no archive is created (features.md and roadmap.md record the platform wording). Run 48285277580 left one Windows failure: the committed `-slt` fixture compares against a listing whose Unicode names were emitted in the active console codepage. `list_command` now passes `-sccUTF-8` so real 7zz 26.06 writes UTF-8 entry names on both platforms; the argv unit expectation is updated but the fixture-agreement assertion stays exact. Run 48286965226 left one Windows failure in `path_mode.rs`: extracted relative paths use native separators, so the subfolder/flattening assertions now inspect `Path` components instead of literal `"/"` characters. Run 48288727101 reached `path_safety.rs` on Windows: `*`/`a?b` cannot be created as filenames there, so the two wildcard-extraction tests are Linux-only, a Windows test pins the InvalidFilename error for the same names, and the adversarial-name test keeps the expressible `-aoa`/`@list.txt` cases on both platforms. Run 48290096479 reached `test.rs`: the stream test hand-built `l -slt` argv without `-sccUTF-8`, so Windows 7zz output stopped at the first non-UTF-8 name, and the star-named member cannot be created on Windows. The stream test now uses `list_command`, and the star member/assertion is cfg(not(windows)) while dash and corrupted-member effects stay pinned on both. Run 48292566922 passed `check (windows)` with the artifact uploaded, and its reruns of the wine job both failed before the binary ran: `wine: socket : Function not implemented` while creating the prefix, the Docker 29 seccomp profile on the Ubuntu 26.04 / Linux 7.0 runner refusing Wine 11.0's socket call. Both wine jobs are now pinned to `ubuntu-24.04`; the smoke output and exit code are still asserted exactly. Final evidence: https://github.com/c4i0b/7zFM-rust/actions/runs/48295143251 — `check` success, `parity` success, `check (windows)` success (fmt, clippy, tests, release build, artifact upload) and `run the packaged windows binary (--smoke, wine)` success after its first attempt hit a one-off `ci-setup.sh` 403 and was re-run; the smoke script's exact `smoke ok: add, list, extract, test` diff passed and the job exited 0. No release was dispatched: `.github/workflows/release.yml:264-319` still passes only the Linux asset to the publisher and `tools/test_release_workflow.py` pins that single-asset call, so a dispatch would clobber the published v0.2.0 Linux asset without adding a Windows one. Wiring the verified Windows artifact into the release job and then dispatching is a follow-up with its own DoD.

Landing note (publisher pin): `tools/test_publish_release.py` is discovered by the existing `tools-test` recipe and runs a Python fake `gh` from a temp PATH. It pins `tools/publish-release.sh:44-74` (create and update with both assets) and `:77-91` (draft state, asset count and each `sha256:<digest>`), plus the fail-loud cases for each asset digest and for gh failures. The red was a failed stale-asset query at the old `:56-57` process substitution: the loop read an empty list and the script still printed `release verified:`; the fix captures the query at `:47-48` and feeds the loop at `:58`, so a gh failure now fails the job. No dependency added.

### T29: drag-and-drop semantics and Wayland/XWayland (P1, after T24)

Status: done (drops open the Add dialog, X11/XWayland default with native-Wayland notice, drag-out limitation cited; see roadmap Done). Blocks: none. Landed as P1 ahead of T25–T28 because both bugs were user-visible in the released v0.2.0.

Part A (drop-in fix): upstream routes `WM_DROPFILES` to `CPanel::CompressDropFiles` (`CPP/7zip/UI/FileManager/FM.cpp:1154-1156`, `Panel.cpp:153-154`), which creates a NEW archive from the dropped files (derived via `CreateArchiveName`) or copies them into a folder (`PanelDrag.cpp:2817+`); it does NOT open them as archives. `App::open_dropped_archives` (`crates/sevenz-fm/src/lib.rs` ~2677) unconditionally dispatches `OpenArchive` for the first dropped file, which is why dropping `/home/caio/Desktop/todos_apps.txt` produced `7zz exited with exit status: 2: ERROR: ... Cannot open the file as archive`. Route dropped files through the upstream-shaped Add flow (prefilled paths plus a derived archive name via the `sevenz_fm_core::paths` helper, reusing the T7 panel Add dialog), not `OpenArchive`. Kittest pins with fake `dropped_files` cover both a plain `.txt` and an archive candidate; no "Cannot open the file as archive" error is produced.

Part B (XWayland main plan): Decision: XWayland is the main Linux plan. Cargo.lock pins winit 0.30.13 through eframe 0.38.0; winit 0.30's Wayland backend emits no `DroppedFile`/`HoveredFile` events, while its X11 backend does (storytold/photocraft issue #386, emilk/egui issue #8805). WordCraft's README documents XWayland as its DnD path, a native-Wayland opt-in setting/env var and required X11 libraries (for example `libxkbcommon-x11-0`). Local proof: `distrobox enter 7zfm-rust -- env -u WAYLAND_DISPLAY DISPLAY=:0 7zfm-rust` produced the real window `0x01400002 ... 7zFM-rust` in `wmctrl -l`; a native Wayland launch exited immediately with only `libEGL warning: failed to create dri2 screen`. Do not claim native Wayland DnD works. Scope: default to X11/XWayland when `DISPLAY` is available (or document the launch command that unsets `WAYLAND_DISPLAY`), keep an opt-in env var for native Wayland (for example `SEVENZ_FM_WAYLAND=1`) without changing current behavior, and show a short in-app notice when native Wayland is detected so the user knows DnD needs XWayland. A winit 0.30.13 backport patch (egui #8805) and a storytold/winit fork pin are evaluated and deferred: both are dependency-fork/upgrade decisions, not justified for this small stdlib-only project now.

Part C (drag-out): dragging a row out of the app to the desktop is not possible here. Upstream implements OLE drag-out in `CPP/7zip/UI/FileManager/PanelDrag.cpp:1438+`; winit 0.30.13 has no OS-level `start_drag` API and egui's `dnd_set_drag_payload` is in-app only, so this needs the same backport/fork/upgrade already deferred in Part B. Document the limitation explicitly in features.md/gaps.md with the upstream citation and the in-app drag-to-extract alternative; do NOT claim OS-level drag-out works; keep the winit backport/fork as a deferred decision.

DoD: kittest pins for Part A (plain `.txt` and archive candidate), manual XWayland evidence for Part B, cited limitation for Part C, the launch command in docs/development.md, no new deps, `just check` green, one commit, docs/tasks.md/gaps.md/features.md updated.

### T30: Dialog resizability parity (P2, after T28)

Status: done (22 egui windows reviewed, each pinned by a corner-drag kittest; no catalog rows moved). Blocks: none. Landed after T28.

Scope: read the upstream dialog `.rc` styles (fixed dialogs lack `WS_THICKFRAME`) and compare them with this build's egui windows. Set `resizable(false)` where upstream is fixed (About, Properties, Options children and prompts), keep genuinely resizable ones (main window and tree/list-heavy views) as upstream, and cite every upstream file:line used for a decision.

DoD: every reviewed dialog has a cited decision and a kittest pin of its resizable flag; no dead window option; docs updated; `just check` green; one commit.

Landing note: upstream's two style macros are `MY_MODAL_DIALOG_STYLE` (`DS_MODALFRAME | DS_CENTER | WS_POPUP | WS_CAPTION | WS_SYSMENU`, no `WS_THICKFRAME`, `CPP/7zip/GuiCommon.rc:56`) and `MY_MODAL_RESIZE_DIALOG_STYLE` (`GuiCommon.rc:57`, adds `WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SIZEBOX | WS_THICKFRAME`); property-sheet child pages use `MY_PAGE_STYLE` (`WS_CHILD | WS_DISABLED | WS_CAPTION`, `GuiCommon.rc:59,69-70`). The main frame is `WS_OVERLAPPEDWINDOW` (`FM.cpp:292`) and stays resizable. Fixed here: About (`AboutDialog.rc:16`), password (`PasswordDialog.rc:11`), both Confirm File Replace prompts (`OverwriteDialog.rc:21,66`) including the cancel confirmation (a Win32 `MessageBoxW` with `MB_YESNOCANCEL`, `ProgressDialog2.cpp:1260`) and the delete confirmation (`PanelOperations.cpp:247`), Add (`GUI/CompressDialog.rc:58,162`), Extract (`GUI/ExtractDialog.rc:28,78`), this build's own rename (`PanelOperations.cpp:478` renames in place, no upstream dialog), archive-edit and checksum-result prompts (no FileManager dialog for the CLI-only commands; captions from `resourceGui.rc:11-13`), and Options (`OptionsDialog.cpp:64` → `PropertyPage.cpp:139-146`, with child pages at `GuiCommon.rc:59,69-70`). Resizable here: operation and file-operation progress (`ProgressDialog2.rc:10` includes `ProgressDialog2a.rc:43` with the resize style; `resource.rc:288` picks this dialog, not the fixed `ProgressDialog.rc:7`), Copy/Move (`CopyDialog.rc:9`), Properties (`ListViewDialog.rc:7`, used for both single and multi selection at `PanelMenu.cpp:183`), Create Folder (`BrowseDialog.cpp:1121-1128` → `ComboDialog.rc:7`), Create File (`PanelOperations.cpp:426-442` → `ComboDialog.rc:7`), Select/Deselect (`PanelSelect.cpp:154-160` → `ComboDialog.rc:7`), Folders History (`PanelFolderChange.cpp:866-871` → `ListViewDialog.rc:7`), Messages (`MessagesDialog.rc:7`) and Benchmark (`GUI/BenchmarkDialog.rc:66`; the small-screen fixed variant at `:219` is documented in gaps.md). Twenty-two kittest tests in `crates/sevenz-fm/tests/ui.rs` drag each window's bottom-right corner and assert the width grows only for the resizable set; each window is located by its `Role::Window` label so no other widget can satisfy the pin. No catalog row moved: counts stay 240 applicable / 136 wired / 67 effect-pinned / 12 intentional-diff / 25 gaps, and `just parity` regenerates a byte-identical checklist.

### T31: Context menu completeness review (P2, after T28)

Status: done (three entries wired with tagged kittest pins; every remaining static entry has a cited decision; fifteen `CTX-*` rows added; see roadmap Done). Blocks: none. Landed after T30.

Scope: revisit `CPP/7zip/UI/FileManager/PanelMenu.cpp:1083-1160`, `MyLoadMenu.cpp:588-739` and `resource.rc` against the T13 popup and implement any remaining statically enumerable entries whose commands already exist. Dynamic Shell and 7-Zip verbs stay explicit cited limitations; the column-header menu is T23's scope, already wired there.

DoD: a per-entry decision with citation, a kittest dispatch pin for every implemented entry, no dead entries; docs updated; `just check` green; one commit.

Landing note: the review enumerated all 22 static File-menu items (`resource.rc:37-78`) through the popup builder at `PanelMenu.cpp:1083-1160`/`:1140` and its `ExecuteFileCommand` dispatch at `MyLoadMenu.cpp:745-792`. T13's seven wired entries stayed unchanged; Rename (`resource.rc:45`, `MyLoadMenu.cpp:758`) now dispatches `OpenRename`, Create File (`resource.rc:73`, `MyLoadMenu.cpp:788`) dispatches `OpenCreateFile`, and the CRC submenu (`resource.rc:56-68`, `MyLoadMenu.cpp:763-774`) dispatches `RequestHash` for each of the eleven captions through T26's checksum pipeline — all for the right-clicked panel. Three kittest pins cover the popup, both direct dispatches and all eleven algorithm dispatches (`context_menu_rename_..._parity_ctx_rename`, `context_menu_create_file_..._parity_ctx_create_file`, `context_menu_crc_submenu_..._parity_ctx_crc`), and the updated render test asserts the offered set and the absence of every unimplemented upstream entry. Twelve remaining static entries are catalogued with cited gap/intentional-diff decisions in docs/gaps.md#t31-per-entry-context-menu-decisions; Exit is non-applicable because `MyLoadMenu.cpp:611` skips `IDCLOSE` when `programMenu=false`. Dynamic Shell verbs (`PanelMenu.cpp:688-746`, query at `:743`, call at `:944`), 7-Zip verbs (`PanelMenu.cpp:792-850`, query at `:824`, call at `:940`) and version-control verbs (`MyLoadMenu.cpp:572-577,700-731`) stay cited limitations; the column-header popup remains T23's `CTX-COLUMNS`. No new string key, dependency, blocking render work or engine effect test was added. Fifteen `CTX-*` catalog rows were added (fourteen applicable, one non-applicable) with no existing row moved; counts 240→254 applicable, 136→139 wired, 67 effect-pinned, 12→16 intentional-diff and 25→32 gaps.

### T32: Navigation-port review (P2, after T28)

Status: done (seven rows wired with tagged kittest pins, two effect-pinned, one cited intentional difference; ten `NAV-*` rows added; see roadmap Done). Blocks: none. Landed after T31.

Scope: cross-check the generated parity checklist against upstream `PanelFolderChange.cpp`, `PanelKey.cpp` and `App.cpp` for address bar, history, root/parent, flat view, virtual folders, nested archives and favorites; implement missing statically expressible navigation and record the rest as cited decisions.

DoD: each navigation row has a decision and a pin (kittest dispatch/render, real-7zz effect at the core layer where applicable); no duplicate pin; docs updated; `just check` green; one commit.

Landing note: the review read `CPP/7zip/UI/FileManager/PanelFolderChange.cpp` (`BindToPath:76-128`, the address combo at `:522-560` and `:627-821`, `FoldersHistory:866-890`, `OpenParentFolder:917-996`, `CloseOneLevel:999-1014`, `OpenRootFolder:1025-1041`, `SetBookmark`/`OpenBookmark:335-343`), `PanelKey.cpp:41-76,53-68`, `App.cpp:42-57,858-911`, `MyLoadMenu.cpp:508-546` and `PanelMenu.cpp:1083-1160`. Seven rows moved `gap → wired`: address-bar Enter, the ancestor-folder dropdown, bookmark set and open (ten session slots), Tab focus, Alt+F1/F2 address focus and Folders History entry deletion. Each has a kittest dispatch/render test named for the behavior and tagged `parity_<row id>`. Two rows are `effect-pinned` by the existing real-7zz 26.06 core list tests with added row tags (`NAV-VIRTUAL-FOLDER`, `NAV-NESTED-ARCHIVE`); no 7zz effect was re-pinned at the UI layer. Windows drive/computer/network address entries are a cited intentional difference; Open Outside, the commented drive keys, Auto Refresh and session-only favorites keep their earlier citations in docs/gaps.md#t32-navigation-review. All new captions are keyed in the seven locale tables. Counts 254→264 applicable, 139→146 wired, 67→69 effect-pinned, 16→17 intentional-diff, 32 gaps unchanged.

### T33: Menu dismissal behavior (P2, after T28)

Status: done (fifteen kittest dismissal pins; one stale-flag fix for Folders History; see roadmap Done). Blocks: none. Landed after T32.

Scope: read upstream `MyLoadMenu.cpp`/`PanelMenu.cpp` handling and verify that the menu bar and context menus close on outside click and Escape the way 7zFM does, with no stale menu state left in the app.

DoD: outside-click and Escape paths pinned with kittest; no stale menu state; docs updated; `just check` green; one commit.

Landing note: upstream tracks all these menus in Win32 (`CPP/Windows/Menu.h:146` wraps `TrackPopupMenuEx`; `PanelMenu.cpp:1142-1150` returns on `id == 0`, the cancelled track; `PanelItems.cpp:1396-1421` does the same for the column popup). The menu bar is rebuilt at activation (`MyLoadMenu.cpp:385-403`, called from `FM.cpp:914-916`) while `FM.cpp:918-928` leaves the `WM_EXITMENULOOP`/`WM_UNINITMENUPOPUP` hooks commented out as ineffective, so there is no application-side open flag upstream. The File/Edit/View/Favorites/Tools/Help menus, the panel context menu, the View > Toolbars and File/context CRC submenus, the address "Ancestor folders" dropdown and the Favorites menu already closed through egui's own `MenuBar`/`Popup` state; new kittest pins assert Escape and an outside click remove every menu entry without dispatching a command, toggling a view option or navigating a panel, and the context-menu outside-click pin also keeps focus and selection untouched alongside the existing Escape pin. Folders History was the one stale flag: upstream opens it as a modal `CListViewDialog` with OK/Cancel (`ListViewDialog.rc:13`, `PanelFolderChange.cpp:866-890`), where Escape cancels; `render_folder_history` now closes the egui window on Escape and clears `history_open` in the same frame, while an outside click deliberately leaves the window and its flag open as a modal dialog does. Both history paths are pinned against the flag and the rendered title. All existing dispatch/render pins are untouched, no new keybinding or source comment was added, no blocking work entered render, and no catalog row moved: counts stay 264 applicable / 146 wired / 69 effect-pinned / 17 intentional-diff / 32 gaps with a byte-identical regenerated checklist.

### T34: GUI launch under distrobox/Wayland (P3, after T28)

Status: done (docs-only; exact launch and smoke commands, X11/XWayland evidence and the native-Wayland decision recorded in docs/development.md and docs/features.md; `just check` green). Blocks: none. Investigation RESOLVED by the XWayland evidence in T29: `distrobox enter 7zfm-rust -- env -u WAYLAND_DISPLAY DISPLAY=:0 7zfm-rust` showed a real `7zFM-rust` window in `wmctrl -l` (`0x01400002`), while the native Wayland launch exits with only `libEGL warning: failed to create dri2 screen`.

Scope: docs-only — record the working XWayland launch command in docs/development.md and docs/features.md and note the native Wayland failure; no repo behavior change is needed. Stays open until those docs land.

DoD: exact launch command and observed evidence in the docs, cited decision for native Wayland; one commit if docs/tools change; `just check` green.

Landing note: docs-only, no code/workflow/dependency change. docs/development.md now gives the exact commands — `distrobox enter 7zfm-rust -- 7zfm-rust` (the T29 default that removes `WAYLAND_DISPLAY`/`WAYLAND_SOCKET` when `DISPLAY` is present), the manual `distrobox enter 7zfm-rust -- env -u WAYLAND_DISPLAY DISPLAY=:0 7zfm-rust`, the smoke `distrobox enter 7zfm-rust -- 7zfm-rust --smoke` and the native-Wayland opt-in `distrobox enter 7zfm-rust -- env SEVENZ_FM_WAYLAND=1 7zfm-rust` — with the T34 re-verification (a real `7zFM-rust` window `0x01400002 ... 7zFM-rust` in `wmctrl -l`; native launch exits immediately with only `libEGL warning: egl: failed to create dri2 screen`, even with `WAYLAND_DISPLAY=wayland-1`), the `libxkbcommon-x11-0` requirement (also listed in WordCraft's README, the reference project behind T29's XWayland plan) and the T29 Part B decision citation. docs/features.md carries the same command, evidence and libraries at the drop-in surface. GUI-under-wine stays out of scope (T9c, docs/decisions.md). Parity counts are unchanged at 264 applicable / 146 wired / 69 effect-pinned / 17 intentional-diff / 32 gaps; a stale count in features.md's Runtime targets was corrected to HEAD. No catalog row moved.

### T35: Test-operation parity (P1, released-user-visible)

Status: done (four target-mode kittest pins, one core real-7zz per-entry effect pin, upstream error/caption/context-menu pins, `just check` green; see roadmap Done). Blocks: none. Landed ahead of T25–T28 with T29 because the released Test action only tested the open archive.

Evidence: upstream `CPP/7zip/UI/FileManager/Panel.cpp:1103-1179` `CPanel::TestArchives` resolves targets with `Get_ItemIndices_OperSmart` (selected items, else the focused item). Inside an archive folder it tests selected ARCHIVE ENTRIES through `CopyTo` with `testMode=true`/`streamMode=true`; in a filesystem folder it calls `::TestArchives(paths)` on ALL selected archive files (multi-selection). With nothing selected or focused it shows `IDS_SELECT_FILES "You must select one or more files"` (`resource.rc:201`). The toolbar entry is `App.cpp:197`, `FM.cpp:891`, caption `IDS_TEST "Test"` (`resource.rc:252`) and the progress title is `IDS_PROGRESS_TESTING "Testing"` (`resourceGui.rc:7`). Our T2 op tests only the open archive, so selected/multi/virtual-entry testing is missing. Verify from upstream whether Test belongs in the context menu before adding it there; T13 did not include it.

Scope: fix target resolution to upstream — selected archive files (multi), focused item when no selection, and archive entries inside a mounted virtual folder; no target gives the upstream `IDS_SELECT_FILES` error; toolbar/caption and progress title are upstream-exact through all seven i18n tables; add a context-menu entry only if upstream has it. Kittest pins for each target mode plus one real-7zz effect at the core layer, with no duplicate pin.

DoD: cited target modes and captions, kittest pins tagged `parity_<row id>`, one core effect test, `just parity`, docs/tasks/gaps/features/parity updated, `just check` green, one commit, pushed.

### T36: Progress dialog parity (P2)

Status: done (derived fields rendered, `S-PROGRESS-ASK-CANCEL` wired, non-derivable fields and Pause/Background decided with citations; see roadmap Done). Blocks: none. Landed after T35.

Evidence: upstream `ProgressDialog2a.rc` has Background, Pause and Cancel buttons plus Elapsed, Remaining, Files, Errors, Total size, Speed, Processed, Compressed size and Ratio fields, a status line, the current filename and a progress bar, and `IDS_PROGRESS_ASK_CANCEL "Are you sure you want to cancel?"`. Our dialog streams lines and has Cancel only.

Scope: compare our render with the upstream `.rc` and implement the derivable subset (current file/status line, files count, errors count, cancel confirmation) with kittest pins; document which fields are not derivable from 7zz's text output and why; do NOT fake values or add dependencies; evaluate Pause/Background and record a cited decision (process suspension is not portable). Cite the exact upstream `.rc` lines in docs/tasks.md, docs/gaps.md and docs/features.md.

DoD: kittest pins for each implemented field and the cancel confirmation, cited decisions for the rest, `just parity`, docs updated, `just check` green, one commit, pushed.

Landing note: `Files:`/`Errors:` values are parsed from real 7zz 26.06 lines by `sevenz_fm_core::ProgressCounts`, unit-pinned against new `just fixture` captures of `a`, `t` and a broken archive; the latest streamed line is rendered as the status item, and the last-ten-lines scroll is unchanged. Cancel dispatches `RequestCancel` as before but only opens the confirmation; upstream's exact `IDS_PROGRESS_ASK_CANCEL` (`ProgressDialog2.rc:38`, `ProgressDialog2.cpp:1235-1295`) is the modal caption, Yes dispatches `ConfirmCancel` and frees the slot, No dispatches `DismissCancel` and leaves the worker running. The string is keyed in all seven locale tables with a per-locale kittest pin and a CJK glyph assertion. Elapsed/Remaining/Files-total/Total size/Speed/Processed/Compressed size/Ratio and the progress bar are documented as not derivable from 7zz text output (`ProgressDialog2a.rc:51-80`, `ProgressDialog2.cpp:727-899`, `CPP/7zip/UI/Console/Main.cpp:1441-1553`); Pause/Background stay absent because upstream uses an in-process paused flag and Win32 `SetPriorityClass` (`ProgressDialog2.cpp:91-110,1131-1158`) with no 7zz protocol and no portable child-suspension API. `S-PROGRESS-ASK-CANCEL` moves `catalogued → wired`, `D-PROGRESSDIALOG2` gains render evidence, counts 155→156 wired and 237→238 applicable with the same 31 gaps.

### T37: Development workflow speed (P2, docs-only, no CI/build change)

Status: done (docs-only; "Development workflow" section added to docs/development.md, `just check` green). Blocks: none. Follows T29/T35/T36. This is about how we work, not the shipped build: CI and build stay exactly as they are.

Evidence from this session: worktrees used for "parallel" tasks always edit `docs/tasks.md`/`roadmap.md`/`gaps.md`, so every cherry-pick needed manual doc conflict resolution (T9c/T9d/T18/T20/T21/T19 integrations); cold target dirs in new worktrees cost minutes; agents re-ran the full gate multiple times per task; the orchestrator re-verified every commit.

Scope: add a short "Development workflow" section in `docs/development.md` with enforceable rules — (1) use worktrees ONLY for tasks with genuinely disjoint file scopes (core-only, tooling-only) and expect doc-hunk resolution at cherry-pick; default to sequential main-tree work for GUI/doc tasks; (2) focused tests during iteration, ONE full `just check` immediately before commit — the freshness marker already prevents a duplicate hook run; (3) orchestrator verification is `git status`/`git log`/artifact greps, and re-runs the gate only when a report is suspicious, never by default; (4) fold small bookkeeping (new task blocks, decision notes) into the owning task's commit instead of separate docs commits; (5) keep the build/CI unchanged — no new recipes, no workflow edits, no cache tricks.

DoD: `docs/development.md` and `docs/tasks.md` updated, no code/CI changes, `just check` green, one commit, pushed.

Landing note: docs-only, no code/CI/workflow change. `docs/development.md` gains a short "Development workflow" section after "Development policy" with four enforceable rules: worktrees only for genuinely disjoint (core-only/tooling-only) scopes with doc-hunk conflict resolution expected at cherry-pick, sequential main-tree work otherwise; focused tests during iteration and one full `just check` immediately before commit (the freshness marker already prevents a duplicate hook run); orchestrator verification through `git status --short`/`git log --oneline`/artifact greps, re-running the gate only when a report is suspicious; and small bookkeeping folded into the owning task's commit. The section states the build and CI stay unchanged (no new recipes, cache tricks, workflow edits or action pin changes) and makes no unmeasured speed claims. The T39 bookkeeping block below was added in this commit at the owner's request.

### T38: Publish the verified Windows asset (P2, after T30–T34/T37)

Status: done (both assets published and verified in run 48356226445; see landing note). Blocks: none. Follows T30–T34/T37.

Evidence: T28 made `check (windows)` and `smoke-windows-wine` green on CI run 48297950150 (the T28 landing note records the same green pair at 48295143251, https://github.com/c4i0b/7zFM-rust/actions/runs/48295143251). `.github/workflows/release.yml:264-319` still passes only the Linux asset to the publisher, and `tools/test_release_workflow.py:18-25` pins that Linux-only call (`needs: [build, linux-smoke]`, no Windows artifact). A release dispatch now would clobber the verified v0.2.0 Linux asset without adding a Windows one.

Scope: wire the verified Windows artifact into the release job so both assets, their SHA-256 digests and the release notes are published; keep Linux publishing idempotent (create-or-update with verification, never a blind overwrite); update the release-workflow pin to fail on a missing Windows asset or digest as it already does for Linux. Do not relax the wine smoke or claim GUI-under-wine parity (T9c decision).

DoD: a release with both verified assets, the cited run URL, `just check` green, docs updated, one commit, pushed. Met: run 48356226445 published both assets with verified digests (T40 landing note).

Landing note: the workflow pin in `tools/test_release_workflow.py` was changed first (red on the Linux-only `needs`, notes call and publisher call), then `.github/workflows/release.yml` was wired green: the release job now needs `build`, `linux-smoke`, `build-windows` and `windows-smoke`, downloads both artifacts, requires both asset files and their named digest lines from each `sha256.txt`, rejects a tag mismatch between the build jobs, passes both assets and digests to `tools/release-notes.sh` and to the idempotent publisher. Actions stay SHA-pinned, permissions and concurrency unchanged, and the wine smoke is not relaxed. `tools/test_release_notes.py` and `tools/release-notes.sh` were also written red then green: two-asset notes say both assets ship with their headless smoke evidence, and neither the single- nor two-asset notes claim the stale T28 Windows-gate failure or that engine-command GUI call sites are absent. Documentation claims GUI-under-wine parity nowhere: the wine smoke remains the headless acceptance floor (T9c). The first dispatch, https://github.com/c4i0b/7zFM-rust/actions/runs/48312979909, failed in `check (windows)` on two async test races (the create-folder/create-file resizability tests dispatched while a panel listing was still pending, and `list_navigation_moves_the_tree_marker` checked the tree child before its listing landed); the release job was skipped, so nothing was published. Both tests now wait for their preconditions with the existing bounded `wait_for` helper, with every assertion unchanged, and the run was re-dispatched as https://github.com/c4i0b/7zFM-rust/actions/runs/48315248082: the Windows build gate and the Linux smoke passed, but `windows-smoke` failed in `setup just + 7zz` with `curl: (22) The requested URL returned error: 403`, so the release job was again skipped. Neither run published anything; `v0.2.0` still carries only the verified Linux asset with its original digest. Per owner directive remote verification is DEFERRED to a future task: diagnose and fix that setup download, re-dispatch `release.yml` with `tag=v0.2.0` only when scheduled, wait for all five jobs, then verify both asset digests against the run artifacts, the notes (7zz 26.06, current parity counts from docs/parity.md, wine-GUI limitation) and that the Linux digest is unchanged. No success is claimed here.

Final verification: https://github.com/c4i0b/7zFM-rust/actions/runs/48356226445 completed all five jobs green and published both assets on https://github.com/c4i0b/7zFM-rust/releases/tag/v0.2.0 — `7zfm-rust-v0.2.0-linux-x86-64` with SHA-256 `bf6c6b5669dea54a1326a8e1b6cc9a9f50fbb3be8b42cddedb236adcfbd44fb8` and `7zfm-rust-v0.2.0-windows-x86-64.exe` with SHA-256 `abe8f8fbfd48840472bc100de4a91813736026bfaf36ef8b1f689aac0308f8bb`. Both were downloaded and matched the run artifacts' `sha256.txt` and the release notes. The Linux digest is no longer the T10-era `5265afbe...` because the asset was rebuilt from the dispatch commit `5541e2d`, which includes T41's application icon and the later GUI work; the published binary is the one built and smoked by that run, not a stale copy. The notes name 7zz 26.06, the measured 264 applicable / 69 effect-pinned / 146 wired / 17 intentional-diff / 32 gaps from docs/parity.md, both asset rows and the wine-GUI limitation.

### T39: Directory-navigation parity and hidden-file toggle (P2, after T34–T38)

Status: done (per-item verdict, one as-is gap fixed, hidden-file extension pinned; see the landing note). Blocks: none. T40 follows.

Evidence: the owner asked (a) to review whether the directory-navigation panel, including how directories expand, is as-is with upstream 7zFM, and (b) to check whether upstream has a show/hide hidden-folders feature and its default. Read from the pinned clone at `d3296e39e1f1f92c7b41c0c3848e65640428d42d`: FileManager has no hidden-file toggle — `CPP/7zip/UI/FileManager/SettingsPage2.rc:17` offers only "Show system menu", and `git grep` for `FILE_ATTRIBUTE_HIDDEN`/`HIDDEN` in FileManager/Common finds no filtering (only the property label at `CPP/7zip/UI/Common/PropIDUtils.cpp:31`). Upstream inherits Windows Explorer's global hidden-file setting, so there is no dedicated 7zFM menu item, accelerator or 7zFM-owned default to match. This build's tree/panel navigation and lazy expansion come from T4b and T32 and still need a per-item verdict against `PanelFolderChange.cpp`, the FileManager tree-equivalent sources and `PanelKey.cpp`, with every difference cited.

Proposed decision (the owner can veto later): add hidden-file display as a deliberate EXTENSION, not parity, because upstream 7zFM has no toggle of its own. Hidden dotfiles/dot-directories are NOT shown by default (matching the effective Windows Explorer / 7zFM default), a Ctrl+H shortcut and a View-menu entry toggle them, and the setting stays session-only unless a simple persisted setting already exists. Cite the upstream absence as the reason this is an extension, not a parity match.

Scope: produce a per-item parity verdict for panel navigation and directory expansion with upstream citations; implement the hidden toggle through a pure filter seam with a unit pin, a Ctrl+H key binding and a View-menu entry with dispatch pins, and i18n strings in all seven locale tables. Keep default-hidden behavior, do not change which visible entries are listed today, add no dependencies and no source comments.

DoD: per-item parity verdict for navigation/expansion with upstream citations; hidden-toggle unit pin on the pure filter, Ctrl+H and View-menu dispatch pins, i18n strings in all seven tables, a default-hidden pin, and no change to visible entries; `just check` green (including `just parity`); one commit; docs/features.md, docs/gaps.md, docs/tasks.md and docs/roadmap.md updated; pushed.

Landing note: the upstream re-read covered `PanelFolderChange.cpp` (`BindToPath:76-128`, address combo `:522-530,550-557,627-698,803-821`, drives/computer/network `:766-796`, bookmarks `:335-343`, history `:406-411,866-890`, parent `:917-996`, close-one-level and flat flags `:999-1014`, root `:1025-1041`), `PanelKey.cpp:41-76,53-68,260-274`, `App.cpp:42-57,858-911`, `PanelItems.cpp:578`, `MyLoadMenu.cpp:431,436,508-546,755,890`, `App.h:123` and the tree-equivalent folder-binding surface (`IFolder.h::BindToFolder`; no `TreeView.cpp`/`PanelTree.cpp` exists in FileManager). Every item has an as-is / intentional-difference / gap verdict with file:line citations in docs/gaps.md#t39-navigation-and-directory-expansion-re-verification and in the commit body. One clear as-is gap was found: upstream suppresses the `..` row at the root folder (`PanelItems.cpp:578`), so `panel.rs::show` now requires `parent_path(&panel.path).is_some()`; `root_folder_does_not_render_a_parent_row_when_show_dots_is_on` was red then green and the `..` row inside a mounted archive is unchanged. The hidden-file absence was verified at `SettingsPage2.rc:8-19` (`:17` only "Show system &menu"), `RegistryUtils.h:19-30` (no flag) and by grepping `FILE_ATTRIBUTE_HIDDEN` across `CPP`: no FileManager filter exists; the only UI use is the `H` attribute char at `Console/List.cpp:160`, and `Windows/FileFind.h:42,111` defines an unused helper. The extension is a pure `core::visible_entries` filter (two unit pins), default off, toggled by Ctrl+H (before the legacy-archive early return) and View > Show hidden files through `SetViewOption`, with session-only `ViewOptions::show_hidden`, four kittest pins (default-hidden incl. tree dot-directory, key reveal/re-hide, menu reveal, no filtering of archive members) and `Str::ShowHiddenLabel` in all seven locale tables. No catalog row changed status, counts stay 264 applicable / 146 wired / 69 effect-pinned / 17 intentional-diff / 32 gaps; the checklist regenerates byte-identically. No new dependency, FFI, argv or blocking render work; 243→248 UI tests and 98→100 core unit tests.

### T41: Application icon parity

Status: done (48x48 frame embedded as RGBA, `with_icon` configured, unit pin, docs and parity gate green; see landing note). Blocks: none. Recorded after T39/T40; delegated immediately.

Owner asked whether the app has an icon like the original 7zFM. Audit: toolbar icons ARE upstream-derived (Add/Extract/Test/Copy/Move/Delete/Info bitmaps, T3/T16), but there is NO application/window/taskbar icon — `main.rs` only sets the viewport size, and no `.ico`/`.png` app asset exists. Upstream source provides it: `CPP/7zip/UI/FileManager/resource.rc:164` (`IDI_ICON ICON "../../UI/FileManager/FM.ico"`, file present in the pinned 26.06 clone), licensed under the upstream LGPL already attributed in docs/ATTRIBUTION.md.

Scope: convert the upstream `FM.ico` (choose the largest/most representative frame) to RGBA at development time with a stdlib script (no runtime dependency), commit the asset under crates/sevenz-fm/src/assets with provenance, set `egui::ViewportBuilder::with_window_icon(...)` in main.rs, and pin the embedded data (dimensions/non-empty) with a cheap Rust unit or kittest test. Document the icon and its license in docs/features.md and docs/ATTRIBUTION.md. Do NOT add screenshots to git, no new runtime deps, no comments in source, no workflow changes, English.

DoD: app icon visibly configured from upstream FM.ico, attribution and citation in docs, `just check` green (includes `just parity` — no catalog row changes expected), one commit, docs/roadmap.md + docs/tasks.md (T41 → done) updated, pushed.

Landing note: the pinned upstream clone at `d3296e39e1f1f92c7b41c0c3848e65640428d42d` was read directly — `CPP/7zip/UI/FileManager/resource.rc:164` declares `IDI_ICON ICON "../../UI/FileManager/FM.ico"` and the file contains 16x16 (4bpp), 32x32 (4bpp) and 48x48 (8bpp) frames. The 48x48 frame was chosen as the largest square with the highest colour depth and converted by a throwaway stdlib-only script (BOTTOM-UP DIB rows, 256-entry BGRA palette, AND mask → alpha) into `crates/sevenz-fm/src/assets/fm48.rgba`; the ICO itself and the script are not committed. `egui::IconData` in the local `egui-0.38.0/src/viewport.rs:189,440` has `rgba: Vec<u8>`, `width`/`height: u32` and the builder method is `with_icon(impl Into<Arc<IconData>>)` — `with_window_icon` does not exist in this version — so `main.rs` passes `Arc::new(IconData { rgba: APP_ICON.to_vec(), width: 48, height: 48 })` to `ViewportBuilder::with_icon`. The test-first red was the missing `APP_ICON` import, green with the include. LGPL provenance is `DOC/License.txt` and the attribution is in docs/ATTRIBUTION.md. No catalog row changed (264 applicable / 146 wired / 69 effect-pinned / 17 intentional-diff / 32 gaps), no new dependency, workflow change or committed screenshot.

### T42: Desktop integration (distrobox app entry)

Status: done (script and fake-command test landed, docs updated, `just check` green including `just parity`; see landing note). Blocks: none. Recorded after T41.

Owner asked why the program wasn't exportable via distrobox as a desktop app. Cause: development installed only binaries into the box (`/usr/local/bin/7zfm-rust`, `/usr/local/bin/7zz`) and the release ships a bare binary — no `.desktop` entry and no app icon existed inside the container, so `distrobox-export --app` had nothing to export. The orchestrator fixed the host manually: converted `crates/sevenz-fm/src/assets/fm48.rgba` to `/home/caio/.local/share/icons/7zfm-rust.png`, created a `.desktop` in the box with `Exec=env -u WAYLAND_DISPLAY DISPLAY=:0 /usr/local/bin/7zfm-rust` (X11/XWayland for file DnD per T29), exported it with `distrobox-export --app <absolute path>`, validated the host entry with `desktop-file-validate`, and launched the GUI. That host fix is NOT in git.

Scope: add a repo-side `tools/install-desktop.sh` (stdlib shell, idempotent) that takes a binary path (or builds from source), installs it plus the 7zz binary and a generated PNG icon from `fm48.rgba` into a named distrobox, writes the `.desktop` entry with the XWayland Exec and correct StartupWMClass, and calls `distrobox-export --app`. Add a cheap shell test with fakes (no real distrobox dependency) that checks the generated `.desktop` fields (Exec, Icon, Terminal=false, Type=Application) and idempotency; wire into `tools-test`. Document the command in docs/development.md/features.md with the manual steps as fallback. No new runtime deps, no workflow changes, no comments in source, English.

DoD: script + test land, docs updated (including a note that the manual host fix already applied is not in git), `just check` green (includes `just parity`), one commit carrying this uncommitted T42 block, roadmap/tasks updated (T42 → done), pushed.

Landing note: `tools/install-desktop.sh` runs host-side with an optional box name (default `7zfm-rust`) and binary path (default `target/release/7zfm-rust`, built in the tooling container or a downloaded release asset). It checks the box with `distrobox list` and never creates or removes one, fails loud on a missing binary, 7zz (`SEVENZ_FM_7ZZ` or PATH) or icon source, installs the binary and 7zz through `distrobox-enter -T -n <box> -- sudo install -m 755 /dev/stdin /usr/local/bin/...`, converts the committed `fm48.rgba` to `${HOME}/.local/share/icons/7zfm-rust.png` with a stdlib `zlib`/`struct` Python heredoc (the conversion reproduces the host fix's 185-byte PNG byte-for-byte), writes `${HOME}/.local/share/applications/7zfm-rust.desktop` in the shared home with `Exec=env -u WAYLAND_DISPLAY DISPLAY=:0 /usr/local/bin/7zfm-rust` and `StartupWMClass=7zFM-rust`, then calls `distrobox-export --app` on that absolute path and prints the host entry. The XWayland Exec follows T29: winit 0.30.13 delivers drops only on X11. `tools/test_install_desktop.sh`, wired into tools-test with `sh` (its shebang), drives fake `distrobox`/`distrobox-enter`/`distrobox-export`/`sudo`/`python3` commands; it was red with the script missing and green with the fields, exported path, idempotent re-run and three loud-failure paths pinned. docs/development.md and docs/features.md record the command and state explicitly that the earlier manual host fix is NOT in git. No new runtime dependency, workflow change, catalog row or source comment.

### G8: Resize and layout-reflow parity

Status: done (14 red-then-green kittest pins at two viewport sizes per surface; no catalog rows moved, counts stay 269 applicable / 153 wired / 69 effect-pinned / 17 intentional-diff / 30 gaps; see the landing note). Priority P1 (user-visible bug). Blocks: none. Recorded after G7.

Owner found that widening the window does not widen the entry list. Review how the original 7zFM components behave on resize and fix/reflow ours:
- Upstream: read `CPP/7zip/UI/FileManager/App.cpp`, `Panel.cpp`, `PanelListNotify.cpp`, `resource.rc`, `ProgressDialog2a.rc` for WM_SIZE handling, panel/list/tree/status anchoring, column-header widths, minimum sizes and dual-panel (F9) redistribution. Cite each file:line.
- Ours: kittest at multiple viewport sizes (e.g. 900x600, 1280x800, 1600x900) must prove the entry list	width grows with the window width, the tree/list split stays proportional, column widths and status cells reflow, resizable dialogs (T30) lay out their contents rather than leaving dead space, and no control overflows or collapses. Write FAILING tests first, then fix the egui layout with available-width/height (no hardcoded widths where upstream stretches).
- Review every resize-sensitive surface: main panels, tree pane, column headers, address bar, status bar, toolbar groups, Add/Extract/Options/Properties/Progress/Messages dialogs, and the progress dialog while running.

DoD: upstream citation per behavior, kittest pins at >=2 sizes for each reviewed surface, no viewport-size regressions, `just check` green (incl `just parity`), one commit, docs/features.md/gaps.md/tasks.md/roadmap.md updated, pushed. No new deps, no comments in source, no blocking render.

Landing note: read from the pinned clone `d3296e39e1f1f92c7b41c0c3848e65640428d42d`: `CPP/7zip/UI/FileManager/FM.cpp:1183-1229` (`MoveSubWindows` — toolbar `AutoSize`, dual panels split at `g_Splitter.GetPos()` with the focused panel full-width in single mode), `FM.cpp:130-186` (`kSplitterWidth`, `kPanelSizeMin = 120`, `CSplitterPos::SetPosFromRatio` preserving the split RATIO across window resize), `FM.cpp:964` (default half split), `Panel.cpp:578-579` (status parts `{220, 320, 420, -1}` — the last part absorbs the remaining width), `Panel.cpp:607-642` (`ChangeWindowSize` stretches the address combo to `xSize - kStartXPos - 10`, `_listView.Move(0, kHeaderSize, xSize, yListViewSize)` full panel width, status bar full width), `Panel.cpp:644-653` (`OnSize`), `ComboDialog.cpp:42-57` (`OnSize` → `ChangeSubWindowSizeX(_comboBox, xSize - mx * 2)`), `CopyDialog.cpp:38-53` (`ChangeSubWindowSizeX(_path, xSize - mx - mx - bx - mx)`), `ListViewDialog.cpp:133-160` and `MessagesDialog.cpp:62-74` (list stretches to the grown dialog), `GUI/CompressDialog.rc:63` (`IDC_COMPRESS_ARCHIVE` width `xc - bxsDots - 12 - xArcFolderOffs` — the dialog-wide field), `GUI/ExtractDialog.rc:32,36`, `EditPage2.rc:4,8,12` (`xc - m - bxsDots`) and `FoldersPage2.rc:8` (`xc - m - m - bxsDots`).

Fixes (owner bug included): (1) the entry list now widens with the window — details/list rows are drawn as justified rows (content-measured fixed widths for Size/Modified/Created/Comment/Folders/Files, the Name column filling the remaining panel width) instead of an `egui::Grid` whose columns size to content and never grew; (2) narrow "..." text fields stopped truncating: the panel address bar and the Add archive path, Extract destination, Copy/Move destination, Create Folder, Create File, Select mask, Options Folders working-path and Editor viewer/editor/diff fields stretch across their row/dialog like the upstream widths above, using a right-to-left row with a measured label reserve (a plain fill fed back into the egui window size and grew unbounded — caught by the Add-dialog resizability pin); (3) the tree/list split is proportional again (35% of the panel width, min 80) where it was capped at 200px, matching `SetPosFromRatio`'s ratio-preserving resize; (4) the status-bar path cell truncates at a measured width so all cells stay on one line like upstream's fixed status parts; (5) the legacy extract-bar destination field grows with the window. Fixed sizes stay where upstream is fixed (Add/Extract/Options window frames, password prompts, Rename — T30) while their fields still span the dialog as upstream's `.rc` widths do.

Tests: fourteen new kittest tests in `crates/sevenz-fm/tests/ui.rs`, each written red first: `entry_list_and_tree_split_grow_with_the_window_width` (900x600 and 1600x900: row width grows, split fraction ≈ 0.35 at both), `panel_address_bar_grows_with_the_window_width`, `dual_panels_split_the_window_width_when_f9_is_pressed`, `column_headers_reflow_with_the_window_width`, `status_bar_cells_stay_on_a_single_line_at_small_and_large_viewports`, `toolbar_button_groups_stay_visible_at_small_and_large_viewports`, `copy_dialog_destination_field_fills_the_dialog_and_grows_when_resized`, `create_folder_and_create_file_fields_fill_the_dialog_width`, `selection_dialog_field_fills_the_dialog_width`, `add_dialog_archive_path_fills_the_dialog_width`, `extract_dialog_path_field_fills_the_dialog_width`, `options_editor_and_working_folder_fields_fill_the_dialog_width`, `progress_dialog_lines_reflow_within_the_window_when_resized` and `messages_dialog_rows_reflow_within_the_window_when_resized` (default + corner-dragged size per dialog). All 278 UI tests pass with no weakened assertion; no new dependency, no catalog row change and `just parity` regenerates a byte-identical checklist.

### T43: Win32-classic theme (light) + bevel helpers

Status: done (`crates/sevenz-fm/src/theme.rs`; see roadmap Done for what landed). Blocks: none; T44 depends on it. Research: see the orchestrator's message (hand-roll, zero deps; catppuccin-egui as structural inspiration; bevels via two 1px strokes; egui declares native-looking UI a non-goal).

Landing note: `theme.rs` holds the palette consts, `AppTheme { ClassicLight, Dark }` (code default ClassicLight, switchable via `App.theme`; no settings UI), `apply` (`set_theme` + `set_style_of(Theme::Light, ...)`; Dark never mutates the default style) and the `bevel_frame`/`bevel_button` helpers (two 1px L-shaped strokes, light top-left / shadow bottom-right, inverted when sunken under press). `App::render` applies once per theme change — applying per frame was found red: egui's style-version bump discards the pass and shift+click dispatched the wrong command (`shift_click_dispatches_a_range_selection` caught it). Bevels are wired into `toolbar_button`, the menubar panel frame and the About dialog's content frame; captions and i18n tables untouched. Tests (all red before the wiring existed, green after): `light_theme_renders_the_win32_classic_palette` (style inspection of `Theme::Light`), `dark_theme_keeps_the_default_visuals` (Dark style identical between a light-themed and dark-themed app), `menubar_and_toolbar_paint_classic_bevel_seams` (asserts the actual `Shape::LineSegment` painter output — white/shadow seams — via `Context::run_ui`, no GPU or new dependency). Font choice: egui default font at default sizes (body/button 13px, the closest available metric to Segoe UI 9pt; pinned in the theme's decision, no `FontDefinitions` change — a 15px body was tried and reverted because it broke the shift+click pin). Golden re-capture: `~/Desktop/screenshots/golden/t43-menu-toolbar.png` + `diff-t43-menu-toolbar.png`, ours-T43 vs ours-v0.2.0 SSIM distance 0.334416 / AE 69784.5 vs a 0 noise floor, noted in the report.md addendum; no cross-app claim (the wine reference capture was not re-taken). `just parity` regenerated byte-identical (no catalog move); `just check` green; all 281 UI tests pass.

Scope: hand-roll a `theme` module — classic palette (face `#C0C0C0`, shadow `#808080`, dark `#000000`, highlight `#DFDFDF`/white, selection navy/white, per the 98.css/7.css specs), `fn apply(ctx, Theme)` using `set_style_of` for Light = Win7-classic (Segoe UI 9pt metrics; no Tahoma bundling — metric-compatible default is fine, pin sizes against the golden image) and Dark = the existing visuals; `bevel_frame`/`bevel_button` painter helpers (two 1px L-shaped strokes, 7.css box-shadow mapping); spacing/button padding/menu metrics matched to golden captures. Keep dark mode fully working; fonts via `FontDefinitions` only if the default differs visibly from the golden reference. No new dependencies (catppuccin-egui/egui_style/etc. are inspiration only — bevels are not expressible in `WidgetVisuals`).

DoD: theme module with palette + per-theme application, bevel helpers used by the toolbar and at least one dialog, kittest pins that light theme renders the classic palette and dark theme unchanged, golden re-capture of the menu/toolbar region shows the palette applied (SSIM score vs the v0.2.0 capture recorded, no pixel-identity claim), `just check` green, one commit, docs/features.md/tasks/roadmap updated, pushed.

### T44: Componentize the repeated UI patterns (ui_kit)

Status: done (`crates/sevenz-fm/src/ui_kit.rs`; see roadmap Done for what landed). Blocks: none. Was after T43.

Landing note: duplication measured before the move — 8 `label_reserve` call sites, 8 `right_to_left` field rows in lib.rs (+1 in panel.rs), 3 separate galley-measure blocks, 22 `egui::Window::new` shells with `.resizable(...).collapsible(false)`, 12+ Ok/Cancel/Yes/No button-row blocks, and the toolbar group with 5 `toolbar_button` call sites; after the move the field rows, prompt shells, choice rows, toolbar groups, status-bar cells and column headers all route through one component each. The API (all fn-based, no `Widget` trait, no new dep): `dialog_field_row(ui, value, label, hint, browse) -> bool`, `toolbar(ui, options, icons, rendered, [labels; 7]) -> Option<ToolbarSlot>` (dispatch stays in the shell because Add/Extract commands depend on archive/panel state), `status_bar(ui, path, cells)`, `column_header(ui, label, width)`, `text_width`/`label_reserve`, `prompt_window(ctx, title, resizable, body) -> Option<R>` and `choice_row(ui, &[captions]) -> Option<usize>`. The stretchable rows (Add archive path, Extract destination, Copy destination, Create Folder/File, Select mask, Options editor/viewer/diff), 11 prompt/confirm windows (password, overwrite, file overwrite, delete, cancel-confirm, copy, new folder, create file, rename, selection, benchmark/archive-edit button rows) and the status-bar cells were absorbed; the password-prompt row (masked edit + Show Password checkbox), the Extract-dialog password field (fixed 90px) and the Options work-folder row (enabled-gated, no label) keep their inline layouts — forcing them through `dialog_field_row` would change their fixed-size/non-stretching geometry, so they are left and named here per the no-speculative-abstraction rule. `tree_panel`/`show_tree_node` stay in `panel.rs` (single recursive call site; moving them would only relocate code without deduplication), and the column headers now share `column_header` + `text_width` with lib.rs. Captions, i18n keys, command dispatch, reject policy and non-blocking render unchanged; all 281 UI tests pass with ZERO edits (test names untouched); `just parity` byte-identical; `just check` green; one commit.

Scope (for reference): extract the repeated GUI patterns into `crates/sevenz-fm/src/ui_kit.rs` (fn-based widgets, the egui idiom): `dialog_field_row` (label + stretchable field, from G8), `toolbar` builder (seven-button groups with show-text/large toggles), `status_bar_cell`/parts, `tree_panel` and `column_header` wrappers, prompt/confirm windows. No `Widget` trait unless sizing demands it. Do NOT change behavior or captions; i18n untouched; kittest pins keep passing with at most label-neutral adjustments. DoD: no duplicate layout code for these patterns, all existing tests pass, `just check` green, one commit, docs updated (features.md "componentization" note), pushed.

### T47: Directory argument opens the panel browser (P0, released bug)

Status: done. Priority P0. Evidence: golden2 run (`~/Desktop/screenshots/golden2/report-list-nav.md`) — `7zfm-rust /home/caio/Desktop/todos_apps.txt`-style folder argument opens an EMPTY list because `open_archive` runs 7zz listing on a directory, which yields nothing. Upstream 7zFM opens the folder in its panel (`CPP/7zip/UI/FileManager/PanelFolderChange.cpp` `BindToPath`); our panel navigation (T4/T32) already supports folders — the CLI argument path just never uses it.

Landed: the first frame now routes a `pending_open` argument that is an existing directory and not an archive candidate through `navigate_panel` on the focused panel (same panel lister worker and reject policy as T4/T32 navigation); archive candidates and nonexistent paths keep the open-archive flow and error banner. Kittest pins in `crates/sevenz-fm/tests/ui.rs`: directory argument lists the real folder and navigates (subfolder, parent), an archive candidate still opens the archive view, a nonexistent path keeps the error banner. Upstream citations in docs/features.md (`FM.cpp:982-996`, `App.cpp:117-142`, `PanelFolderChange.cpp:76,315-334`).

Scope: in `main.rs`/`App::new`, when the argument is an existing directory and not an archive candidate, start the app in panel navigation at that folder (panel list shows the real contents); archive candidates keep the current open-archive behavior; nonexistent paths keep the current error. Kittest pins red→green for both modes; docs/features.md updated.

DoD: folder argument shows the real folder listing in the focused panel; archive argument unchanged; `just check` green; one commit; pushed.

### T48: File-list visual parity deltas (measured, P1 after T45/T23)

Status: done (one commit on `main`; see landing note). Priority P1. Evidence: golden2 measured values (`~/Desktop/screenshots/golden2/report-list-nav.md`): list background gray vs white (fixed by T45); row pitch 30px vs 17px; 9 reference columns vs our 7 (missing Attributes, CRC, Encrypted, Method, Block — derivable from `-slt` where present); date format nanoseconds vs minute precision; sizes raw vs grouped with folder aggregation; status bar flat vs three sunken 3D cells; font metrics.
Scope: after T45 (theme) and building on G5 columns, fix row pitch/spacing, date format (minute precision), thousands-grouped sizes with folder aggregation, the remaining 2-4 derivable columns (Attributes/CRC/Encrypted/Method/Block from `-slt`), and the sunken 3-cell status bar styling. Also from the owner side-by-side (2026-12-09): file names are **left-aligned** upstream, not centered; column headers are a **flat row with 1px separators and a sort indicator**, left-aligned, not rounded centered pills; the header row is short and the list shows a **visible vertical scrollbar**; all seven columns must fit without horizontal clipping at 1280px. Pin each with kittest at two viewport sizes. Document non-derivable fields with citations.
DoD: measured row pitch within ~±2px of reference, date/size formats match, columns complete or decided, kittest pins, `just check` green, one commit, docs updated, pushed.

Landing: owner direction narrows the original block — the four-part status bar stays exactly as T49/G4 left it (no sunken-cell restyle, no extract strip), and the `..` row keeps its T56-pending behavior. Both list surfaces (the filesystem panel and the legacy archive view) now use one detail-row renderer: a 16 px cell at 0 px vertical item spacing replaced the measured 30 px pitch (upstream 17 px, within 1 px), with the Segoe `Small` font (11.5 px) so text stays legible and the T54 toolbar metrics are untouched. Headers are flat 16 px rows with left-aligned captions, a 1 px separator per boundary and a triangle on the sorted column instead of rounded centered pills; names are left-aligned, numeric cells are right-aligned in the theme's monospace face (tabular digits), and each cell is clipped to its column. All seven filesystem columns fit inside 1280 px; a `ScrollBarVisibility::AlwaysVisible` vertical scrollbar is exposed on both list surfaces. Time defaults to `TimeDisplay::Minute` (`2026-12-09 18:27`, no nanoseconds) and sizes are space-grouped (`2 048`); folder rows sum all descendant files recursively (upstream `CFsFolderStat::Enumerate`, `FSFolder.cpp:154-175`, `CalcItemFullSize:1024-1032`).

Column decisions against ip7z/7zip `d3296e3`: Packed Size, Attributes, CRC, Encrypted, Method and Block are derivable from real `7zz 26.06` `l -slt` output (fixture `tests/fixtures/sample.slt.txt`: `Packed Size`, `Attributes`, `CRC`, `Encrypted`, `Method`, `Block` lines) and are now parsed into `Entry`/`ArchiveMeta` and shown in the nine-column archive view; their captions are upstream's `PropertyName.rc:12,13,19,23,26,31` and their 7z-handler setters are `7zHandler.cpp:596,620-622,643-644`. Filesystem folders keep upstream's seven visible columns because `PanelItems.cpp:25-35` hides Packed Size and Attributes there. Created stays empty for archive rows: `7zHandler.cpp:617` carries `kpidCTime` in-process but `l -slt` prints only Modified, so no value is invented; Comment stays empty because `FSFolder.cpp:609` deliberately leaves `kpidComment` unset and `l -slt` has no per-entry comment (`PropertyName.rc:32` is only a caption). Folders/Files are derived from child entries as before (`Agent.cpp:1237-1241`), and archive folder sizes now sum descendant file sizes (`Agent.cpp:1274-1276,1290-1292`). No catalog row, command, dialog, worker or dependency changed; three new i18n keys are translated in all seven tables. Kittest pins: `detail_rows_have_upstream_pitch_at_two_viewports` (1000x700 and 1280x800), `column_headers_are_flat_left_aligned_and_show_the_sort_indicator`, `numeric_cells_are_right_aligned_with_tabular_digits`, `all_seven_columns_fit_without_clipping_at_1280`, `panel_list_shows_a_visible_vertical_scrollbar`, `date_and_size_cells_use_grouped_upstream_formats`, `folder_rows_show_recursive_aggregate_sizes`, `archive_panel_renders_the_nine_upstream_columns` and `legacy_archive_view_renders_slt_values_in_nine_columns`, plus core pins for grouping, minute precision, `-slt` fields, archive folder sums and column sets. Only the assertions that encoded the old 30 px pitch, second precision or three-column archive view were adjusted; every `parity_<row id>` tag and dispatch/reject pin stays intact.

### T49: Simplify the bottom area (remove the inline extract strip)

Status: done. Priority P1 after the prototypes. Owner observation (2026-12-09, original 7zFM 26.06 on Windows): the original has NO inline extract bar — only the status bar (`0 / 2 object(s) selected` plus sunken cells). Ours adds an "Extract to: [path] Browse | Extract selection" strip and a drop zone above the status bar. T51 (running original, same build date 2026-11-06) confirmed the extension and the functional bug: the toolbar Extract action demanded the strip destination and errored when it was empty.

Scope: match upstream — extraction happens through the Extract dialog (already implemented, T7/G6); remove the inline destination strip and the drop zone from the shell (keep drag-to-extract working through the existing drag path, or route drops to the Extract dialog with the destination prefilled). Status bar keeps the four upstream parts. Update the extract flow pins and the golden comparison note.

Landing: the `Extract to:` field, its Browse/Extract-selection buttons and the drop-zone pane are gone from the shell; the four-part status bar now sits on the bottom edge, with the error banner and the native-Wayland notice rendered as status cells so no message is lost. Toolbar/menu Extract and in-app row drops now dispatch `Command::RequestExtract { paths }`, which opens the T7 Extract dialog pre-filled with the archive, current selection and a derived destination (`Panel.cpp:1008-1038`, `FM.cpp:890`, `CompressCall.cpp:255-274` upstream); the legacy view derives the parent folder of the open archive, panels reuse the panel archive/frame logic, and drag/drop from the OS still opens the T29 Add dialog. `App.dest`, `Command::SetDestination` and `DialogKind::ExtractDestination` were removed with the strip; `SubmitPanelExtract` still starts the same async op with progress/cancel and password/overwrite retries. Panel rows now set a dnd payload and the central panel is the drop target. `bottom_area_has_no_inline_extract_strip_or_drop_zone`, `toolbar_extract_with_no_typed_destination_opens_the_dialog_and_dispatches_the_selection` and two dnd pins (legacy archive row, panel row) are red→green; the strip-only tests were repointed at the dialog, and every `parity_<row id>` tag stays intact.

DoD: no inline extract strip; drag/drop extraction still works and is pinned; status bar matches upstream; `just check` green (incl `just parity`); one commit; docs updated; pushed.

### T50: Folder tree as an optional, off-by-default extension

Status: open. Priority P2 after the prototypes. Owner observation: the original 7zFM has NO folder tree at all (`CPP/7zip/UI/FileManager` has no TreeView/PanelTree; verified at pinned 26.06), so the tree we built (T4b) is an extension, not parity. The owner considers it may have been unnecessary.

Scope: keep the tree code but make it an explicit, toggleable extension, OFF by default so the shell matches upstream's two-panel list layout. Owner decision (2026-12-09): menu entry `View > Show folder tree` placed at the top of the View menu (directly above the upstream `Toolbars` submenu), shortcut **Ctrl+B** — the common sidebar-toggle convention — because **F9 is already the upstream dual-panel toggle** (`IDM_VIEW_TWO_PANELS`, `resource.rc:109`, `PanelKey.cpp:78`) and must keep its parity binding. Document the F9 conflict so nobody re-binds it by accident. Folders still navigate by Enter/Backspace/address bar. The prototype winner may revive it as a PeaZip-style navigation sidebar — if that wins, the same toggle turns it on by default and it is styled per the chosen theme; the catalog/features wording must then say "extension, on by default", not parity.

DoD: tree hidden by default; toggle in View menu dispatching a registry command; kittest pins for default state and toggle; catalog/features wording corrected (tree = extension); `just check` green; one commit; docs updated; pushed.

### T51: Parity re-audit against the RUNNING original, including our extensions

Status: done (one commit; `just check` green incl `just parity`; see landing note). Priority P1 after the prototypes. Owner finding (2026-12-09): with the real 7zFM 26.06 (build date 2026-11-06, the same build as our Containerfile pin — confirmed, no version drift) installed on Windows, structural divergences we had never catalogued are obvious: the original has **no folder tree** and **no inline extract strip**, its address row is a **drive combo** (icon + `Computer\` + arrow), and the bottom is a **single status bar** with four sunken parts. Our golden rounds measured regions (menubar/toolbar/list/status) but never flagged these as deviations, and the parity catalog only counts UPSTREAM items — features we ADD are invisible to it. That is the gap.

Scope (audit only, no implementation):
1. Side-by-side walkthrough of every surface against the running original under wine (infra exists: pinned wine image, digest-verified `7z2606-x64.exe`, Xvfb, matched window size). Use the real binary — not source inference — for the visual/behavioral verdicts; cite upstream source only for intent.
2. Record per surface: `replicated` / `divergent` / `extension` (ours only) / `missing`. At minimum: folder tree, inline extract strip + drop zone, address row (combo vs editable+Go+Ancestors), status bar parts, toolbar labels/height, menu contents, Add/Extract/Options/Properties dialog shapes, panel columns, view modes.
3. Fix the MECHANISM: add an `extension` concept to the parity artifacts — a section in `docs/parity.md` (or a `[[extensions]]` list in `parity/catalog.toml` if the validator can take it cheaply) enumerating features this build adds with an explicit keep/remove decision and owner reference. Extensions must stop being invisible; the parity percentage must state that extensions are excluded from upstream coverage by definition.
4. Produce a ranked list of divergences (severity, effort) and generate one task per fix or one explicit decision per keep. Do not change feature code in this task.
5. Cross-check the two earlier golden reports for anything they missed and say explicitly what they did not catch and why (e.g. region cropping hid the strip inside the "status bar" crop).

DoD: the four-way verdict table with evidence (capture paths under ~/Desktop/screenshots/parity-audit/), extension tracking landed in the parity artifacts, validator/`just parity` green, new tasks/decisions queued, docs updated, one commit, pushed. No claim without a capture or a cited source line.

Landing: the read-only audit is in `~/Desktop/screenshots/parity-audit/report.md` with 49 captures in that directory (reference frames `ref-*.png`, ours `ours-*.png`, plus the harness under `/tmp/opencode/parity-audit/`), two MD5-identical frames per surface and the version cross-check (7zFM.exe and 7zz both 2026-11-06). The mechanism landed separately from the captures: `parity/catalog.toml` gained six `[[extensions]]` entries (tree, removed extract strip, hidden files, Diagnostic messages, supported formats, Language menu), `tools/parity.py` validates them without folding them into `counts()`, and the generated checklist gained the extensions table. `tools/test_parity.py` was red on a duplicate/unsupported/unreferenced extension, a missing table and a catalog write that dropped extensions, then green. Counts stay 269 applicable / 154 wired / 74 effect-pinned / 16 intentional-diff / 25 gaps (total 527). The ranked divergences already have their own tasks (T48-T56, T61) and were not implemented here.

### T52: Context menu second pass — the entries that are now feasible

Status: done (commit dd15f27; worktree commit 60f8d76; `just check` green). Priority P1 after T51. Owner compared the real 7zFM context menu on Windows 26.06 (build 2026-11-06) and asked what else is viable. Current menu (T13/T31/T26): Open, Open Inside, Rename, Copy To, Move To, Delete, Properties, CRC submenu (11 algorithms), Create Folder, Create File. Upstream reference (`CPP/7zip/UI/FileManager/PanelMenu.cpp:1083-1160`, `MyLoadMenu.cpp:588-739`, captions/accelerators in `resource.rc`):

NOW FEASIBLE (implement):
- **View (F3), Edit (F4), Open Outside (Shift+Enter)** — the G6 external-tool provider already launches configured programs (F3/F4/Edit > Diff are bound). Wire these three entries through the same provider; they were "no command exists" in T13 and are no longer so.
- **7-Zip submenu**: `Add to archive...` (opens the existing Add dialog, T7 prefill), `Add to "<name>.7z"`, `Add to "<name>.zip"` (immediate add with the derived `CreateArchiveName` style name through the existing add flow, no dialog). Omit the `... and email` variants — upstream greys them without a mail client and Linux has no MAPI.
- **Split file... / Combine files...** — upstream splits raw files in-process (`CPP/7zip/UI/FileManager/PanelSplitFile.cpp`), not through 7zz, so it is implementable in our `fsops` domain like copy/move/delete: a volume-size dialog (upstream `SplitDialog.rc` shapes) and byte-chunk splitting; combining concatenates the selected volumes back. Real filesystem effect tests (split then combine reproduces the original bytes), kittest pins for the dialog and dispatch.
- **Accelerators in the labels** — upstream shows them (Open Enter, Open Inside Ctrl+PgDn, View F3, Edit F4, Open Outside Shift+Enter, Rename F2, Copy To F5, Move To F6, Delete Del, Properties Alt+Enter, Create Folder F7, Create File Ctrl+N). Render the same text in the popup and keep the keys bound.

STAY DECIDED GAPS (cite, do not invent): `Comment...` (archive property, no 7zz switch), `Link...` (NTFS reparse points), `Alternate streams` (NTFS ADS), `Open Inside *` / `Open Inside #` (wildcard mount semantics we do not have), dynamic Shell/7-Zip verbs.

DoD: every implemented entry has a kittest dispatch pin and, where it touches the filesystem/7zz, a real effect test; labels use upstream captions plus accelerators through the seven i18n tables; the decided gaps are cited in docs/gaps.md; `just check` green (incl `just parity`); one commit; docs updated; pushed.

### T53: Address row parity (single combo, no duplicate path line)

Status: done (one commit; single address row, path dropdown with ancestors/favorites/history, kittest pins, two new i18n keys in all seven tables, `just check` green incl `just parity`; see the landing note). Priority P1 after T51. Owner side-by-side (2026-12-09): upstream shows ONE row — up-arrow button, drive/folder icon, and an editable path combo with a dropdown arrow (`CPP/7zip/UI/FileManager/Panel.cpp:92,570-590`, `PanelFolderChange.cpp:522-530`). Ours renders the path twice (a label line above and an editable field) plus `Go` and `Ancestor folders` buttons, costing ~48px of vertical space.

Scope: collapse to a single upstream-shaped row: back/up affordance, path icon, editable path field that navigates on Enter, dropdown listing history/ancestors (fold T32's ancestors into that dropdown instead of a separate button), remove the duplicated label and the `Go` button. Keep keyboard focus/Tab behavior (T24/T32) and the Ctrl+B tree toggle unaffected. Kittest pins for the single-row layout, Enter navigation, dropdown contents and no duplicated path text; no behavior removal for history/ancestors.

DoD: one row; both navigation paths still work; `just check` green (incl `just parity`); one commit; docs updated; pushed.

Landing note: `panel::show` now renders one horizontal address row per panel — an up-arrow button (`Str::AddressUp`) that dispatches `NavigatePanel` to `parent_path`, a drive/folder icon painted with `chrome::icon`, the stretching `TextEdit` with Enter navigation and the existing focus id, and a chevron `MenuButton` (`Str::PathDropdown`) whose popup opens with `chrome::breadcrumb` and then lists `core::ancestor_paths`, session favorites and folder history, each dispatching `NavigatePanel`. The separate breadcrumb strip, `Go` button and "Ancestor folders" menu button are removed; the T59 breadcrumb visuals live in the dropdown, the Folders History window and Esc/outside-click dismissal are unchanged, and no command, lister or worker changed. New `Str::AddressUp` and `Str::PathDropdown` keys are translated in all seven locale tables. Kittest: `address_row_is_one_row_without_a_duplicate_path_line_or_go_button`, `address_row_up_button_navigates_to_the_parent_folder`, `address_dropdown_lists_ancestors_history_and_favorites` and `typing_a_path_in_the_address_bar_navigates_on_enter_asynchronously` are red→green; the T32 ancestor/dismissal pins now click the dropdown, the two path-count pins expect only the status-bar copy, the breadcrumb pin opens the dropdown, and one CRC-dismissal pin clicks the other panel's address field as its outside target because the smaller row shifts the context menu over the status bar. All `parity_<row id>` tags stay intact; no catalog row or runtime dependency changed. The Ctrl+B tree toggle belongs to still-open T50 and is untouched here.

### T54: Toolbar geometry parity (compact, no per-button frames)

Status: done (one commit; compact seven-button row, hover-only feedback, kittest geometry pins, `just check` green incl `just parity`; see the landing note). Priority P1 after T51. Owner side-by-side: upstream's toolbar is one compact row (~40px) of the seven buttons with 24px icons and the label below, uniform spacing across the whole set (`App.cpp:144-197`, `resource.rc:170-183`); ours draws each button inside a padded bevel frame with visible gaps between groups, which both enlarges the bar (~71px measured in golden2) and breaks the upstream grouping.

Scope: with the classic theme reverted (T45), render the toolbar as upstream: no per-button bevel/padding box, icon-over-label, uniform item spacing across Add..Info, correct hover/pressed feedback only, height within a few px of upstream. Keep the embedded upstream bitmaps, the show-text/large-buttons toggles (T23) and the G4 order pin.

DoD: numeric `Rect`/height assertions matching upstream within ~4px; order/labels/toggles still pinned; `just check` green; one commit; docs updated; pushed.

Landing note: `ui_kit::toolbar_button` no longer adds an `egui::Button::image_and_text` inside a `chrome::frame`; it allocates one clickable item, paints the embedded 24x24 bitmap above a measured caption galley, and paints the theme's hover/active fill and stroke only while hovered or pressed. Removing the per-button frame is the red behind `toolbar_is_one_compact_row_with_icon_above_label_and_no_per_button_boxes_parity_cfg_toolbar_spacing` (43px rect height, 8px uniform gaps across all seven, no small `Shape::Rect` inside a resting button, icon mesh above the label) and `toolbar_button_feedback_appears_only_on_hover`; `toolbar_row_stays_compact_in_every_theme` bounds the row in all ten themes. Large Buttons scales the whole item so the pre-existing strict width AND height increase pins still hold; Show Buttons Text still narrows the item while its widget_info label stays. The two numeric gap tests, the G4 order/label pin, the `icons_rendered` order pin, the bitmap-size pins, the T59 not-bevel-by-default/bevel-under-Classic pins and all `parity_<row id>` tags pass unchanged. The old 32px side-by-side button rect became 43px with the caption below, matching upstream's ~40px row within 3px; no catalog row, command, i18n key, workflow or dependency changed.

### T55: Window title follows the focused panel path

Status: open. Priority P2. Upstream sets the window title to the focused panel's current folder (`CApp::RefreshTitle`, `CPP/7zip/UI/FileManager/App.cpp:963-971`, fallback `7-Zip`); ours stays `7zFM-rust`.

Scope: set the viewport title from the focused panel path, update on navigation/focus/panel toggle, fall back to the app name when no path is open. Kittest pin on the title string after navigation and focus change.

DoD: title tracks the focused panel; pinned; `just check` green; one commit; docs updated; pushed.

### T56: Show ".." item defaults off

Status: open. Priority P2. Upstream defaults `ShowDots = false` (`CPP/7zip/UI/FileManager/RegistryUtils.cpp:136`), and the owner's original screenshot shows no `..` row; ours shows it by default.

Scope: default the T17 Settings checkbox to off, keep the toggle (and the existing settings-page test), and make the list behave like upstream: no `..` row unless enabled; backspace/parent navigation unchanged. Verify against the running original that the row is absent with the default settings and cite the registry source.

DoD: default off with a kittest pin (row absent by default, appears when toggled); `just check` green; one commit; docs updated; pushed.

### T57: All ten approved themes, Segoe default, Automatic/Light/Dark switch

Status: done (one commit; ten themes + three modes, Segoe + Automatic default, View submenus, seven i18n tables complete; `just check` green incl `just parity`; see the landing note). Priority P1. Owner decision (2026-12-09): all 22 prototype screenshots (`~/Desktop/screenshots/prototypes/summary.md`) were approved. Implemented all ten themes in the theme registry, with **Segoe typography** as the code default, following the system light/dark by default ("Automatic"), plus a runtime switch.

Scope:
- Extend `ThemeId` with the ten prototype themes: egui default, Win32 classic, Fluent, flat-minimal, compact, comfortable, accent-blue, Segoe typography, high-contrast, soft-neutral (plus the existing System/Classic compatibility — fold or alias as needed, say which). Each theme gets its own palette/style module with the light/dark pair from `summary.md`, including rounded corners, spacing, selection accent, shadows where egui can express them (verify via local crate source), and the font scale that defines it.
- Separate THEME (which style) from MODE (`Automatic` = follow system, `Light`/`Dark` = forced). `theme::apply(ctx, theme, mode)` preserves the once-per-change doctrine. Default = `Segoe` + `Automatic`; dark mode from the system is honoured.
- Runtime switch reachable from the menu: `View > Theme` submenu with the ten themes (checked current), and a `Mode` submenu with **Automatic / Light / Dark** (checked current). Keep upstream captions for surrounding menu items; add the new keys to all seven i18n tables. Choose the exact nesting that fits the 7zFM View menu and state it in the report.
- Repin/extend kittest: default is Segoe+Automatic, switching theme applies its palette/mode, forced Light/Dark override the system, menu shows all ten + three modes, all 7 i18n tables complete. Existing tests keep passing.
- Prototype-only staged visuals (full-row selection, per-row gridlines, tree indent guides/icons/sections, sectioned sidebar, status sunken cells) stay follow-up work (T59) — do NOT fake them inside this task unless egui can express them declaratively; say which are included.

DoD: ten selectable themes with light/dark pairs, Segoe+Automatic default, menu switch with the three modes, kittest pins, `just check` green (incl `just parity`), one commit, docs/features.md + tasks.md + roadmap.md updated, pushed.

Landing note: `theme.rs` now has ten explicit `ThemeId` variants with one styling fn each (`Egui`, `Classic`, `Fluent`, `FlatMinimal`, `Compact`, `Comfortable`, `AccentBlue`, `Segoe`, `HighContrast`, `SoftNeutral`). The old `System` entry folds into `Egui`: system following moved to `ThemeMode::Automatic`, so `ThemeId::System` no longer exists and `ThemeMode` owns `ThemePreference::System/Light/Dark`. `Classic` keeps the T45/T43 Win32 palette and bevel helpers and gains the prototype's dark adaptation. All light/dark palettes, radii, spacing, selection accents and shadow settings come from `summary.md`; egui 0.38 supports `window_shadow`/`popup_shadow` offset/blur/spread/color only, so elevated themes use those and shadowless themes use `Shadow::NONE`, while structural treatments stay T59. `theme::apply(ctx, theme, mode)` writes both style sets, the preference and the bevel flag only when `App.theme_rendered` differs from `(theme, mode)`; Segoe installs embedded Liberation Sans/Mono (SIL OFL 1.1, attribution in docs/ATTRIBUTION.md) at the prototype's type scales. `Command::SetTheme { theme, mode }` replaces the old `{ id }` form and is dispatched by the new `View > Theme` (ten themes) and `View > Mode` (Automatic/Light/Dark) submenus appended after Refresh, with the current item checked via `Button::selected`; 15 new keys are translated in all seven tables. The status strip uses one `theme::status_rhythm(ctx)` token for top/bottom padding and identical gaps between every cell, preserving the upstream four-part layout. New kittest pins: default Segoe+Automatic, palette switch, forced-mode override of a simulated system dark theme, menu entries/checked states/dispatch, bevels under Classic only, registry structure over ten themes and three modes, and even status gaps in all ten themes; the old pins were repointed, not weakened, and `parity_<row id>` tags stay intact. Harness viewport height moved from 400 to 600 (900 for the long context-menu case) so Segoe's approved larger type does not push interactive rows under the bottom panels; no assertion was relaxed. No catalog row, no new runtime dependency.

### T59: Implement the prototype's structural visuals

Status: done (one commit; ten-theme Segoe-first ordering, `chrome.rs` structural visuals, five new kittest pins, i18n complete in all seven tables, `just check` green; see the landing note). Blocks: none. Owner approved the prototypes' structural treatments: full-row file-list selection (all seven columns), visible row separators/grid, PeaZip-inspired sectioned navigation sidebar with icons/chevrons/indent guides and a breadcrumb address row with the in-archive segment highlighted, sunken status cells, per-widget borders and theme-appropriate shadows. Read `~/Desktop/screenshots/prototypes/summary.md` (sections "Full-row selection", "PeaZip-inspired navigation sidebar", "Border treatment by surface group", "What is renderable today vs follow-up work") and turn each into a task-sized slice with real component work in `ui_kit.rs`/`panel.rs`, pinned by kittest. The owner picked all ten, so this work can start.

Landing note: `ThemeId::ALL` now leads with `Segoe` (the default), so `View > Theme` and the registry both list it first; all ten themes and three modes stay. `chrome.rs` ports the prototype's `borders`/`decor`/`sidebar_fill` specs and its painter primitives (`stroke_rect`, `bevel`, `line_h`/`line_v`/`guide_v`, `draw_chevron`, folder/file/archive/bookmark/drive/history icons), `draw_row_segments` (now per-row separators and vertical gridlines), `draw_full_row_selection` (full-width band, contrast text, left bar, per-theme outline), `sidebar_row`/`draw_sidebar` (sectioned ARCHIVE/BOOKMARKS/FILESYSTEM/HISTORY/OPEN surface in the existing tree column with live bookmark/ancestor/history data) and `draw_breadcrumb` (quick-nav, archive chip, underlined current segment, search glyph). `chrome::frame` adds the approved borders to the menu bar, toolbar and buttons, panel/header/address/status cells and dialog fields and buttons; `chrome::elevation`/`sidebar_elevation` add only the elevated themes' soft bands, and window/popup shadows stay in `Visuals` with Compact set to `Shadow::NONE`. The sidebar rows and breadcrumb glyphs are display-only (no new command); the prototype's scene scraping, fixed demo labels, always-on list icon column and remaining prototype-only follow-ups are dropped with reasons in features.md. Five kittest pins (Segoe-first menu/registry, shadow policy, row bands, borders, sidebar/breadcrumb) keep every `parity_<row id>` tag and all 298 previous UI tests passing; no catalog row or runtime dependency changed.

### T60: Split the task queue into one file per task and cap doc growth

Status: open. Priority P0 (next after the current parity batch). Measured at HEAD: `docs/tasks.md` 990 lines, `docs/parity-checklist.md` 543 (generated), `docs/gaps.md` 292, `docs/features.md` 251. Task prose, landing notes, superseded decisions and status history accumulated in one file; the user asked for ONE FILE PER TASK and a harness guard against this.

Scope:
1. Replace the single tasks.md blob with `docs/tasks/<ID>.md` — one file per task, each holding only: ID/title, status, purpose, scope, DoD, dependencies, and a short landing note (commit hash + evidence pointer). `docs/tasks.md` becomes a short INDEX (ID, title, status, priority, link), not the task bodies. Keep every current task (T50, T51, T55, T56, T60, G-series remaining, extensions) — no task may be dropped in the move; verify by ID count before/after.
2. Trim the bloated docs: `docs/gaps.md` keeps active divergences and cited decisions, removes superseded/repeated sections; `docs/features.md` keeps the as-is inventory and verification status, removes landing-note prose that belongs in task files; `docs/parity-checklist.md` is GENERATED — do not hand-edit it (exempt from the trim, note why in docs/README.md). `docs/roadmap.md` stays one line per task.
3. Harness guard: add a cheap stdlib check (python3 script under tools/, wired into `just check` and tools-test) that FAILS LOUD when a maintained doc exceeds a declared line budget (set budgets from the trimmed baseline, e.g. tasks.md index ≤ 40, gaps ≤ 180, features ≤ 200, architecture ≤ 120; generated checklist exempt) OR when docs/README.md does not index every maintained doc. No new dependencies, no CI workflow change, no hosted service.
4. AGENTS.md: at most one line pointing to the doc-size rule (keep the file lean). Dev workflow section in docs/development.md records the one-file-per-task convention.

DoD: one file per task with an index, no task lost, docs trimmed, size/index check red→green with a deliberately oversized doc, `just check` green, ONE commit, docs/README.md index current, pushed.

### T61: Full UI componentization audit (finish what T44 left inline)

Status: open. Priority P1. Order: after T59 (structural visuals landed) and before any further UI parity fix — new/modified UI should be born inside a component, not re-inlined.

T44 extracted the repeated patterns into `ui_kit.rs`, but explicitly left some surfaces inline with reasons, and T53-T60 added/changed UI (single-line address row with dropdown, compact toolbar, full-row selection/grid, sectioned sidebar+breadcrumb, status cells, theme widgets, bottom area). Audit EVERY UI render surface against the original 7zFM and componentize what remains inline, adapting each component to upstream parity at the same time:
- Inventory every `ui.*`/`egui::Window`/button/field/menu/`Painter` site in `lib.rs`, `panel.rs`, `chrome.rs` and `theme.rs`; classify each as a shared component (name it) or a one-off (justify).
- Expected candidates: address row + dropdown (T53), toolbar + tooltip/labels (T54), panel header, tree/sidebar rows + section headers + icons (T59), file-list row + header + selection band (T48/T59), status cells (T49/G4), menu bar + open popup frames and accelerators (T52/T59), dialog field/choice rows and prompt windows (T44/G6), breadcrumb (T59), error/notice surfaces.
- For each inline site, move the layout into a fn-based widget in `ui_kit.rs` (or a small dedicated module if it holds state), keep behavior/captions/`parity_<row_id>` tags intact, and align its geometry/labels with upstream 7zFM where a divergence remains (cite upstream file:line in the commit body).
- Guardrail: add a cheap structural check or doc table listing each surface -> owning component so a future feature cannot render a duplicate inline; no new trait layers/framework/deps.

DoD: every reviewed surface has a component owner or a written one-off justification; UI tests unchanged (except legitimate label/geometry pins), `just check` green, one commit, docs/features.md + tasks.md + roadmap.md updated, pushed. No behavior changes beyond upstream alignment.

### T40: Verify the two-asset release remotely (P1, after T39)

Status: done (all five release jobs green in run 48356226445; both assets published and verified; see landing note). Blocks: none. Bookkeeping task: diagnose and fix the CI setup failure, then verify the release remotely; no new user-visible feature.

Evidence from the T38 handoff: run 48312979909 (`https://github.com/c4i0b/7zFM-rust/actions/runs/48312979909`) failed `check (windows)` with async UI races, fixed in commit 012ea29; the re-dispatch 48315248082 (`https://github.com/c4i0b/7zFM-rust/actions/runs/48315248082`) passed the Windows build and Linux smoke but `windows-smoke` failed in setup with `curl: (22) ... 403`, so the release job was skipped both times. The tag `v0.2.0` still has only the verified Linux asset `7zfm-rust-v0.2.0-linux-x86-64` with digest `sha256:5265afbe67b3c534bc9d389caeb27a5b527f93ec4e5b202c85eb4134ddfb6eff`.

Scope: diagnose the `tools/ci-setup.sh` 403 with a focused test-first change (never silence the download or bypass verification), dispatch `gh workflow run release.yml --ref main -f tag=v0.2.0` from the host, wait for all five jobs, verify both assets and their SHA-256 on the release page, and check the notes for 7zz 26.06, the current parity counts, both asset rows and the wine-GUI limitation. Then mark T38 and T40 done with the cited run URL.

DoD: both assets verified with their digests, `just check` green, docs updated, one commit; no claim without evidence. Priority P1 (release completeness), after T39. The handoff also asked that the Linux digest stay `5265afbe...`; that is impossible without publishing a stale binary, because the tag is now built from the dispatch commit `5541e2d` (T41's icon and the later GUI work). The verified Linux digest is `bf6c6b56...` from the green run instead, and this deviation from the handoff expectation is recorded rather than hidden.

Landing note: three setup/publishing defects were fixed test-first, each with `just check` green before its commit: `72e87be` (the unauthenticated GitHub release download of the 7zz asset redirected to `release-assets.githubusercontent.com` and was rate-limited to 403; `tools/install-7zz.sh` now uses `gh release download` with the job token, three bounded retries and a direct-URL fallback, with the Containerfile digest check unchanged); `a3d83e3` (Git Bash `sha256sum` writes `hash *asset` with CRLF, so the inline `awk` lookup found no Windows digest; `tools/sha256-digest.sh` accepts both forms and fails loud); `68e9dc3`/`6ab575f` (the just.systems installer script also 403'd; `tools/ci-setup.sh` downloads it with retries, passes `GH_TOKEN` as `GITHUB_TOKEN` for the installer's own GitHub download, and runs it with `bash` as its arrays require); `5541e2d` (the setup test now filters an inherited `just` from PATH so the fake installer path is exercised on runners with just preinstalled). Red/green: `tools/test_install_7zz.py` 4/6 red then 6/6, `tools/test_sha256_digest.py` 5/5 red then 5/5, `tools/test_ci_setup.py` red on the retry, bash and inherited-just cases and green 5/5. Final run https://github.com/c4i0b/7zFM-rust/actions/runs/48356226445: `build` ✓, `build-windows` ✓, `linux-smoke` ✓, `windows-smoke` ✓ (exact `smoke ok: add, list, extract, test` under wine), `release` ✓; no job skipped. https://github.com/c4i0b/7zFM-rust/releases/tag/v0.2.0 now carries both assets: `7zfm-rust-v0.2.0-linux-x86-64` SHA-256 `bf6c6b5669dea54a1326a8e1b6cc9a9f50fbb3be8b42cddedb236adcfbd44fb8` and `7zfm-rust-v0.2.0-windows-x86-64.exe` SHA-256 `abe8f8fbfd48840472bc100de4a91813736026bfaf36ef8b1f689aac0308f8bb`, each matching the run artifact `sha256.txt` and the notes, which also state 7zz 26.06, the current 264/69/146/17/32 parity counts, both asset rows and that wine GUI startup is out of scope. G1–G3 (golden-image comparison) are queued as open tasks at the owner's direction; they are not gates, no visual snapshot test is committed to CI, and none of them was started here.

T30–T39 are recorded and landed; T38 wiring landed with remote verification tracked by T40, which is P1 and next per owner directive. T29, T35 and T36 landed; T35 was P1 (released-user-visible bug) and preceded T25–T28. No CI/build consolidation is planned: the build and workflows stay unchanged (T37 is doc-only).

### G1: Golden capture harness (throwaway)

Status: done (captures and provenance in `~/Desktop/screenshots/parity-audit/report.md`; no visual snapshot test in CI). Comparison phase, not a gate; no visual snapshot test is committed to CI. Blocks: G2 (it consumes both baseline sets). Owner-approved after the as-is tasks; do not start before the owner resumes.

Scope: capture the original 7zFM 26.06 under wine in an ephemeral container: install `7z2606-x64.exe` with its digest verified through `gh api`, extract `7zFM.exe` with 7zz, use a wine prefix set to win64/win10 with DPI 96 and `WINEDLLOVERRIDES`, run Xvfb at 1280x800x24, and take `import -window <id>` frames only after `wmctrl` stabilizes, keeping two identical frames as the repeatability check. Capture this build's GUI either through XWayland/distrobox or with egui_kittest `Harness::render()?.save()` at `pixels_per_point` 1.0 and a fixed theme and font. Cover the menu bar, toolbar, status bar, panels, Add dialog, Extract dialog, Options, context menu and progress dialog. Outputs go to `/tmp` and `~/Desktop/screenshots` only: no screenshot or capture script in git, and no package baked into the shared tooling image.

DoD: both baseline sets captured with cited provenance and deterministic settings; the report names the output paths and any capture failures honestly, without claiming a frame where none was produced.

Landing: the reference set was captured from the digest-verified 7z2606-x64.exe under the pinned wine image with Xvfb 1280x800x24, DPI 96 and two MD5-identical frames per surface; the ours set was captured live on `DISPLAY=:0` where XTEST worked and via a throwaway `egui_kittest` harness otherwise. All 49 artifacts live under `~/Desktop/screenshots/parity-audit/` (harness under `/tmp/opencode/parity-audit/`), and `report.md` states the provenance, the version cross-check and the surfaces that could not be captured natively.

### G2: Region comparison and divergence report

Status: done (four-way verdict table in `~/Desktop/screenshots/parity-audit/report.md`; earlier region scores in `~/Desktop/screenshots/golden/report.md` and `~/Desktop/screenshots/golden2/report-list-nav.md`). Blocks: G3 (it turns confirmed divergences into tasks). Follows G1.

Scope: compare the G1 sets per region in a one-shot ImageMagick 7 container using `compare -metric SSIM/AE`, `-crop` and `-fuzz`, writing diff PNGs; establish the noise floor from two captures of the SAME app before reading any cross-app difference. Mask window frames, clock, temporary paths, version text, caret and wine/egui theme artifacts. Produce `score.tsv` and the diff PNGs outside git.

DoD: measured SSIM and AE per region with the noise floor stated, no claim of pixel identity, every divergence listed with an upstream source citation and a severity, and the report ready as input for G3.

Landing: the earlier region scores and diff PNGs stay in `~/Desktop/screenshots/golden/report.md` and `~/Desktop/screenshots/golden2/report-list-nav.md` (SSIM/AE against a same-app noise floor, no pixel-identity claim). T51 re-scored at surface level in `~/Desktop/screenshots/parity-audit/report.md`: its four-way table gives replicated / divergent / extension / missing per surface with capture paths, and it records why the named crops missed the folder tree, the extract strip and the unopened menus. No new image or score file entered git.

### G3: Generate tasks from golden divergences

Status: done (ranked divergences and per-item decisions in `~/Desktop/screenshots/parity-audit/report.md`; tracked in this queue). Blocks: none. Follows G2.

Scope: turn every divergence confirmed by G2 into a task block in docs/tasks.md with its own scope and DoD, or into an explicit cited decision when it is a wine or toolkit artifact rather than a real divergence; nothing is marked fixed without a pin.

DoD: the queue is updated and ready for owner review, `just check` is green when docs change, one commit, and no golden image in git.

Landing: the audit report's ranked list became the per-surface tasks already in this queue — T48 (columns/row metrics), T49 (extract strip removal, done), T50 (tree toggle), T52 (context menu, done), T53 (address row, done), T54 (toolbar, done), T55 (window title), T56 (`..` default) and T61 (componentization) — plus the menu/dialog alignment decisions recorded in docs/gaps.md and docs/decisions.md. The six extensions are tracked in `parity/catalog.toml` instead of becoming upstream rows; no divergence was silently closed.

### G4: cheap shell-parity fixes (menu order, toolbar, status bar)

Status: done (commit 8d58305, `just check` green including `just parity`; see roadmap Done). Priority P1. Severity M.
- Menu order: upstream File, Edit, View, Favorites, **Tools, Help** (`resource.rc:33-150`, Tools :141, Help :150); ours swaps Tools/Help. Swap and pin with kittest.
- Toolbar: upstream has exactly seven bitmap buttons with text below (Add, Extract, Test, Copy, Move, Delete, Info — `App.cpp:144-197`, `resource.rc:170-183`); ours adds Open + New archive and inline labels. Remove the two extra buttons (File menu already exposes those commands), keep upstream seven in order, pin button set/labels/metrics. Keep the i18n captions.
- Status bar: upstream `0 / 3 object(s) selected` plus size/date cells (`resource.rc:192`, `Panel.cpp:578-583,638`); ours lacks totals. Add the derived totals from selected entries with a kittest pin; no fake values.
DoD: upstream citations, kittest pins, `just check` green (incl `just parity`), one commit, docs/tasks/roadmap updated, pushed.

### G5: panel columns parity

Status: done (commit 45d6bb8, `just check` green; see roadmap Done). Priority P1. Severity H.
Upstream default columns: Name, Size, Modified, Created, Comment, Folders, Files (`PanelItems.cpp:270-321`, `Common/PropIDUtils.cpp`). Ours shows three. Implement the derivable ones from `Entry`/`-slt` metadata and core filesystem info; for columns 7zz 26.06 cannot express (Created on all entries, Comment, Folders/Files counts per directory), either derive from real filesystem state where the panel is a real folder or record an explicit cited decision — never fabricate. Keep CTX-COLUMNS visibility (T23) intact.
DoD: per-column decision with citation, unit/kittest pins, `just check` green, one commit, docs/gaps/features/tasks updated, pushed.

### G6: dialog field parity (Add, Extract, Options)

Status: done (commits f1cea6e/ddac045/6be2603, cherry-picked as a10928f/85bbd1f/8a2d701; `just check` green). Priority P1. Severity H.
- Add: upstream `CompressDialog.rc:61-147` has Archive+..., format/level/method/dictionary/word size/solid/threads/memory estimates/split/parameters, separate Options (SFX, shared files, delete after) and Encryption (two password fields, Show Password, method, encrypt names), OK/Cancel/Help. Ours collapses these. Implement the fields expressible by 7zz 26.06 builders with effect or kittest pins; document each unavailable field with a citation (no invented controls).
- Extract: upstream `ExtractDialog.rc:30-59` has Extract to+..., name checkbox/edit, Path mode, Eliminate duplication of root folder, Overwrite mode, Password group with Show Password, Restore file security, OK/Cancel/Help. Reuse the existing overwrite/password/seam implementations; expose them in this dialog; document Windows security as out of scope.
- Options: upstream six tabs (System, 7-Zip, Folders, Editor, Settings, Language — `OptionsDialog.cpp:32-55`, `SystemPage.rc:7-31`, `resource.rc:144`); ours has three. Add the tabs whose settings exist here (7-Zip/Editor) with real controls; record System file-association as a Windows-only decision.
DoD: per-field decision with citation, kittest pins, i18n completeness green, `just check` green, one commit per coherent dialog if needed, docs updated, pushed.

### G7: close the golden capture gaps and re-score

Status: done (deterministic captures and corrected verdicts in `~/Desktop/screenshots/parity-audit/report.md`; no app code changed). Priority P2. Verification only.
Our context-menu capture failed (XTEST right-click unreliable through Xwayland) and the "dual" kittest capture was invalid (`panel_count=2` did not change rendered output); our progress capture predates T36. Produce deterministic captures for those three regions (kittest input injection or a fixed Xwayland click path), re-run the pinned ImageMagick comparison, update ~/Desktop/screenshots/golden/report.md with corrected verdicts, and turn any NEW confirmed divergence into a task block. Do not change app code in this task; no images/scripts in git.
DoD: three regions captured with two identical frames each, score/report updated, `just check` green if docs change, one commit if docs/tasks change, pushed.

Landing: the previously missing regions now have two identical frames each in `~/Desktop/screenshots/parity-audit/` — context menu (`ref-context-a.png`, `ref-context-7zip-a.png`, `ref-context-crc-a.png` vs `ours-kittest-context.png`), address row (`ref-address-dropdown-a.png` vs `ours-main-a.png`) and the dialog/archive surfaces (`ref-add-a.png`, `ref-extract-a.png`, `ref-options-a.png`, `ref-archive-a.png` vs the matching `ours-kittest-*.png`). `report.md` corrects the golden verdicts: the strip and tree were extensions inside named crops, and the earlier "entry-set parity" context claim had no 7-Zip submenu or View/Edit. Native Windows chrome, dynamic Shell verbs and post-removal Extract geometry stay explicitly unverifiable.

Decisions already recorded, NOT reopened by G3: the tree pane stays an owner-approved extension (T4b/T50), the Go/Ancestor address controls were owner-approved extensions when the audit was written but T53 removed them in favor of one upstream-shaped row, and the progress statistics that 7zz 26.06 text output cannot provide stay a documented limitation (T36) — no fake values.

## Done

- H1: update modes (commit 9109a7c)
- H2: argument injection (commit a6c39d5)
- H3: password handling (commit a22bda7)
- H4: GUI never blocks the frame (see roadmap hardening 4 for what landed)
- H5: parser and process robustness (see roadmap hardening 5 for what landed)
- H6: bump simplification (see roadmap hardening 6)
- H7: documentation and guardrails (see roadmap hardening 7)
- H8: architectural proposal, docs/decisions.md (see roadmap hardening 8)
- T1: progress and cancel UI (see roadmap Done for what landed)
- T2: test operation UI (see roadmap Done for what landed)
- T3: shell layout — menu bar, icon toolbar, status bar (see roadmap Done for what landed)
- T4: panel component — dual panels, filesystem browsing (see roadmap Done for what landed)
- T4b: panel tree pane (see roadmap Done for what landed)
- R1: effect-verify the add-dialog switches (see roadmap Done for what landed)
- R2: password prompt for encrypted archives (see roadmap Done for what landed)
- R3: overwrite dialog for extraction (see roadmap Done for what landed)
- R4: archive path safety — every builder emits switches, `--`, archive, paths; 7zz 26.06 effect tests (see roadmap Done)
- O1: pre-commit gate freshness marker (see roadmap Done for what landed)
- T5: virtual folder navigation into archives (see roadmap Done for what landed)
- T6: panel operations — Copy, Move, Delete, Info + dialogs (see roadmap Done for what landed)
- R5: test pyramid cleanup — remove duplicate pins, move pure checks down (see roadmap Done for what landed)
- R7: core modularity — split lib.rs, ExtractOptions, move path helpers (see roadmap Done for what landed)
- R6: move the pure panel/domain model into core, unit-pin it, harden the seams (see roadmap Done for what landed)
- T9: Windows port (see roadmap Done for what landed)
- R8: one op slot + unified retry state (see roadmap Done for what landed)
- R9: encode the anti-recurrence rules in the docs (testing.md guardrails 9-14, architecture.md structural rules, corrected features/roadmap/index; `just check` green)
- T7: archive flows through the panels — Add/Extract with dialogs (see roadmap Done for what landed)
- T8: language switch — EN, pt-BR, es, zh-CN, ru, de, fr (see roadmap Done for what landed)
- T9b: Windows runtime smoke via wine (see roadmap Done for what landed; GUI-start under wine decided out of scope by T9c, CI artifact blocker as T9d)
- T9b: Windows runtime smoke via wine (see roadmap Done for what landed; GUI-start limitation queued as T9c, CI artifact blocker as T9d)
- T18: engine command and switch surface (18 effect-pinned rows, 6 cited intentional differences; see roadmap Done for what landed)
- T20: tools-test invokes each shell test with its declared interpreter (bash for the wine smoke test, sh for the POSIX gate-freshness test; CI run 48151935143 evidence in its task block)
- T21: panel archive flow tests assert platform-shaped paths derived from `PathBuf::join` (CI run 48151935143 Windows mismatch evidence in its task block)
- T10: as-is release (Linux v0.2.0 asset published and smoke-verified in CI and in the 7zfm-rust distrobox; Windows asset deferred to T28)
- T38: two-platform release job and pins landed; both assets published and verified in run 48356226445 (T40)
- T39: directory-navigation parity and hidden-file toggle (one as-is gap fixed, cited extension with unit and kittest pins, seven locale tables complete, no catalog row change; see roadmap Done)
- T23: view modes, toolbar toggles and column visibility (ten `gap → wired` rows with tagged kittest pins; see roadmap Done)
- T24: keyboard navigation and selection bindings (seven rows wired/effect-pinned with tagged kittest and core pins; four unbindable keys stay decided gaps; see roadmap Done)
- T35: Test-operation parity (panel selection/multi/focused/mounted-entry targets, upstream `IDS_SELECT_FILES` error and `IDS_PROGRESS_TESTING` title, no context-menu entry; `S-SELECT-FILES` wired, 236→237 applicable denominator; see roadmap Done)
- T36: Progress dialog parity (derived file/error counts and status line, upstream-exact cancel confirmation in all seven locales, cited non-derivable fields and Pause/Background decision; `S-PROGRESS-ASK-CANCEL` wired, 237→238 applicable denominator; see roadmap Done)
- T30: dialog resizability parity (22 egui windows matched to upstream `.rc` styles, corner-drag kittest pin per window, no catalog rows moved; see roadmap Done)
- T32: navigation-port review (address bar, bookmarks, Tab/Alt focus and history deletion wired with tagged kittest pins; virtual folders and nested archives effect-pinned at the core layer; ten `NAV-*` rows added; see roadmap Done)
- T42: desktop integration (distrobox app entry) — reproducible host-side script and fake-command shell test; see roadmap Done
- G4: golden shell parity — menu order, exactly seven upstream toolbar buttons and the four-part status bar (commit 8d58305; `just check` green; see roadmap Done)
- G5: seven upstream panel columns with derived values and cited empty cells (commit 45d6bb8; see roadmap Done)
- G8: resize and layout-reflow parity — the panel list, Name column, address bar, status-bar cells, dual-panel split and every upstream-stretched dialog field now reflow with the window size, per `FM.cpp:1183-1229`, `Panel.cpp:607-653`, `ComboDialog.cpp:42-57`, `CopyDialog.cpp:38-53` and the dialog `.rc` field widths; 14 red-then-green kittest pins at two sizes per surface; see roadmap Done
- G6: Add/Extract/Options field parity with cited Windows-only absences (commits a10928f, 85bbd1f, 8a2d701; see roadmap Done)
- T52: feasible context-menu entries — View/Edit/Open Outside, 7-Zip add submenu, native Split/Combine and upstream accelerators (commit dd15f27; see roadmap Done)
- T40: two-asset release verified remotely — all five jobs green in run 48356226445, both assets and SHA-256 digests verified against the run artifacts and notes, Linux asset rebuilt from the dispatch commit (new digest) and recorded; G1–G3 golden-image comparison was completed later by T51 (see the audit report)
- G1: golden capture harness — digest-verified reference under pinned wine/Xvfb and kittest ours frames, two MD5-identical captures per surface, 49 artifacts under `~/Desktop/screenshots/parity-audit/` with provenance in its `report.md`
- G2: region comparison and divergence report — four-way surface verdict table in the T51 audit report, earlier measured SSIM/AE scores and noise floor in `~/Desktop/screenshots/golden/report.md` and `~/Desktop/screenshots/golden2/report-list-nav.md`, no pixel-identity claim
- G3: tasks generated from divergences — ranked fixes in the T51 report became T48-T56/T61 with their own scope and DoD, plus cited decisions in gaps.md/decisions.md; no divergence silently closed
- G7: golden capture gaps closed — context, address and dialog/archive regions captured with two identical frames each under `~/Desktop/screenshots/parity-audit/`, golden verdicts corrected in `report.md`, native-chrome/dynamic-verb limits recorded
- T51: parity re-audit against the running original — four-way verdict table, ranked divergences and extension inventory in `~/Desktop/screenshots/parity-audit/report.md` (49 captures); six `[[extensions]]` entries tracked outside the denominator, validator/generator tests red→green, counts unchanged (269/154/74/16/25), generated checklist and `just check` green

### T45: Revert the Win32-classic palette; follow the system theme

Status: done (theme.rs rebuilt as a THEME REGISTRY — `ThemeId { System, Classic }` with `Command::SetTheme`; System is the default and Classic keeps the T43 palette as a selectable module; T44 ui_kit untouched; see the landing note). Blocks: none. Was after the golden-capture agent (G7).

Landing note (rewritten for the owner's scope adjustments: keep the ui_kit structure 100% intact and design theme.rs as a registry so adding/switching themes later is trivial): `theme.rs` now exposes `pub enum ThemeId { System, Classic }` with `pub const ALL`, `pub fn theme_preference(self)`, `pub fn bevels(self)` and `pub fn apply(ctx, id)` — one registry entry per theme, each theme's styling in its own fn (`classic_light_style` for Classic; System resets egui's Light style to the default light visuals, an explicit `Visuals::light()` because `Style::default()` carries dark visuals in egui 0.38). `apply` runs the T43 doctrine (once per theme change, never per frame) through the preserved `App.theme: ThemeId` + `theme_rendered` fields, sets the `ThemePreference` (System for `ThemeId::System`, Light for Classic) and stores the bevel mode as per-context data: `theme::bevel_frame`/`bevel_button` survive as painter helpers but read that flag, so the DEFAULT path paints no bevels and no palette while `ui_kit.rs` is byte-identical to T44 (its `toolbar_button` still calls `crate::theme::bevel_frame`; with the flag off it is a no-op). `Command::SetTheme { id: ThemeId }` dispatches through the registry exactly like `SetLocale`; no picker UI is offered yet (the seam is the deliverable; a future picker needs one i18n key per theme and one menu entry). Tests, all red before the implementation existed: `the_default_theme_is_the_system_following_registry_entry` (default is System; preference and both Light/Dark visual sets equal a reference `Context::default()`), `switching_to_the_classic_theme_applies_the_win32_classic_palette` (the repinned T43 palette assertions), `the_classic_theme_paints_bevel_seams_and_system_does_not` (`Shape::LineSegment` inspection via `Context::run_ui`: seams under Classic, none under System), `switching_back_to_system_restores_the_default_visuals` (dispatches `Command::SetTheme { System }` after Classic; default visuals and System preference return) and `every_registered_theme_applies_its_own_preference_and_bevels` (the structural registry pin: `ThemeId::ALL` covers every variant and each applies its own preference and bevel mode; adding a theme is one module fn + one variant + one `ALL` entry, with `apply_style`'s `match` making a missing arm a compile error). The old `light_theme_renders_the_win32_classic_palette`, `dark_theme_keeps_the_default_dark_visuals` and default-path bevel pins were replaced by these; no assertion weakened. All 286 UI tests green, `just check` green (incl `just parity`), no catalog row change.

Owner decision (2026-12-09): consistency with the original 7zFM is about STRUCTURE and LAYOUT, not colors — the Win32-classic palette/bevel theme (T43) did not convince. Revert the classic override and make the app follow the system theme automatically (egui `Theme::Preference`: system light -> light, system dark -> dark), which is the automatic behavior the owner asked for.

Scope: remove the classic palette/bevel override from theme.rs (keep the T43 red/green lesson: apply the style once per theme change, not per frame); remove the now-unused bevel helpers and their call sites; keep every functional change from T29-T39 and the T44 ui_kit intact; update kittest pins that asserted the classic palette. DoD: default render matches egui's system-following light/dark, all tests green without classic-palette assertions, no leftover bevel code, `just check` green (incl `just parity`), one commit, docs/features.md + roadmap.md + tasks.md updated, pushed.

### T46: Ten UI prototypes for the owner to choose the final look

Status: done (all 22 PNGs captured and byte-verified; the owner approved them and T57 implements the chosen themes). Blocks: none. Priority P1.

Produce ~10 rendered PROTOTYPE screenshots of the main window (with a real listing open) in `~/Desktop/screenshots/prototypes/`, numbered and named, all supporting dark mode (system-following), using kittest offscreen rendering — no commits of images. Variants to cover (all sharing the same layout/component structure from T44, differing only in style):
1. egui default light (current default)
2. egui default dark
3. 7zFM-inspired light: upstream `#C0C0C0` face with bevels via painter strokes, navy accents (closest to original)
4. Same as 3 with dark mode variant
5. Flat/minimal light: white background, thin gray separators, no bevels
6. Flat/minimal dark variant
7. Compact density: smaller paddings/rows (light + dark pair counts as one variant)
8. Comfortable density: larger paddings/rows
9. Accent color variant: system-following light/dark with a single accent color for selection/toolbar (owner picks later)
10. Segoe-UI-style typography variant (metric-compatible open font)
DoD: **ten THEMES rendered in BOTH light and dark mode — 20 numbered PNGs** (pairs named so the theme and mode are obvious) from the real app harness (no mockups), each annotated with its variant name in the report; **every prototype must show the menu bar AND at least one OPEN dropdown/popup menu** (owner asked to evaluate menus open); the prototypes must also show the intended **border treatment on every surface group** (navigation items, tree rows and indent guides, buttons, fields, containers, status cells, popups) and **shadows where the theme implies elevation** (popups, dialogs, toolbar/panels only for elevated themes), even for features the current ui_kit does not support yet — the report must list which are renderable today and which need a follow-up task; a summary table organised per theme with its light/dark file pair plus border/shadow treatment; no repo image commits; `just check` green if any scaffolding lands (prefer a throwaway /tmp example); report with paths.

