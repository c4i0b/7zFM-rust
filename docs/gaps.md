# Parity gaps (live)

Ranked work list derived from `parity/catalog.toml`; every applicable row whose status is `gap` carries a decision pointer to one task below. Counts use the same applicable denominator as `docs/parity.md`: **238 items, 31 gaps (13.0%)** plus 13 cited intentional differences (5.5%). This file is an assessment, not a promise to implement: no gap is closed by resemblance, only by an upstream-cited change with a test. T16 wired eight of the sixteen rows in cluster 3 and recorded citations for the other eight; T17 wired six of the eight rows in cluster 4 and recorded citations for the other two; T23 wired nine View rows and the columns row from clusters 1 and 2; T24 wired seven keyboard/menu rows and the four Create File strings from cluster 2.

## Ranked work

| Rank | Gap cluster | Rows | Evidence | Affected surface | Estimate | Tracking task |
|---:|---|---:|---|---|---:|---|
| 1 | Panel context menu: dynamic verbs only | 1 | `PanelMenu.cpp:743,824,1087`; `PanelItems.cpp:1396-1413` | panel list widget, command dispatch | — | T13 (File subset wired; columns wired by T23; no task for the dynamic remainder) |
| 2 | Remaining menus, accelerators and panel keys | 20 | `resource.rc` `IDM_MENU` tree, `resource.h`, `PanelKey.cpp`, `MyLoadMenu.cpp`; rows `M-*`, `K-*`, `A-*` | menu bar, keyboard bindings | 8 h | T14 (24 rows wired, nine more by T23, seven by T24; the rest have decisions below) |
| 3 | Missing dialogs and toolbar detail | 8 remaining | dialog `.rc` includes in `resource.rc`, `App.cpp:185-249`, bitmap headers; rows `D-*`, `BM-*`, `CFG-TOOLBAR-SPACING` | dialogs, toolbar | 4 h | T16 (8 wired; the other 8 decided below) |
| 4 | Settings, Messages and Options pages | 2 decided (6 wired) | `resource.rc` includes `MenuPage.rc`, `SystemPage.rc`, `FoldersPage.rc`, `SettingsPage.rc`, `MessagesDialog.rc`; rows `D-*`, `M-OPTIONS` | settings surface, messages | — | T17 (6 wired; 2 decided below) |

Estimates are rough engineering hours including tests and docs, not commitments. Each cluster's DoD is in the named task block in `docs/tasks.md`. The parity catalog cites the task for every individual row; `just parity` rejects a terminal row without a decision pointer. The former rank 1 gap (`CFG-PANEL-DEFAULT`) closed in T15: this build now starts with one panel as upstream does (`CPP/7zip/UI/FileManager/FM.cpp:129`, applied at `FM.cpp:315-326`), with the kittest pin and owner decision recorded in the catalog row and docs/decisions.md. T13 closed the statically enumerable context-menu cluster with seven `CTX-*` rows; after T23 wired the column-header popup, the only remainder is the dynamic 7-Zip verb row, a limitation rather than implementation work: those verbs depend on selected files and registry state. The former rank 5 bookkeeping gap closed in T12: every cited test now carries a self-describing `parity_<row id>` evidence tag, and the validator rejects a task label in place of a behavior claim. T23 closed the column-header menu (`CTX-COLUMNS`) with per-panel `ColumnVisibility` state and the nine View rows for icon modes, sort-by-type/unsorted and the Toolbar toggles; the remaining dynamic 7-Zip verb row is a shell/registry limitation, not implementation work. T24 closed Shift/Alt Left and Right, Insert, PageDown, F1/Help > Contents and Create File (`resource.rc:10,73,156,228-234`, `PanelKey.cpp:172,208,216,224,344`, `MyLoadMenu.cpp:921`, `PanelOperations.cpp:426-464`) with tagged pins; the four unbindable keys below keep their citations.

## T14 decisions for the remaining rows

### T17 decisions for the settings pages

