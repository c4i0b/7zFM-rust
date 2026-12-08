# Parity gaps (live)

Ranked work list derived from `parity/catalog.toml`; every applicable row whose status is `gap` carries a decision pointer to one task below. Counts use the same applicable denominator as `docs/parity.md`: **236 items, 110 gaps (46.6%)**. This file is an assessment, not a promise to implement: no gap is closed by resemblance, only by an upstream-cited change with a test.
Ranked work list derived from `parity/catalog.toml`; every applicable row whose status is `gap` carries a decision pointer to one task below. Counts use the same applicable denominator as `docs/parity.md`: **229 items, 87 gaps (38.0%)** plus 13 cited intentional differences (5.7%). This file is an assessment, not a promise to implement: no gap is closed by resemblance, only by an upstream-cited change with a test.

## Ranked work

| Rank | Gap cluster | Rows | Evidence | Affected surface | Estimate | Tracking task |
|---:|---|---:|---|---|---:|---|
| 1 | Panel context menu: dynamic verbs and columns only | 2 | `PanelMenu.cpp:743,824,1087`; `PanelItems.cpp:1396-1413` | panel list widget, command dispatch | — | T13 (File subset wired; no task for the dynamic remainder) |
| 2 | Missing menus, accelerators and panel keys | 60 | `resource.rc` `IDM_MENU` tree, `resource.h`, `PanelKey.cpp`, `MyLoadMenu.cpp`; rows `M-*`, `K-*`, `A-*`, `S-ERROR-RENAMING`, `S-FOLDERS-HISTORY` | menu bar, keyboard bindings | 16 h | T14 |
| 3 | Missing dialogs and toolbar detail | 16 | dialog `.rc` includes in `resource.rc`, `App.cpp:185-249`, bitmap headers; rows `D-*`, `BM-*`, `CFG-TOOLBAR-SPACING` | dialogs, toolbar | 10 h | T16 |
| 4 | Engine commands and switches not exposed | 24 | `7zz -h` 26.06; upstream File menu hash/CRC/split/comment entries; rows `CLI-*`, `M-CRC*`, `M-HASH-ALL` | core command builders, GUI actions | 12 h | T18 |
| 5 | Settings, Messages and Options pages | 8 | `resource.rc` includes `MenuPage.rc`, `SystemPage.rc`, `FoldersPage.rc`, `SettingsPage.rc`, `MessagesDialog.rc`; rows `D-*`, `M-OPTIONS` | settings surface, messages | 16 h | T17 |
| 6 | Task-label names in tests (bookkeeping, owner follow-up) | — | `#[test]` names carrying `t11` tags added by the parity catalog, plus other unclear names | test names only | 2 h | T12 |
| 1 | Default panel count is dual here, single upstream | 1 | `CPP/7zip/UI/FileManager/FM.cpp:129` (`kNumDefaultPanels = 1`), applied at `FM.cpp:315-326`; `App::new` starts two panels | panel shell, session start | 1 h | T15 |
| 2 | Right-click context menu absent | 2 | `PanelMenu.cpp:1083-1160` builds the popup from the File menu via `MyLoadMenu.cpp:588-739`; verbs at `PanelMenu.cpp:743,824` | panel list widget, command dispatch | 8 h | T13 |
| 3 | Missing menus, accelerators and panel keys | 60 | `resource.rc` `IDM_MENU` tree, `resource.h`, `PanelKey.cpp`, `MyLoadMenu.cpp`; rows `M-*`, `K-*`, `A-*`, `S-ERROR-RENAMING`, `S-FOLDERS-HISTORY` | menu bar, keyboard bindings | 16 h | T14 |
| 4 | Missing dialogs and toolbar detail | 16 | dialog `.rc` includes in `resource.rc`, `App.cpp:185-249`, bitmap headers; rows `D-*`, `BM-*`, `CFG-TOOLBAR-SPACING` | dialogs, toolbar | 10 h | T16 |
| 5 | Engine commands and switches (closed by T18) | 0 | `7zz -h` 26.06; 18 rows now `effect-pinned` through core builders and real-7zz tests, 6 rows decided below; GUI call sites are T18b | core command builders, GUI follow-up | — | done (T18) |
| 6 | Settings, Messages and Options pages | 8 | `resource.rc` includes `MenuPage.rc`, `SystemPage.rc`, `FoldersPage.rc`, `SettingsPage.rc`, `MessagesDialog.rc`; rows `D-*`, `M-OPTIONS` | settings surface, messages | 16 h | T17 |
| 7 | Task-label names in tests (bookkeeping, owner follow-up) | — | `#[test]` names carrying `t11` tags added by the parity catalog, plus other unclear names | test names only | 2 h | T12 |

Estimates are rough engineering hours including tests and docs, not commitments. Each cluster's DoD is in the named task block in `docs/tasks.md`. The parity catalog cites the task for every individual row; `just parity` rejects a terminal row without a decision pointer. The former rank 1 gap (`CFG-PANEL-DEFAULT`) closed in T15: this build now starts with one panel as upstream does (`CPP/7zip/UI/FileManager/FM.cpp:129`, applied at `FM.cpp:315-326`), with the kittest pin and owner decision recorded in the catalog row and docs/decisions.md. T13 closed the statically enumerable context-menu cluster with seven `CTX-*` rows; row 1 now records only the two dynamic remainder rows, which are limitations rather than implementation work: 7-Zip verbs depend on selected files and registry state, and the column-header menu needs visibility state this build does not have.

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
- `CTX-COLUMNS`: upstream's column popup toggles `IsVisible` on the panel's column list (`PanelItems.cpp:1396-1443`); this build renders a fixed Name/Size/Modified grid with no visibility state or toggle command, so the popup is absent rather than dead.
- The tree pane is an extension, not a missing upstream item: `CPP/7zip/UI/FileManager` has no tree pane in 26.06. It is kept for the as-is release by the decision in `docs/decisions.md`.

## What would change the estimate

An upstream bump changes the denominator, not just the numerator: the monthly report-only freshness job detects a new tag or moved pin and opens one deduplicated investigation issue. An effect test added without a catalog row does not move these numbers; a row cannot become `effect-pinned` unless its cited test exists and carries the row ID.
