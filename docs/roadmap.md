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
- hardening 5: parser and process robustness — `parse_slt` parses line-by-line (LF and CRLF, empty input, empty dirs, missing metadata, truncated output), fixture carries a newline name (7zz 26.06 lists it with `_` in place of the newline) and Unicode names, `-sccUTF-8`/`-scsUTF-8` evaluated and not adopted (no observable change under C.UTF-8), and the runner maps 7zz prompt failures to explicit "password required" and "destination file already exists" errors
- hardening 6: bump simplification — `tools/bump.py` is a Cargo.lock-only flow (`cargo update` → `just check` in-job → one commit → PR, never merges), the bump workflow runs the script so any failure fails the job, and the merge step merges the PR the script created
- hardening 7: documentation and guardrails — docs reconciled with the code as it is (test status stated per claim, stale planned/verified wording fixed, CI actions pinned by commit SHA), the eight guardrails recorded as one-liners in AGENTS.md with full statements and enforcement pointers in docs/testing.md
- hardening 8: architectural proposal — docs/decisions.md compares CLI-only, library FFI and hybrid backends for the planned File Manager surface (upstream facts read from ip7z/7zip); proposal only, no decision recorded, nothing implemented
- progress and cancel UI — extract/add stream 7zz output line by line (core `sevenz_stream` through the op-runner seam) into a Progress dialog (operation description, last 10 output lines, Cancel button shaped on upstream `ProgressDialog2`); cancel kills and reaps the 7zz child, finish/error land in status/error as before, one slot per op kind unchanged
- test operation UI — a toolbar Test action on the open archive dispatches `RequestTest` and runs `7zz t` through the op pipeline: streaming progress dialog, cancel, "tested OK" status or the 7zz error in the banner; no archive open or a running test is rejected visibly (real-7zz effect coverage stays in the core crate's `tests/test.rs`)
- shell layout — menu bar shaped on the upstream 7zFM menu resource (File: Open archive…, New archive, Test archive; Edit: Select All, Invert Selection; the remaining upstream menus are omitted until one of their commands exists), icon toolbar following the upstream archive toolbar order Add/Extract/Test plus Open (icons converted from the upstream 24x24 bitmaps, embedded RGBA), status bar with the focused panel or archive path, selection count ("{n} object(s) selected", upstream string) and operation status; panel accelerators F9/Enter/Backspace/Ctrl+A land with T4, the file-operation F-keys (F2, F5, F6, F7, Del) stay unbound until T6, pinned by test
- add-dialog switches effect-verified — every switch in the add dialog (format, level, method, dictionary, threads, solid, split) is pinned by real-7zz 26.06 integration tests in `crates/sevenz-fm-core/tests/add_switches.rs` asserting archive effects: real format and signature bytes, level size ordering with Store entries uncompressed, Method metadata for method and dictionary, single solid block, numbered split parts that rejoin on extract; zip interactions pinned as 7zz behaves (`-mhe`/`-ms=on` with `-tzip` fail with E_INVALIDARG, `-m0=lzma` accepted); threads accepted with no observable effect, labeled so in features.md
- panels — dual filesystem browser (default dual, F9 toggles single/dual per upstream `resource.rc` `IDM_VIEW_TWO_PANELS` and `App.cpp` `SwitchOnOffOnePanel`): each panel has an address bar and a list view backed by an async filesystem lister worker (pending state with the path, one listing per panel, a second navigation rejected visibly); click, ctrl+click and shift range selection plus select-all and invert (upstream `PanelSelect.cpp`), sort by name/size/modified with the parent row first and directories before files (upstream `PanelSort.cpp`), Enter/Backspace/`..` navigation (upstream `PanelKey.cpp`, `Panel.cpp`), and focus drives the status-bar path and selection count
- panel tree pane — each panel gains an always-visible folder tree at the left of its list (a deliberate extension: upstream 7zFM 26.06 has no tree pane, so there is no upstream layout to copy): it renders the current path's ancestor chain, marks the current folder, requests a node's folder children only on expand through the per-panel filesystem worker (per-node pending state, async, no render blocking), caches them across collapse, follows Enter/Backspace/`..`/address-bar navigation by revealing the new path, and dispatches `NavigatePanel` on click so the per-panel listing reject policy applies unchanged
- pre-commit gate freshness marker — a green `just check` records a digest of the staged index plus the working tree (untracked non-ignored contents included) inside the git directory, where it cannot be committed; the hook skips the gate only when the commit's exact tree matches, and still runs it on a first commit, any tracked or untracked change, or a missing or garbled marker, always refusing the commit when the gate fails
- password prompt — opening, extracting and testing an encrypted archive surface the upstream-shaped "Enter password" dialog (masked field, Show password, OK/Cancel) when 7zz reports a password error, retry the same operation with `-p<password>`, re-prompt with the 7zz "Wrong password?" message on a wrong entry, and abort cleanly on Cancel; the accepted password is remembered per archive in memory, the field is cleared on dispatch and never reaches status, error or `Debug` output; effects pinned against real 7zz 26.06 (`crates/sevenz-fm-core/tests/password_prompt.rs`) and through the GUI seams (`crates/sevenz-fm/tests/ui.rs`)

## Hardening pass (blocking, before the planned items below)

1-8 done (see Done): the pass is complete; hardening 8 wrote the architectural proposal (docs/decisions.md), and the owner decided Option A (CLI backend) for the as-is wave, so the file manager surface below proceeds on the current runner. Known limitation, one line: 7zz interactive prompts (password on open, overwrite confirm) cannot be answered without a TTY, so the runner surfaces them as explicit errors instead of hanging; the password prompt answers the first through a retry with `-p` (R2), and the overwrite dialog is queued as task R3 in docs/tasks.md.

## Planned (in order, after hardening)

1. language switch — EN (default) plus pt-BR, es, zh-CN, ru, de, fr (dialog and shell strings; see tasks.md T8)
2. Windows port — eframe already runs there, mostly packaging and path checks
3. file manager surface — virtual folder navigation into archives, copy/move/delete, dialogs and settings; the panel browser (dual panels, filesystem browsing, selection, sort and navigation) landed with T4, the rest is the biggest remaining piece because the dialogs must be solid first

## Out of scope

No archive logic in Rust: the 7zz contract (architecture.md) is fixed. No features beyond the as-is inventory in features.md.