- **System** (`D-SYSTEMPAGE`): `SystemPage.rc:7-16` and `SystemPage.cpp:156-224` read and change Windows file associations through Shell/registry APIs (`HKEY_CLASSES_ROOT`, `ExtractIconExW`). Linux has no equivalent association store, so the page is absent rather than a dead placeholder.
- **Menu** (`D-MENUPAGE`): `MenuPage.rc:7-8` and `MenuPage2.rc:9-21` configure the Windows Explorer shell context menu through `7-zip.dll`/`7-zip32.dll` and registry flags (`MenuPage.cpp:132-183`). The registry-backed handlers and the zone stream have no Linux counterpart, so the page is absent.
- **Edit** (`D-EDITPAGE`): recorded in T16 below — external viewer/editor/diff executables (`EditPage2.rc:3-13`, `EditPage.cpp:39-54`) have no 7zz verb and F3/F4 are a cited intentional difference.
- **Diff** (`M-DIFF`): `MyLoadMenu.cpp:775` calls `CApp::DiffFiles`, which launches the external tool configured on the Edit page; 7zz 26.06 has no diff verb, so the menu entry is absent.
- **Delete Temporary Files** (`M-TEMP-DIR`): `MyLoadMenu.cpp:931-940` opens the Win32 `MyBrowseForTempFolder` dialog. Here the temporary working folder is the Folders child page of Options (`FoldersPage2.rc:4-9`), persisted for the session and applied to nested-mount temp paths, so no separate Tools verb is offered.
- **Messages trigger** (`D-MESSAGESDIALOG`): upstream opens the numbered message list from the drag-and-drop COM message collection (`PanelDrag.cpp:1786-1790`). This build opens it from Tools with the error text of real operations collected from the existing error banner; the caption, Close button and numbered `Message` column follow `MessagesDialog.rc:7-13` and `MessagesDialog.cpp:17-24,40-52`. The Tools entry is a documented extension, not an invented message.

### Raw-file Split is not a 7zz verb

`M-SPLIT` stays a decided gap: `CPP/7zip/UI/FileManager/PanelSplitFile.cpp:242` (`CApp::Split`) splits one raw file into numbered volumes through in-process file interfaces, and `PanelSplitFile.cpp:433` (`CApp::Combine`) rejoins them. 7zz 26.06 has no raw-file split/combine verb: its `-v<size>` only splits the archives built by `a`, which is already effect-tested against real 7zz in `crates/sevenz-fm-core/tests/add_switches.rs`. Offering a File > Split menu here would promise a different artifact, so the row keeps its citation instead of a command. `M-COMBINE` is the matching `intentional-diff` decision.

### Unbound menu entries

`M-CLOSE` (`resource.rc:78`, `IDCLOSE`) is a window-manager close with no GUI command seam; `M-CREATE-FILE` is wired by T24 through the fsops CreateFile worker (`resource.rc:73`, `PanelKey.cpp:304-310`, `FSFolder.cpp:1053`); `M-HELP-CONTENTS` and the F1 accelerator are wired by T24 to a host-browser help provider because `ShowHelpWindow(kFMHelpTopic)` opens `7-zip.chm::/FM/index.htm` (`MyLoadMenu.cpp:921`, `HelpUtils.cpp:40-43`) and no CHM ships here — F1 in the panel key handler stays commented out upstream (`PanelKey.cpp:99,257`); `M-OPEN-INSIDE-ONE`/`M-OPEN-INSIDE-PARSER` call `OpenItemInside(L"*"/L"#")` (`MyLoadMenu.cpp:757-758`) with no wildcard mount command; `M-OPEN-OUTSIDE` calls the Windows shell (`MyLoadMenu.cpp:755`, `App.cpp::OpenItemOutside`). Comment stays T18b work, Diff is decided below, and Link is a decided Windows-only gap below. None is rendered as a dead item.

### View options without a command

`M-VIEW-TIME`/`M-VIEW-TIME-POPUP` (`resource.rc:111,113`, `MyLoadMenu.cpp:503`) is a runtime time popup while timestamps come from `sevenz-fm-core::model::format_modified`; `M-VIEW-AUTO-REFRESH` (`MyLoadMenu.cpp:436,890`) is a native refresh timer. Both are absent rather than disabled.

### T23 decisions for the wired view rows

