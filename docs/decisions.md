# Architectural decision: CLI vs library vs hybrid (proposal)

Today all archive work goes through the 7zz CLI: spawned processes, `l -slt` text parsing, argv paths guarded by `-spd`/`--` (architecture.md). The planned File Manager surface — virtual folders, dual panels, per-item operations, fine-grained progress, efficient metadata access — may stress that shape. This document compares three options so the owner can decide. Not decided here.

## Option A: stay CLI-only

Benefits:

- simplest: the current architecture, one spawn layer, one parser, full process isolation per operation
- portable: the single 7zz binary behaves the same everywhere it ships
- no FFI surface, no new licensing obligations beyond the binary

Limitations:

- parsing ceiling: `-slt` is a line format; 7zz 26.06 renders newline characters in entry names as `_` (H5 finding, architecture.md), so such names are unrecoverable through listing
- per-item operations: extracting or updating one item means either re-listing or one 7zz invocation per item
- progress: line streaming exists in the core runner but is coarse — bytes/percent are not exposed per item
- process overhead: each navigation step in a virtual folder would spawn a full 7zz process
- interactive prompts: with null stdin, 7zz password and overwrite prompts cannot be answered; the password must travel via argv, visible to `ps` for the child's lifetime (H3 finding, architecture.md)

Risks:

- the File Manager surface ships with visible latency and degraded names, or never ships
- the argv password exposure stays a permanent, documented limitation

## Option B: 7z.so / 7z.dll library FFI (or linking the C++ code)

Upstream facts (read from ip7z/7zip): per DOC/License.txt the sources are GNU LGPL, with the unRAR restriction on `CPP/7zip/Compress/Rar*` (cannot be used to re-create the RAR compression algorithm) and a few BSD files. DOC/readme.txt: "7-Zip consists of COM modules (DLL files)" but "doesn't use standard COM interfaces"; the documented consumer example is `CPP/7zip/UI/Client7z/Client7z.cpp`, which loads the library, resolves the exported `CreateObject` function and drives `IInArchive`. The build bundles (DOC/readme.txt, CPP/7zip/Bundles/) produce Windows DLLs — `Format7zF` builds 7z.dll with all formats — and the `Alone2` bundle builds the 7zz console binary; no Linux `.so` artifact is produced or shipped by the upstream build. The interfaces are C++ (COM-style), not a stable C API.

Benefits:

- direct archive API: metadata enumeration, per-item extract/update, codec control
- fine-grained progress via callbacks instead of stdout line scraping
- passwords could travel in memory instead of argv

Limitations:

- no stable C API: binding means either C++ wrapper shims or dynamically driving the COM-style interfaces through the DLL entry point
- on Linux we would have to build and maintain the library ourselves (the upstream build produces 7zz, not a `.so`); on Windows, 7z.dll is the natural artifact
- LGPL plus the unRAR restriction applies to linked distribution of the library code

Risks:

- FFI safety: unsafe across the boundary, C++ object lifetimes, error handling (HRESULT), threading — every call is a potential crash site
- security surface inversion: archive parsing happens in-process, so a malformed archive can crash or hang the GUI instead of a disposable child process
- maintenance against upstream churn: the interfaces move with 7-Zip releases; every bump is a re-bind
- the 7zz contract in architecture.md would be abandoned wholesale, including its tested path-safety story

## Option C: hybrid — CLI for bulk ops, library for navigation/metadata

CLI keeps add/extract/test: process isolation, the existing tested path safety (`-spd`/`--`), the existing runner. The library serves File Manager browsing: fast listing, per-item access, no process spawn per navigation step.

Migration sketch:

- introduce a narrow `ArchiveStore` seam behind the current core API (listing first), CLI implementation behind it
- implement the library backend behind the seam and behind a flag, CLI stays the default
- only File Manager features flip to the library backend; no big-bang switch

Benefits:

- browsing gets library speed without giving up isolation for destructive operations
- incremental: each step is shippable and reversible behind the flag

Limitations:

- two backends to keep behaviorally consistent: the same archive parsed by two code paths can disagree — a real consistency risk (mangled names, sort order, folder detection)
- double dependency and licensing surface (the CLI binary plus the built library)
- the FFI safety and maintenance burden of Option B, for the library half

Risks:

- drift between backends surfaces as UI bugs that reproduce only under the flag
- the seam grows into a second, parallel archive layer if not kept narrow

## Decision needed

1. Pure A now — accept the documented limits (mangled newline names, argv password exposure, per-op process overhead) and build the File Manager on the CLI as-is?
2. B wholesale — replace the 7zz contract with in-process library access, taking on FFI safety, LGPL/unRAR distribution terms and losing process isolation?
3. C with the `ArchiveStore` seam — hybrid, library for browsing only, CLI for bulk operations, landed incrementally behind a flag?

What each implies for roadmap order: A means the file manager surface (roadmap planned 5) proceeds directly on the current runner; B means the 7zz contract is reopened and the hardening guarantees re-earned before any new surface; C means a seam task lands first, then the file manager surface builds on the library backend while progress and cancel UI (planned 1) stays CLI-based.

## Decision (owner, 2026-12-08)

Option A: proceed on the CLI backend for the as-is feature wave (all 7zFM features, usability, layout, icons). The limits documented above are accepted for this wave; the B/C analysis stays valid if per-item features later demand it.

