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

Owner direction: continue to the as-is release with the original project's features (usability, layout, icons included), on the current CLI backend (decision docs/decisions.md Option A; the proposal stays open for later revisiting, FFI is out of scope for these tasks).

Every file-manager task MUST read the upstream source first (clone into /tmp as the read base, never commit it), cite the upstream files in the commit body, and follow the AGENTS.md guardrails (real-7zz effect verification for any 7zz switch; `--` + `-spd` for every archive/user path; no blocking call in render; no secrets in output; 7zz claims name 26.06).

### T1: progress and cancel UI

Status: open. Blocks: T2 (reuses the dialog).

Wire the existing core streaming runner (`sevenz_stream`: line/cancel/finish) through the command registry into a progress dialog: extract/add/test operations stream 7zz output line by line into a modal (last N lines, non-blocking via the existing worker/channel/repaint architecture from hardening 4), a Cancel button kills the process (core `cancel`), finish/error land in status/error as today. Read upstream progress wording in `CPP/7zip/UI/FileManager` (e.g. App.cpp / Panel messages) for the dialog's shape.

DoD: kittest tests pin dispatch of an operation showing the progress state, streamed lines rendered, cancel path kills and reports, finish and error paths; the op-runner seam drives it without real timing races; `just check` green, one commit, roadmap+tasks updated, pushed.

### T2: test operation UI

Status: open. Blocks: none.

`7zz t` behind a toolbar action using the progress dialog (T1); result ("OK" / errors) surfaced. DoD: kittest pins dispatch + progress reuse; real-7zz integration coverage for test success/failure already exists in core — do not duplicate, assert effects at the UI layer through the seams only; `just check` green, one commit, docs updated, pushed.

### T3: shell layout — menu bar, toolbar with icons, status bar

Status: open. Blocks: T4 (panels mount into the shell).

Replicate the 7zFM shell: menu bar (File/Edit/View/Favorites/Tools/Help per upstream resource), toolbar with icon buttons (upstream toolbar actions and bitmaps in `CPP/7zip/UI/FileManager/resource` — embed adapted icons, cite the source files), status bar (current path, item counts, op status). Keyboard shortcuts per upstream (F2 rename, F5 copy, F6 move, F7 mkdir, F8 delete, F9 panels, Enter/Backspace navigation) — implement the bindings that have an action yet, no dead keys. Every button maps to a registry Command.

DoD: kittest pins menu/toolbar rendering, icon presence, each implemented action dispatches its command, F-key bindings dispatch; no blocking calls; `just check` green, one commit, docs updated, pushed.

### T4: panel component — dual panels, filesystem browsing

Status: open. Blocks: T5, T6.

The panel: tree + list view, browses the real filesystem (Path/Dir listing), F9 toggles dual/single panel, selection (single, range, invert, select-all per upstream), sort by name/size/date (upstream sort modes), address bar per panel, panel focus. Non-blocking (listing a big directory never runs in render — extend the worker architecture; the filesystem read is a worker like the 7zz listing). Read upstream `Panel.cpp`/`Panel.h` and `App.cpp` for behavior.

DoD: kittest pins dual/single toggle, navigation into/out of directories, selection modes, sort orders, focus; directory listing is async with pending state and reject policy; `just check` green, one commit, docs updated, pushed.

### T5: virtual folder navigation into archives

Status: open. Blocks: T6.

Panels open archives as folders (Enter on an archive mounts it; Backspace leaves): entries listed as virtual contents, navigation into subfolders inside the archive, nested archives per upstream behavior (read `Panel`/`FolderInterface` upstream code for what really happens before coding). Reuses the core listing runner; only what 7zz `l` can express — no invented capabilities.

DoD: real-7zz-backed tests (through the seams) pin: archive mounts and lists, subfolder navigation, leaving the virtual folder restores the real folder, nested archive behavior matches upstream (cite files); `just check` green, one commit, docs updated, pushed.

### T6: panel operations — Copy, Move, Delete, Info + dialogs

Status: open. Blocks: T7.

File-to-file Copy/Move (within/between panels), Delete (to nothing, matching upstream), Info (properties dialog), each with its upstream dialog shape (Copy, Overwrite, Messages) — no password dialog (out of scope, recorded). Operations run as workers with progress (T1) where long. Upstream: `CPP/7zip/UI/FileManager/Panel*Copy.cpp`, `App.cpp`, dialog sources.

DoD: kittest + seam-driven tests pin each operation's effect on panel state and filesystem (temp dirs), overwrite path shows the dialog decision, errors land in Messages-style surface; no blocking; `just check` green, one commit, docs updated, pushed.

### T7: archive flows through the panels — Add/Extract with dialogs

Status: open. Blocks: none.

Selecting files in a panel + Add opens the existing add dialog pre-filled; Extract opens an extract dialog shaped on upstream (destination, selected items, paths option), running through the progress dialog. Reuses existing core runners (they already carry the path-safety and password behavior).

DoD: kittest pins pre-fill, dispatch, async run through the seams, cancel and error paths; `just check` green, one commit, docs updated, pushed.

### T8: language switch TR/EN

Status: open. Blocks: none.

Dialog and shell strings only (upstream 7zFM is TR/EN dual-language; read upstream resource strings). A settings entry switches the active language at runtime; all user-visible strings go through one string table.

DoD: kittest pins default EN, switch to TR, a representative string pair per surface; no hardcoded user-visible strings left in render code; `just check` green, one commit, docs updated, pushed.

### T9: Windows port

Status: open. Blocks: none.

eframe runs on Windows: packaging (GitHub Actions windows runner producing the asset alongside linux), path checks (path separators, `--`/`-spd` unchanged), CI matrix. 7zz on Windows is 7z.exe/7zz.exe — resolve the binary portably (PATH first, documented fallback), no behavior change on Linux.

DoD: CI builds a Windows asset; tests that assert path behavior pass cross-platform (or are gated with explicit reasoning); release workflow produces both assets; `just check` green, one commit, docs updated, pushed.

### T10: as-is release

Status: open. Blocks: all above.

Final pass: features.md verified against what actually ships (status labels honest), README screenshots/feature list current, version bump, dispatch the on-demand release workflow, verify the published asset and notes.

DoD: release tag published with verified assets (linux + windows if T9 landed), notes accurate, docs truthful; `just check` green, one commit (docs/version), pushed.

## Done

- H1: update modes (commit 9109a7c)
- H2: argument injection (commit a6c39d5)
- H3: password handling (commit a22bda7)
- H4: GUI never blocks the frame (see roadmap hardening 4 for what landed)
- H5: parser and process robustness (see roadmap hardening 5 for what landed)
- H6: bump simplification (see roadmap hardening 6)
- H7: documentation and guardrails (see roadmap hardening 7)
- H8: architectural proposal, docs/decisions.md (see roadmap hardening 8)