The nine View rows are wired with upstream captions carried through the seven i18n tables: Large Icons and Small Icons (`resource.rc:97-98`, `MyLoadMenu.cpp:861-873`, `Panel.cpp:871-882`) map to 80px and 44px icon rows in the panel list; Type and Unsorted (`resource.rc:103,106`, `MyLoadMenu.cpp:880,883`, `PanelSort.cpp:256-275`) map to `SortKey::Type` and `SortKey::Unsorted` in the core comparator; Toolbars, Archive Toolbar, Standard Toolbar, Large Buttons and Show Buttons Text (`resource.rc:116-122`, `MyLoadMenu.cpp:903-907`, `App.cpp:221-272`) map to session view options that hide each toolbar group independently and change numeric button metrics. Native `LVS_*` styles and the Win32 toolbar bitmap selection have no Linux equivalents, so the icon rows and button sizes are adapted, not pixel copies; the kittest pins assert the numeric `Rect` changes rather than an image baseline.

### Unbound panel keys

T24 bound the effects that exist in this model: Shift+Left/Right extend the selection (`PanelKey.cpp:208,216`, `PanelSelect.cpp:43-75`), Alt+Left/Right point the other panel at the focused folder (`App.cpp:867-908`), Insert toggles the focused row and advances (`PanelKey.cpp:186-190`, `PanelSelect.cpp:77-107`), PageDown moves a 10-row page (`PanelKey.cpp:224` native fallthrough), and F1 opens host documentation (`resource.rc:10`, `MyLoadMenu.cpp:921`). The remaining keys stay unbound with citations: `K-INSERT`'s Ctrl/Shift variants need the Windows HDROP clipboard (`PanelKey.cpp:176-185`); `K-MULTIPLY` (`PanelKey.cpp:344`) is numpad `*` — egui 0.38 has no `Key::Multiply` and Invert Selection stays on the Edit menu (`MyLoadMenu.cpp:855`); `K-SHIFT` (`PanelKey.cpp:92-96`) only resets a native selection marker; `K-DIVIDE`/`K-OEM-5` (`PanelKey.cpp:265,268`) are commented out upstream; `K-DELETE-2` (`PanelKey.cpp:254`) is the same `VK_DELETE` as the wired `K-DELETE`; `A-VK-F12` (`resource.rc:11`) duplicates the wired panel key. No key is bound without an effect.

### Upstream-exact captions

Where upstream defines a resource string, T14 uses it instead of invented English: `IDS_SELECT_MASK "Mask:"` (`resource.rc:240`, used by `CPanel::SelectSpec` in `PanelSelect.cpp:154-160`) is the selection dialog's visible label and its accessible hint; `IDS_SELECT "Select"`/`IDS_DESELECT "Deselect"` (`resource.rc:238-239`) title those dialogs; `IDS_FOLDERS_HISTORY "Folders History"` (`resource.rc:243`) titles the history window; menu captions are taken verbatim minus `&` and `\t` accelerators from `resource.rc:45,73,89-93,98-101,108,124-126,134-136,154-159`. The rename dialog, About body and the Favorites/renamed status messages are this build's own UI because upstream renames by in-place label editing (`PanelOperations.cpp:478`) and has no matching dialog strings; they are labeled as extensions in features.md. T16 replaced the About body with upstream's caption, version/date/copyright lines, free-software line and OK/homepage button order (`AboutDialog.rc:17,20-25`, `C/7zVersion.h:1-13`), and added the upstream `Folders`/`Files` labels for the aggregated List-view rows (`PropertyName.rc:38-39`, `PanelMenu.cpp:268-295`) plus `IDS_CANNOT_CREATE_FOLDER` (`CPP/7zip/UI/GUI/Extract.rc:8`, `PanelSplitFile.cpp:313`).

## T16 decisions for the remaining rows

