# Feature inventory (as-is)

What 7zFM-rust replicates: the add-to-archive dialog (captured as the switch map below) and the upstream 7-Zip FileManager (7zFM). Nothing here is invented: every dialog and switch below is derived from the upstream source and `7zz --help`. Derived is not the same as verified: the verification status of each area is stated where it is claimed.

## Sources

- https://github.com/ip7z/7zip: the real 7zFM, `CPP/7zip/UI/FileManager` holds the panels, dialogs and operations of the Windows file manager. Read the source of the behavior being replicated, never guess it
- switch semantics: `7zz --help` (the binary in the tooling image) and the documentation at https://7-zip.org/

The clones are working copies, throwaway: clone into /tmp as the read base during development, never commit them or transcribe their state:

```
git clone --depth 1 https://github.com/ip7z/7zip /tmp/7zip
```

## Add-to-archive dialog

One dialog, one command. The switch map below reflects the four upstream 7zFM update modes (verified against 7zz 26.06 by integration tests in `crates/sevenz-fm-core/tests/update_modes.rs`; switches derived from `CPP/7zip/UI/Common/UpdateAction.cpp` in ip7z/7zip, action order `p q r x y z w`).

| UI control | Values | 7zz switches |
|---|---|---|
| source files/folders | add files, add folder, remove selected | positional paths after the archive |
| archive path | browse, default basename | positional archive path |
| archive format | 7z, zip | `-t<fmt>` |
| compression level | Store, Fastest, Fast, Normal, Maximum, Ultra | `-mx0 -mx1 -mx3 -mx5 -mx7 -mx9` |
| compression method | 7z format only: LZMA2, LZMA | `-m0=<method>` |
| dictionary size | 7z + LZMA/LZMA2, MB values | `-md=<n>m` |
| CPU threads | number | `-mmt=<n>` |
| update mode | Add and replace files (default), Update and add files, Freshen existing files, Synchronize files | (none), `-up1q1r2x1y2z1w2`, `-up1q1r0x1y2z1w2`, `-up1q0r2x1y2z1w2` |
| password | entry plus repeat, match enforced | `-p<password>` |
| encrypt filenames | checkbox, with password | `-mhe` |
| solid block | checkbox, 7z only | `-ms=on` |
| split volumes | KB/MB/GB presets or raw `100m`/`5g` input | `-v<size>` |

Verification status of the switch map: the four update modes are effect-tested against real 7zz (archive contents and stray-file checks, `crates/sevenz-fm-core/tests/update_modes.rs`); the password and `encrypt filenames` behavior is effect-tested (`crates/sevenz-fm-core/tests/password_handling.rs`, `crates/sevenz-fm-core/tests/add.rs`); the command construction itself is path-safe (`crates/sevenz-fm-core/tests/path_safety.rs`). The remaining switches (format, level, method, dictionary, threads, solid, split) are implemented and pinned by argv-equality unit tests in the core crate only: no integration test asserts their archive effect, so they are not verified in the effect sense.

Plus, implemented and pinned at the UI layer (`crates/sevenz-fm/tests/ui.rs`): options summary before start, validation (archive path, files, password match), async add with status and error banner, progress dialog streaming 7zz output line by line with a cancel button that kills the process (extract, add and test operations), and a toolbar Test action that runs `7zz t` on the open archive through the same dialog (success reports "tested OK", runner errors land in the banner; wrong-password cases surface the recorded "password required" runner error, the prompt itself is task R2). The test effect itself (success/failure on real 7zz) is pinned in the core crate, not duplicated here. Planned, not implemented (roadmap.md): TR/EN language switch.

Selection and extraction model (validated in this repo: drag, drop zone, destination and dispatch pinned in `crates/sevenz-fm/tests/ui.rs`; extraction effect pinned in `crates/sevenz-fm-core/tests/path_safety.rs`): rows are selectable and draggable inside the window, a drop zone plus a destination field (with a native folder picker) receives the drag, and dropping there extracts the selection with `7zz x`. The internal drag works on every backend, including native Wayland, because it never leaves the window.

Opening an archive has three paths, one per backend capability: a command line argument, an Open button with a native file picker, and dropping the archive file into the window. The picker works everywhere. File drop-in depends on the windowing backend: the winit line eframe currently pins does not deliver drops on native Wayland (X11 and XWayland work). The fix is merged upstream in the next winit release, so drop-in arrives on Wayland when egui adopts it, and the weekly dependency bump surfaces that moment. Until then the Open button is the Wayland-safe path.

## File manager (from upstream 7zFM)

The Windows application surface, for the browsing side:

- dual panels (F9 toggle) each with tree plus list view
- panels browse the filesystem and open archives as folders (virtual folder navigation)
- toolbar operations: Add, Extract, Test, Copy, Move, Delete, Info
- dialogs: Copy, Overwrite, Password, Split, Link, Edit, Messages
- sort, select and key bindings per panel
- settings pages: system, folders, edit, language, menu, view
