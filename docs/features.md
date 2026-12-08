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

Verification status of the switch map (all effect claims tested against real 7zz 26.06 in `crates/sevenz-fm-core/tests/`, the suites named below): the four update modes are effect-tested (archive contents and stray-file checks, `update_modes.rs`); password and `encrypt filenames` are effect-tested (`password_handling.rs`, `add.rs`); command construction is path-safe (`path_safety.rs`); and every remaining switch is effect-tested in `add_switches.rs`:

- format: `l -slt` reports `Type = 7z`/`Type = zip` and the signature bytes (`37 7a bc af 27 1c` / `50 4b 03 04`) are asserted
- level: strict size ordering on a compressible fixture (store > fastest, store > normal, normal > ultra) and Store entries report `Method = Copy` with Size equal to Packed Size
- method: per-entry `Method` metadata starts `LZMA:` for `-m0=lzma` and `LZMA2:` for `-m0=lzma2`; the 7zz 26.06 default (no `-m0`) is LZMA2
- dictionary: `-md=1m` and `-md=4m` are visible in the per-entry Method metadata as `LZMA2:20` and `LZMA2:22` (7zz 26.06 also shrinks oversized dictionaries to roughly the input size, observed with `-md=64m` on a small fixture)
- threads: `-mmt=4` is accepted, the archive is created and passes `t`; 7zz 26.06 exposes nothing about thread count in the archive, so no further effect is pinned (accepted-only)
- solid: `-ms=on` packs 20 files into exactly one block (`Solid = +`, `Blocks = 1`); note 7zz 26.06 already defaults to solid at normal level, so the switch equals the default there — the non-solid contrast (one block per file, `Blocks = 21` at Store level) comes from the level probes
- split: `-v10k` produces numbered parts only (`.001`/`.002`/`.003`, no unsplit base archive), first parts exactly 10240 bytes, `l -slt` on `.001` reports `Type = Split`, and extracting the first part through the centralized extract builder rejoins the parts and reproduces the original content