- **Edit** (`D-EDITDIALOG`): `EditDialog.rc:9-16` is a read-only multiline viewer with a Close button. Upstream opens it through F3/F4 (`PanelKey.cpp:114,123`) to launch an external viewer/editor; no command here produces editable text, so F3/F4 remain the cited intentional difference in "External viewer and editor are GUI-only" below. No dead Edit dialog is rendered.
- **Link** (`D-LINKDIALOG`): `LinkDialog.rc:11-38` offers hard links, Windows junctions, WSL and symlinks; `LinkDialog.cpp:90-160` reads Win32 reparse points to fill the dialog. There is no Linux counterpart for junction/WSL state, so the row stays a decided gap (see "Windows-only").
- **Language page** (`D-LANGPAGE`): `LangPage.rc:8-12` is a child page of upstream's Options dialog. `M-OPTIONS` and the other settings pages are T17 (docs/tasks.md); this build's session-only Tools > Language entry stays a documented extension, so no empty Options page is invented.
- **Messages** (`D-MESSAGESDIALOG`): `MessagesDialog.rc:8-13` is a numbered message list with a Close button, opened upstream from the drag-and-drop COM message collection at `PanelDrag.cpp:1788`. This build has no such collection; its error banner and progress lines are the diagnostic surface, so no trigger or label is invented.
- **Split** (`D-SPLITDIALOG`): `SplitDialog.rc:8-18` captures a path and volume sizes; `PanelSplitFile.cpp:242` (`CApp::Split`) splits one raw file through in-process interfaces and `:433` rejoins it. 7zz 26.06 only splits archives built by `a` (`-v<size>`, effect-tested in `add_switches.rs`), so offering this dialog would promise a different artifact (T14's `M-SPLIT` decision).
- **Confirm File Copy** (`S-CONFIRM-FILE-COPY`): `resource.rc:214` titles the drag-to-archive confirmation whose question is `IDS_WANT_TO_COPY_FILES` at `PanelDrag.cpp:2613`. Copying into an archive is refused here (features.md), so the title has no caller.
- **Split strings** (`S-SPLIT-CONFIRM-TITLE`, `S-SPLIT-VOL-MUST-BE-SMALLER`): `resource.rc:259,261` are shown at `PanelSplitFile.cpp:298,290` for more than 100 volumes and for a volume not smaller than the source. Both belong to the decided raw-file Split gap above and are not rendered without an operation.

## Explicit decisions (not gaps)

These rows are `intentional-diff`: the difference is understood and cited, so no task is owed. See the anchors referenced from the catalog.

### Combine and comment have no 7zz verb

`M-COMBINE` and `M-COMMENT` are GUI archive-property operations, not CLI commands: upstream `CPP/7zip/UI/FileManager/PanelSplitFile.cpp:433` (`CApp::Combine` reassembles split volumes into a new archive) and `CPP/7zip/UI/FileManager/PanelOperations.cpp:487` (`CPanel::ChangeComment` reads/writes the `kpidComment` archive property) drive them through in-process interfaces. 7zz 26.06 (`7zz -h`) has neither a combine verb nor a comment switch, so neither can be expressed by the fixed CLI contract; both stay `intentional-diff`. Reimplementing them would require reopening the CLI decision in docs/decisions.md, not a new switch.

### External viewer and editor are GUI-only

`K-F3`, `K-F4` and `S-CANNOT-START-EDITOR` come from upstream `CPP/7zip/UI/FileManager/PanelKey.cpp:114,123`, which call `CPanel::EditItem` (`PanelItems.cpp:1043`) to launch an external viewer/editor, with the failure string at `resource.rc:197`. 7zz 26.06 has no viewer or editor command, so these cannot be driven through `core::command`. The keys stay unbound rather than dead, and the string stays a GUI-only upstream caption.

### Checksum information belongs to the upstream dialog

`S-CHECKSUM-INFORMATION` is the title of upstream's checksum progress message box (`CPP/7zip/UI/FileManager/resourceGui.rc:12`, used at `PanelCrc.cpp:332`). 7zz 26.06 `h` computes the digests (pinned by the core hash tests) but prints digest lines, not the GUI dialog title; this build has no checksum dialog, so the string is `intentional-diff`. Adding a dialog is GUI work outside T18 and is covered by the T18b follow-up.

### Windows-only

- NTFS alternate streams (`M-ALT-STREAMS`), shell shortcuts (`M-LINK`), Shell context verbs (`CTX-SHELL`), version-control popups (`M-VER-*`), the `UNDER_CE` benchmark item and the PE version resource (`D-MYVERSIONINFO`): upstream integrates with Win32/Shell/registry state that has no Linux counterpart. Sources: `PanelMenu.cpp:743`, `MyLoadMenu.cpp:574-586`, `resource.h`, `resource.rc`. The native folder picker replaces the Windows custom browse dialogs (`D-BROWSEDIALOG*`).
- Recycle Bin deletion is already documented as a deliberate permanent-delete deviation in `docs/features.md` (upstream `PanelOperations.cpp` uses `SHFileOperation`).

### Timestamp display

- `M-VIEW-TIME-UTC` is a runtime-added UTC checkbox (`MyLoadMenu.cpp:503`). This build formats local time (`sevenz-fm-core::model::format_modified`); adding a UTC toggle is a task, not an audit fix.

### Other cited differences

- The 18 T18 rows are core-only: `b`, `d`, `h`, `i`, `rn`, benchmark and every `-scrc` algorithm have builders/runners and real-7zz effect tests, but no GUI command or menu yet; T18b tracks the call sites. 7zz 26.06 `h` also accepts `-scrcMD5`, `-scrcSHA3-256`, `-scrcSHA384` and `-scrcSHA512` even though `-h` lists only CRC32/CRC64/SHA256/SHA1/XXH64/BLAKE2SP/`*`.
- `CLI-U`: the four upstream update modes are expressed as `a -up…` and are effect-pinned in the core suite; there is no separate `7zz u` command in this build.
- `K-F7`: upstream `PanelKey.cpp:27` maps panel F7 to unsorted sort while the File menu maps F7 to Create Folder; this build follows the File menu binding.
- `CTX-7Z`: 7-Zip context verbs are built at runtime by `CZipContextMenu::QueryContextMenu` (`PanelMenu.cpp:792-850`, called at 824) from the selected names; there is no static caption list to replicate and no equivalent command here, so no entries are invented.
- `CTX-COLUMNS` is wired by T23: right-clicking a column header opens the popup at `PanelMenu.cpp:1083-1089`; Name is grayed as upstream does (`PanelItems.cpp:1404-1406`) and Size/Modified toggle per panel through `Command::ToggleColumn`, with the header and its value cells hidden together.
- The tree pane is an extension, not a missing upstream item: `CPP/7zip/UI/FileManager` has no tree pane in 26.06. It is kept for the as-is release by the decision in `docs/decisions.md`.

### Drag-out to the desktop is not available (T29 Part C)

Upstream implements OLE drag-out from a panel in `CPP/7zip/UI/FileManager/PanelDrag.cpp:1438+` (the `DROPFILES`/`IDropSource` path). This build's rows are draggable only inside the window (drag-to-extract onto the drop zone); winit 0.30.13 has no OS-level `start_drag` API and egui's `dnd_set_drag_payload` is in-app only, so OS-level drag-out cannot be offered without a winit backport/fork/upgrade. The in-app drag-to-extract is the alternative. No dead drag target is rendered and no OS-level parity is claimed. The winit 0.30.13 Wayland DnD backport (`emilk/egui#8805`) and the `storytold/winit` fork pin that fixed `storytold/photocraft#386` are deferred dependency decisions, as recorded in features.md.

### Drop-in files create an archive (T29 Part A)

Window drops no longer open archives. Upstream `FM.cpp:1154-1156`/`Panel.cpp:153-154` route `WM_DROPFILES` to `CPanel::CompressDropFiles`, which creates a new archive from the dropped paths (`PanelDrag.cpp:2817-2874`) via `CreateArchiveName` (`ArchiveName.cpp:32-91`). This build now does the same through the T7 Add dialog and the existing `RequestAdd` pipeline, for plain files and archive candidates alike; the prior `OpenArchive` dispatch (which produced "Cannot open the file as archive" for a dropped `.txt`) is gone. Kittest pins are in `crates/sevenz-fm/tests/drop_and_backend.rs`. Native Wayland does not deliver drops on winit 0.30.13 (`storytold/photocraft#386`); the XWayland default, the opt-in and the in-app notice are described in features.md and development.md. This is a decided limitation, not an untracked gap, so no catalog row changes.

### Progress dialog fields (T36 decision)

Upstream `CPP/7zip/UI/FileManager/ProgressDialog2a.rc:46-62` defines the Background/Pause/Cancel buttons and the Elapsed, Remaining, Files, Errors, Total size, Speed, Processed, Compressed size and Ratio labels; `:65-80` adds their value controls, the status line, the current filename and the progress bar. `ProgressDialog2.rc:33-40` defines `IDS_PROGRESS_PAUSED`, `IDS_PROGRESS_FOREGROUND`, `IDS_CONTINUE`, `IDS_PROGRESS_ASK_CANCEL` and `IDS_CLOSE`. The derivable subset is implemented: `Files:` and `Errors:` are parsed from real 7zz 26.06 text (the scanning/summary file counts and the counted error lines printed by `CPP/7zip/UI/Console/Main.cpp:1441-1553`; captured in `tests/fixtures/progress-{add,test,error}.txt` and pinned in `sevenz_fm_core::ProgressCounts`), and the latest streamed line is rendered as the status/current item because 7zz's text stream does not separate the two. Cancel now shows the exact `IDS_PROGRESS_ASK_CANCEL` question (`ProgressDialog2.cpp:1235-1295`) and only then signals the worker; Yes cancels and frees the slot, No dismisses and leaves the operation running. `S-PROGRESS-ASK-CANCEL` is `wired` with tagged kittest pins; the other Pause/Background strings stay catalogued but non-applicable with this decision.

Not derivable from 7zz 26.06 text output, therefore absent rather than fabricated: **Elapsed time** and **Remaining time** (upstream computes them from a 200 ms GUI timer in `ProgressDialog2.cpp:33-39,748-801`; 7zz streams no timestamps or percentage), **Speed** (`ProgressDialog2.cpp:803-827` divides completed bytes by that timer; 7zz emits only final `Size:`/`Compressed:` summaries), **Total size** and **Processed** (the CLI prints a scanned-size summary at the end, not incremental byte events; `CPP/7zip/UI/Console/Main.cpp:1470-1490`), **Compressed size** and **Compression ratio** (`ProgressDialog2.cpp:870-899` derives them from in-process `kpidInSize`/`kpidOutSize`; 7zz prints only the finished archive's `Compressed:` value), and the **progress bar** (`ProgressDialog2.cpp:727-743` needs a known total plus incremental completed bytes). The stream seam itself is `crates/sevenz-fm-core/src/run.rs:103-200`: `StreamItem::Line` carries text only, `cancel()` kills the child, and `finish()` classifies the final status; there is no byte/timing event to surface.

Pause/Background are decided absences: upstream toggles a shared `_paused` flag that the worker polls in `CProgressSync::CheckStop` (`ProgressDialog2.cpp:91-110,1131-1141`) and switches the whole process to `IDLE_PRIORITY_CLASS` with Win32 `SetPriorityClass` (`:1151-1158`). 7zz 26.06 has no pause protocol or switch (`7zz -h`), and suspending a child is not portable: POSIX signals and Windows thread suspension are separate platform APIs with different semantics for pipes and process groups. Both buttons and their `Paused`/`Foreground`/`Continue` strings stay absent rather than dead, with no fake state; revisiting them needs a new runner protocol or an explicit platform-specific decision.

## T35 decisions for Test-operation parity

- **Context menu**: upstream's panel popup is built from the File menu (`PanelMenu.cpp:1083-1160`, `MyLoadMenu.cpp:588-739`) and has no `IDM_TEST`; Test stays absent there and is offered only through the upstream toolbar button (`App.cpp:197`, `FM.cpp:891`) and File menu. The populated rows are the toolbar/button caption `IDS_TEST` (`resource.rc:252`), the progress title `IDS_PROGRESS_TESTING` (`resourceGui.rc:7`) and the no-target error `IDS_SELECT_FILES` (`Panel.cpp:1171-1174`, `resource.rc:201`, defined at `CPP/7zip/UI/Explorer/resource2.rc:16`). `S-SELECT-FILES` is no longer an untriaged non-applicable row: it is wired in all seven locale tables with a kittest pin.
- **Legacy archive view**: upstream has one browsing surface per panel (`Panel.cpp`, `PanelItemOpen.cpp`). This build keeps the legacy archive view beside the panels; T35 resolves Test targets from the focused panel and retains the legacy open archive only as a fallback when that panel has no target. The two-view deviation and its deferred unification stay recorded in `docs/decisions.md` and `docs/parity.md`.

## What would change the estimate

An upstream bump changes the denominator, not just the numerator: the monthly report-only freshness job detects a new tag or moved pin and opens one deduplicated investigation issue. An effect test added without a catalog row does not move these numbers; a row cannot become `effect-pinned` unless its cited test exists and carries the row ID.