## T11 revisit: tree pane extension

Upstream 26.06 has no tree pane: `CPP/7zip/UI/FileManager` contains no `TreeView.cpp` or `PanelTree.cpp`, and no tree widget is referenced by `resource.rc` or `App.cpp`. Decision for the as-is release: **keep** the extension. Removing it would be a behavior change inside an audit task and would reduce the available navigation surfaces; strict parity would require a separate, owner-approved task. The extension remains labeled as such in features.md and is excluded from the parity denominator as an extension rather than an upstream item.

## T11 revisit: dual browsing model (F2)

Upstream's panel opens an archive inside the panel (`CPP/7zip/UI/FileManager/PanelItemOpen.cpp::OpenItem`, `PanelFolderChange.cpp::OpenFolder`), so there is one browsing surface per panel. Here `App` still carries a legacy archive view beside the panels; T7 routes panel Add/Extract through the same pipeline but Test still runs on the legacy view. Decision for the as-is release: **keep the archive view as the archive-work surface** and panels as the filesystem/in-panel archive surface; defer unification (including the mechanical `ArchiveView` extraction) to a post-release task with its own DoD. This avoids a product change during T10 while keeping the deviation visible in parity.md and gaps.md.

## T15: default panel count

Owner decision (2026-12-08): **match upstream with one panel on startup**, recorded as an intentional match, not a deviation. Upstream `CPP/7zip/UI/FileManager/FM.cpp:129` sets `kNumDefaultPanels = 1`; `FM.cpp:315-326` applies it when no saved window info exists and clamps an invalid saved count. This build had started two panels since T4. `App::empty` now starts one; F9 still toggles to two and back via `Command::TogglePanels` (upstream `PanelKey.cpp:78` and `App.cpp::SwitchOnOffOnePanel`, menu item `resource.rc:109`). The kittest pin is `fresh_app_starts_with_one_panel_parity_cfg_panel_default`; catalog row `CFG-PANEL-DEFAULT` moved from `gap` to `wired` with this decision cited.
## T17: Options pages and the Messages trigger

Decision (2026-12-08): offer the upstream Folders, Settings and Language child pages in Options and record the remaining pages as decided gaps. Upstream puts System, Menu, Folders, Edit, Settings and Language in one property sheet (`CPP/7zip/UI/FileManager/OptionsDialog.cpp:44-52`), but System and Menu only read and write Windows registry/shell state (`SystemPage.cpp:156-224`, `MenuPage.cpp:132-183`) and Edit configures external executables (`EditPage2.rc:3-13`). On Linux those pages would be dead, so they are absent with citations in docs/gaps.md. Folders, Settings and Language have expressible effects here: the working folder feeds nested-mount temp paths (`FoldersPage.cpp:63-85`), view toggles change panel rendering (`SettingsPage.cpp:130-141`) and the Language page switches the session's compiled tables. Upstream's external `Lang/*.txt` files (`LangPage.cpp:82-119`) stay a documented deviation; Tools > Language remains a distinct session switch.

Upstream opens the numbered Messages dialog from the drag-and-drop COM message collection (`PanelDrag.cpp:1786-1790`). This build opens the same dialog from Tools over the error text collected from real operations; the trigger is an extension, the caption, Close button and `Message` column are upstream's (`MessagesDialog.rc:7-13`, `MessagesDialog.cpp:17-24,40-52`), and no message content is invented.

## T9c decision: GUI startup under wine (2026-12-08)

Decision: GUI startup and rendering under wine are **out of scope** for the as-is release. The Windows acceptance floor is the headless `--smoke`, not a GUI frame.

Evidence: T9b's pinned wine 11.0 container (image digest in `tools/wine-smoke.sh`) ran the shipped `.exe` against the official 7z.exe from the Containerfile-pinned 26.06 release and printed `smoke ok: add, list, extract, test` with exit 0. Launching that binary under Xvfb, both without and with a throwaway lavapipe Vulkan ICD plus `LIBGL_ALWAYS_SOFTWARE=1`, panics before any egui/wgpu frame: winit's window creation (`window.rs:1194`) asserts `RegisterDragDrop(...) == S_OK` and wine returns `E_NOINTERFACE` (0x80004002). `xwininfo` shows only 1x1 and 116x27 helper windows, never the 900x600 viewport.

Reason: wine's drag-and-drop/OLE surface fails winit's window setup; this is not a measured failure of this build's render path, and software rendering does not change it. It is a third-party platform gap, so no build-time change or app behavior workaround is added for it. The headless smoke stays the Windows gate, GUI behavior is pinned by the headless UI suite and exercised in native sessions, and a headless pass is never claimed as GUI parity.

## GUI toolkit decision (2026-12-10)

Decision: stay with egui/eframe 0.38, no migration. Eight of the ten T63-T72 divergences were our own implementation, not toolkit limits; the residue (shell icons, comctl32 header semantics, Win32 menus and OLE drag-out) is not supplied by iced, Slint, fltk-rs, GTK4, gpui, Tauri or Xilem, which custom-draw widgets and would replace the egui_kittest harness. The winit 0.30 Wayland DnD gap is shared by every winit-based alternative; a native-Windows spike would need owner approval for new deps and a second UI target.