Zip-format interactions, as 7zz 26.06 really behaves (probed on the binary, pinned in `add_switches.rs`): `-tzip` with `-mhe` fails with `E_INVALIDARG` (exit 2, no archive created) — the runner surfaces this as the 7zz error, and the dialog offers the combination only when the user sets both, so the error is the honest outcome until gated; `-tzip` with `-ms=on` fails the same way (the dialog's "solid, 7z only" label matches the binary); `-tzip` with `-m0=lzma` is accepted and produces entries with `Method = LZMA:eos`, even though the dialog offers the method only for the 7z format.

Plus, implemented and pinned at the UI layer (`crates/sevenz-fm/tests/ui.rs`): options summary before start, validation (archive path, files, password match), async add with status and error banner, progress dialog streaming 7zz output line by line with a cancel button that kills the process (extract, add and test operations), and a toolbar Test action that runs `7zz t` on the open archive through the same dialog (success reports "tested OK", runner errors land in the banner). The test effect itself (success/failure on real 7zz) is pinned in the core crate, not duplicated here. Planned, not implemented (roadmap.md): TR/EN language switch.

## Password prompts

Implemented and pinned at the UI and core layers: opening, extracting and testing an encrypted archive go through a password prompt shaped on the upstream dialog (`CPP/7zip/UI/FileManager/PasswordDialog.rc` and `PasswordDialog.cpp`): an "Enter password" window with a masked field, a "Show password" checkbox and OK/Cancel, no second field because upstream only asks for one here (the add dialog keeps its entry-and-repeat pair). When `7zz l`, `7zz x` or `7zz t` fails with the runner's mapped "password required" error, the prompt opens with that message; submitting collects the password and retries the same operation through the centralized builders (`-p<password>` before `--`, the documented argv exposure in architecture.md). A wrong password (7zz 26.06: exit 2, stderr "Cannot open encrypted archive. Wrong password?") surfaces the 7zz message and opens the prompt again with an empty field; Cancel dismisses it without retrying and leaves the operation slot free. A password that worked for an archive is remembered in memory for that archive for the session (upstream stores it on the folder link in `FileFolderPluginOpen.cpp`), so later extracts and tests on it do not ask again; a password error clears the remembered value before re-prompting. The prompt value is never shown in status or error text and its `Debug` prints `<redacted>`; it is cleared from the dialog as soon as the retry is dispatched. The interactive 7zz prompts remain unanswerable without a TTY; the remembered password and the dialog value are plain strings with no zeroization, as stated in architecture.md.

Effects are pinned against real 7zz 26.06 in `crates/sevenz-fm-core/tests/password_prompt.rs`: listing, extracting and testing a runtime-created header-encrypted archive with the right password succeed, `None` reports "password required", a wrong password reports the mapped "wrong password" with the 7zz message and writes nothing, and no error string or `Debug` output contains the submitted password. The UI layer pins the prompt on failure, the retry carrying the password through the runner seam, the wrong-password re-prompt, Cancel, the cleared field, the remembered password and the redacted `Debug` in `crates/sevenz-fm/tests/ui.rs`.

## Overwrite prompts (extraction)

Implemented and pinned at the UI and core layers: when an extract fails with the runner's mapped "destination file already exists", a "Confirm File Replace" window opens with the upstream dialog's choices and order (`CPP/7zip/UI/FileManager/OverwriteDialog.rc`: Yes, Yes to All, Auto Rename / No, No to All, Cancel; the header and question strings are the upstream ones), shows the mapped 7zz prompt text, and states that 7zz applies the choice to the whole extraction. The upstream old/new file detail panes are not replicated: the runner maps the prompt to an error string and does not parse the file metadata 7zz printed, so the dialog shows that text instead.

Real 7zz 26.06 behavior, pinned in `crates/sevenz-fm-core/tests/overwrite.rs` with an archive whose `a.txt`/`b.txt` conflict with seeded destination files and one new `only.txt`:

- `-aoa` (Overwrite all): `a.txt` and `b.txt` are replaced with the archive contents, `only.txt` is extracted
- `-aos` (Skip existing): `a.txt`/`b.txt` keep their old contents, `only.txt` is still extracted
- `-aou` (Auto rename new): the existing files stay, the extracted files land as `a_1.txt`/`b_1.txt`
- `-aot` (Auto rename existing): the extracted files take `a.txt`/`b.txt`, the existing ones become `a_1.txt`/`b_1.txt`
- no `-ao` (ask, null stdin): 7zz prints "Would you like to replace the existing file:", aborts at EOF (exit 255, "Break signaled") and writes nothing; mapped to "destination file already exists"

Button mapping: Yes and Yes to All retry with `-aoa`; Auto Rename retries with `-aou`, as upstream renames the extracted file; No and No to All retry with `-aos`; Cancel dismisses the dialog without retrying. 7zz non-interactively applies one `-ao` mode to the whole run, so a per-file Yes/No cannot survive the retry and pairs with its "to all" sibling; `-aot` is supported by the builder but has no upstream dialog button. The choice applies to that extraction only (no global setting), the retry keeps the archive password that the failed run used, and the streaming runner gives 7zz a null stdin so the prompt aborts immediately instead of waiting on an open pipe. `crates/sevenz-fm/tests/ui.rs` pins the dialog and its upstream choices on the mapped error, each choice's retry mode through the runner seam, the status of a successful retry, Cancel freeing the operation slot, and that the password is neither echoed nor lost.

Selection and extraction model (validated in this repo: drag, drop zone, destination and dispatch pinned in `crates/sevenz-fm/tests/ui.rs`; extraction effect pinned in `crates/sevenz-fm-core/tests/path_safety.rs`): rows are selectable and draggable inside the window, a drop zone plus a destination field (with a native folder picker) receives the drag, and dropping there extracts the selection with `7zz x`; a conflict opens the overwrite prompt described above. The internal drag works on every backend, including native Wayland, because it never leaves the window.

Opening an archive has three paths, one per backend capability: a command line argument, an Open button with a native file picker, and dropping the archive file into the window. The picker works everywhere. File drop-in depends on the windowing backend: the winit line eframe currently pins does not deliver drops on native Wayland (X11 and XWayland work). The fix is merged upstream in the next winit release, so drop-in arrives on Wayland when egui adopts it, and the weekly dependency bump surfaces that moment. Until then the Open button is the Wayland-safe path.

## Shell (menu bar, toolbar, status bar)

Implemented and pinned at the UI layer (`crates/sevenz-fm/tests/ui.rs`): a menu bar shaped on the upstream 7zFM menu resource (`CPP/7zip/UI/FileManager/resource.rc`, `IDM_MENU`) that keeps the File menu (Open archive…, New archive, Test archive) and the Edit menu entries this build can dispatch (Select All, Invert Selection), omitting the remaining upstream menus and entries until their commands exist, and each kept item dispatches a registry command; an icon toolbar whose icon buttons follow the upstream archive toolbar order Add, Extract, Test (`CPP/7zip/UI/FileManager/App.cpp`, `g_ArchiveButtons`) plus an Open button, with icons converted from the upstream 24x24 small-button bitmaps (`Add2.bmp`, `Extract2.bmp`, `Test2.bmp`, magenta mask mapped to transparency) into embedded RGBA data loaded as textures — 7-Zip resources are GNU LGPL (`CPP/7zip/DOC/License.txt`) and are embedded with this attribution; and a status bar showing the focused panel path (or the open archive path), the selection count ("{n} object(s) selected", the upstream `IDS_N_SELECTED_ITEMS` string in resource.rc) and the current operation status. Keyboard accelerators: F9 toggles the panels, Enter and Backspace navigate the focused panel, Ctrl+A selects all (they land with T4); F2, F5, F6, F7 and Del still target file-operation commands that land with T6, and a test pins that a key without a command dispatches nothing.

## Panels (dual-panel filesystem browser)

Implemented and pinned at the UI layer (`crates/sevenz-fm/tests/ui.rs`): two panels, dual by default, F9 toggling dual/single (upstream `resource.rc` `IDM_VIEW_TWO_PANELS` and `App.cpp` `SwitchOnOffOnePanel`); each panel starts in the working directory and has an address bar that navigates on Go or Enter. Each panel carries a folder tree at the left of its list (see below) and the list view shows `..` first, then directories before files. Listing runs in one worker per panel with a pending "listing <path>" row; a second navigation while a panel is listing is rejected visibly and the first result still lands, and a failed listing lands in the error banner. Selection is click (single), ctrl+click (toggle), shift+click (range from the anchor, parent excluded), Ctrl+A (select all) and Edit > Invert Selection, following upstream `PanelSelect.cpp`. The Name/Size/Modified headers sort per upstream `PanelSort.cpp`: the first click on Size or Modified sorts descending, a re-click toggles, and the descending flag applies to the whole comparator so ties reverse as well. Enter opens the focused directory, Backspace and the `..` row go to the parent (upstream `PanelKey.cpp`, `Panel.cpp`). Focus follows the last interacted panel and decides the status-bar path and selection count.

The folder tree is a deliberate extension, not an upstream replica: ip7z/7zip 26.06 has no tree pane in `CPP/7zip/UI/FileManager` (no `TreeView.cpp`/`PanelTree.cpp`; the upstream request for a folder tree is still open, filed in 2003), so there is no upstream layout or key binding to follow. This build places an always-visible tree at the left of each panel's list. It renders the current folder's ancestor chain (root first) from the path, marks the current folder, requests a node's folder children only when that node is expanded and only folders, through the same per-panel filesystem lister worker and seam (per-node pending state, repaint on delivery, no render blocking), caches the children so collapse and re-expand never re-request, and follows list navigation (Enter, Backspace, `..`, address bar) by revealing the new path's ancestors. Clicking a tree node focuses the panel and dispatches `NavigatePanel`, so the existing per-panel reject policy applies unchanged (a tree navigation while the panel is listing is rejected with the same visible message). The current node is a no-op click beyond focusing the panel. No tree-specific keys are bound because upstream has none.

### Virtual folders (archive navigation)

Implemented and pinned at the core and UI layers: Enter (or double-click) on an archive file in a panel mounts it as a virtual folder in that panel (upstream `PanelListNotify.cpp` item activation → `PanelItemOpen.cpp` `OpenItem`/`OpenAsArc`); the list shows the archive's top-level entries with `..` first and directories before files. Navigation inside the archive filters the one flat `7zz l -slt` listing loaded at mount time (upstream `PanelFolderChange.cpp` `OpenFolder` binds the folder interface within the archive), so entering and leaving subfolders never spawns 7zz. Backspace and `..` go up one level and, at the archive root, restore the real parent folder without closing the app (`PanelKey.cpp` `VK_BACK` → `OpenParentFolder`, `PanelFolderChange.cpp`). The panel header, address bar and status bar show the composed virtual path (`archive.7z/sub/folder`, upstream `LoadFullPath`). Mounting runs in the existing per-panel worker with pending state and the one-listing reject policy; a failed mount lands in the error banner and leaves the panel in its previous folder. An encrypted archive mount reports the runner's password error, opens the existing password prompt, and the retry mounts with `-p<password>`.

Nested archives follow upstream `PanelItemOpen.cpp` `OpenItemInArchive`: when the archive exposes the entry as a stream upstream opens it directly, otherwise it extracts the entry into a temporary folder (`7zO…`) and opens that file, deleting it on the way out. This build implements the CLI-expressible path: the nested entry is extracted with the centralized builder into a per-mount temp directory, listed, and the directory is removed when the panel leaves that archive. Deliberate deviations, recorded: mounts are gated on a known archive extension list (upstream probes any file with the format detector and then opens non-archives externally; external opening is out of scope), the folder tree pane is hidden inside virtual folders (the tree is this build's real-filesystem extension, upstream has no tree), and a typed path into a nested archive is not resolved beyond the first real archive prefix (upstream `BindToPath` stops at the same point because `BindToFolder` does not cross file entries).

Real 7zz 26.06 behavior pinned in `crates/sevenz-fm-core/tests/list.rs`: `l -slt` lists directory entries explicitly, `child_entries` filters the direct children of the archive root and of an inner folder, and extracting a nested archive entry through the centralized extract builder then listing the extracted file works. The UI layer pins mount, in-archive navigation, leaving the virtual folder, the reject policy, the password retry, the status path, the failed mount and the nested mount through the mount seam in `crates/sevenz-fm/tests/ui.rs`.

## File manager (from upstream 7zFM)

The Windows application surface, for the browsing side:

- dual panels (F9 toggle) each with a tree plus list view (implemented, see Panels above; the tree is this build's extension because upstream 7zFM has no tree pane)
- panels browse the filesystem and open archives as folders (virtual folder navigation implemented, see Panels above)
- toolbar operations: Add, Extract, Test landed with the shell (icon toolbar, upstream order); Copy, Move, Delete, Info land with the panel operations (T6)
- dialogs: Copy, Overwrite (extraction landed, see Overwrite prompts), Password (landed, see Password prompts), Split, Link, Edit, Messages
- sort, select and key bindings per panel (filesystem browsing landed with T4)
- settings pages: system, folders, edit, language, menu, view
