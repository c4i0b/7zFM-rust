# Parity gaps (live)

Ranked work derived from `parity/catalog.toml`; every applicable `gap` row carries a decision pointer to a task in `docs/tasks.md`. Counts use the denominator in `docs/parity.md`: **264 items, 146 wired (55.3%), 69 effect-pinned (26.1%), 32 gaps (12.1%)** plus 17 cited intentional differences (6.4%). This is an assessment, not a promise: a gap closes only with an upstream-cited change and a test. Landing records, converted-row lists and superseded review rounds live in the linked task files.

## Anchor aliases

Earlier decision pointers stay valid after the trim:

<a id="t32-navigation-review"></a> [navigation decisions](#navigation-decisions-t3239)
<a id="t39-navigation-and-directory-expansion-re-verification"></a> [navigation decisions](#navigation-decisions-t3239)
<a id="t31-per-entry-context-menu-decisions"></a> [context-menu decisions](#context-menu-decisions-t3152)
<a id="t26-decisions-for-the-engine-call-sites"></a> [engine decisions](#settings-dialog-and-engine-decisions)
<a id="T27-conversions-and-rejected-rows"></a> [T27 landing note](tasks/T27.md)
<a id="external-viewer-and-editor-are-gui-only"></a> [external-tool decisions](#settings-dialog-and-engine-decisions)
<a id="raw-file-split-is-not-a-7zz-verb"></a> [split/combine decisions](#settings-dialog-and-engine-decisions)
<a id="view-options-without-a-command"></a> [time-view decisions](#settings-dialog-and-engine-decisions)
<a id="unbound-menu-entries"></a> [unbound key/menu decisions](#settings-dialog-and-engine-decisions)
<a id="unbound-panel-keys"></a> [unbound key/menu decisions](#settings-dialog-and-engine-decisions)
<a id="timestamp-display"></a> [timestamp decisions](#settings-dialog-and-engine-decisions)
<a id="windows-only"></a> [Windows-only decisions](#explicit-decisions-not-gaps)

## Ranked work

| Rank | Gap cluster | Rows | Evidence | Affected surface | Estimate | Tracking task |
|---:|---|---:|---|---|---:|---|
| 1 | Panel context menu: dynamic Shell/7-Zip verbs | 3 dynamic | `PanelMenu.cpp:688-746,792-850,1083-1160`; `MyLoadMenu.cpp:572-577,588-739`; `resource.rc:37-78` | panel list widget, command dispatch | — | [T13](tasks/T13.md)/[T31](tasks/T31.md)/[T52](tasks/T52.md): static entries wired; dynamic verbs stay limitations |
| 2 | Remaining menus, accelerators and panel keys | 7 cited | `resource.rc` `IDM_MENU`, `resource.h`, `PanelKey.cpp`, `MyLoadMenu.cpp`; rows `M-*`, `K-*`, `A-*` | menu bar, keyboard bindings | 8 h | [T14](tasks/T14.md), [T23](tasks/T23.md), [T24](tasks/T24.md): 40 rows wired; decisions below |
| 3 | Missing dialogs and toolbar detail | 8 decided | dialog `.rc` includes in `resource.rc`, `App.cpp:185-249`, bitmap headers; rows `D-*`, `BM-*` | dialogs, toolbar | 4 h | [T16](tasks/T16.md): 8 wired; the rest decided below |
| 4 | Settings, Messages and Options pages | 2 decided (6 wired) | `MenuPage.rc`, `SystemPage.rc`, `FoldersPage.rc`, `SettingsPage.rc`, `MessagesDialog.rc`; rows `D-*`, `M-OPTIONS` | settings surface, messages | — | [T17](tasks/T17.md): 6 wired; 2 decided below |

Estimates are rough engineering hours including tests and docs, not commitments. Each cluster's DoD is in its task file; the catalog cites the task for each row and `just parity` rejects a terminal row without a decision pointer.

## Navigation decisions (T32/T39)

Read from the pinned upstream `d3296e39e1f1f92c7b41c0c3848e65640428d42d`. T39 supersedes T32's per-item round: every surface below has one verdict, no catalog row changed, and the earlier review's evidence is in [T32](tasks/T32.md).

| Item / row | Upstream evidence | Our seam | Verdict |
|---|---|---|---|
| Address bar Enter (`NAV-ADDRESS-ENTER`) | `PanelFolderChange.cpp:522-530,550-557` | address edit dispatches `NavigatePanel` on Enter | as-is |
| Address ancestor components (`NAV-ADDRESS-ANCESTORS`) | `PanelFolderChange.cpp:627-698,803-821` | combo popup below the field from `core::ancestor_paths`, indented by depth with folder icons (T64) | as-is |
| Documents/Computer/drives/Network combo (`NAV-ADDRESS-DRIVES`) | `PanelFolderChange.cpp:765-796` | Linux home, `/`, `/mnt`/`/media`/`/net` children and cifs/nfs mounts from `/proc/mounts` are listed and navigable; Windows Shell namespaces and drive letters are still not faked (T64) | intentional difference (Windows Shell/drive letters) |
| Parent / Up One Level (`M-OPEN-PARENT-FOLDER`, `K-BACK`) | `PanelFolderChange.cpp:917-996`, `Panel.cpp:729-732`, `PanelKey.cpp:260-262` | Backspace and `..` dispatch `NavigatePanel`; T27 effect pin | as-is |
| `..` row in the root folder | `PanelItems.cpp:578` | `panel.rs::show` requires `parent_path(&panel.path).is_some()` | as-is (T39 fixed gap) |
| Root folder (`M-OPEN-ROOT-FOLDER`) | `PanelFolderChange.cpp:1025-1041` | our root is `/`, not the Windows Computer namespace | intentional difference (T32 adaptation) |
| Close one level / leave a virtual folder | `PanelFolderChange.cpp:999-1014` | `Panel::leave_archive` clears the frame | as-is |
| Flat view disk/archive flags (`M-VIEW-FLAT-VIEW`) | `PanelFolderChange.cpp:999-1013`, `MyLoadMenu.cpp:431,890` | one per-panel flag; refused inside a virtual folder | intentional difference (two upstream flags not expressible) |
| Fast-folder bookmarks (`NAV-BOOKMARK-SET`, `NAV-BOOKMARK-OPEN`) | `PanelFolderChange.cpp:335-343`, `PanelKey.cpp:53-68`, `MyLoadMenu.cpp:508-546` | ten session slots; registry persistence absent | as-is behavior, session-only storage |
| Favorites persistence (`M-FAVORITES-DYNAMIC`) | `MyLoadMenu.cpp:190`, `PanelFolderChange.cpp:335-343` | in-memory favorites and FastFolders | session-only (T32) |
| Tab panel focus (`NAV-TAB-FOCUS`) | `PanelKey.cpp:41-45`, `App.cpp:42-47` | `FocusPanel` only with two panels | as-is |
| Alt+F1/F2 address focus (`NAV-ADDRESS-FOCUS`) | `PanelKey.cpp:70-76`, `App.cpp:49-57` | both keys request the address field | as-is |
| Alt+Left/Right other-panel navigation | `App.cpp:858-911` | `NavigateOtherPanel` follows the focused folder or `..` | as-is |
| Folders History (`M-FOLDERS-HISTORY`, `K-F12`, entry deletion) | `PanelFolderChange.cpp:406-411,866-890` | session history with a Delete button; T27/T33 pins | as-is; modal dismissal differs ([T33](tasks/T33.md)) |
| Mount an archive as a folder (`NAV-VIRTUAL-FOLDER`) | `PanelFolderChange.cpp:76-128,266-269` | per-panel mount worker; core real-7zz effect pin | as-is |
| Nested archives (`NAV-NESTED-ARCHIVE`) | `PanelFolderChange.cpp:999-1014` | nested frame with temp extraction and cleanup | as-is |
| Folder-tree expansion (our extension) | no tree pane in `CPP/7zip/UI/FileManager`; nearest binding is `IFolder.h::BindToFolder` | lazy children through the panel lister; T39 hides dot-directories by default; off by default, toggled by `View > Show folder tree` or Ctrl+B, F9 stays dual-panel | intentional difference (T11 decision, T50) |
| Show ".." item setting | `SettingsPage2.rc:10`, `RegistryUtils.cpp:27,123,136,154`, `App.cpp:99`, `PanelItems.cpp:578` | `ViewOptions::show_dots` with the root-folder exception | as-is (T56: default off as upstream's `ShowDots = false`; toggle restores the row and keyboard focus) |
| Show/hide hidden files | `SettingsPage2.rc:8-19` (`:17` only "Show system &menu"), `RegistryUtils.h:19-30`; no `FILE_ATTRIBUTE_HIDDEN` filter in FileManager | pure `core::visible_entries` filter, default off, Ctrl+H and View menu, real folders only | deliberate extension ([T39](tasks/T39.md)) |
| Open Outside (`M-OPEN-OUTSIDE`, `CTX-OPEN-OUTSIDE`) | `MyLoadMenu.cpp:755`, `App.h:123` | [T52](tasks/T52.md) wires the configured external-tool provider | wired; Windows shell opener itself absent |
| Drive-letter keys (`K-DIVIDE`, `K-OEM-5`) | `PanelKey.cpp:265-274` (handler commented out upstream) | no key bound | decided gap |
| Auto Refresh (`M-VIEW-AUTO-REFRESH`) | `MyLoadMenu.cpp:436,890` (native refresh timer) | explicit Ctrl+R only | decided gap |

## Context-menu decisions (T31/T52)

Upstream builds the panel popup from the File menu at `CPP/7zip/UI/FileManager/PanelMenu.cpp:1083-1160` (`programMenu=false` at `:1140`, dispatch at `:1157`) and `MyLoadMenu.cpp::CFileMenu::Load` (588-739); captions and IDs come from `resource.rc:37-78`. T52 closed the entries that became feasible; details and test names are in its task file.

| Upstream entry | Source | Decision |
|---|---|---|
| Open / Open Inside | `resource.rc:37-38` | wired by T13 (`CTX-OPEN`, `CTX-OPEN-INSIDE`) |
| Open Inside `*` / `#` | `resource.rc:39-40`, `MyLoadMenu.cpp:752-753` | gap: no wildcard or parser-named mount command |
| Open Outside | `resource.rc:41`, `MyLoadMenu.cpp:755` | wired by T52 through the external-tool provider |
| View / Edit (F3/F4) | `resource.rc:42-43`, `PanelKey.cpp:114,123` | wired by T52 through `ExternalToolProvider` |
| Rename | `resource.rc:45`, `MyLoadMenu.cpp:758` | wired by T31 to the F2 `FsOp::Rename` worker |
| Copy To / Move To / Delete / Properties | `resource.rc:46-48,53` | wired by T13 |
| Split file... / Combine files... | `resource.rc:50-51`, `MyLoadMenu.cpp:783-784`, `PanelSplitFile.cpp:242,433` | wired by T52 as native `core::fsops` split/combine byte-chunk operations (7zz `-v` splits archives only) |
| CRC (eleven algorithms) | `resource.rc:56-68`, `MyLoadMenu.cpp:763-774` | wired by T31 to the T26 checksum pipeline |
| Diff | `resource.rc:70`, `MyLoadMenu.cpp:775` | wired by T52's external-tool provider where configured |
| Create Folder / Create File | `resource.rc:72-73` | wired by T13/T31 |
| Comment... | `resource.rc:54`, `PanelOperations.cpp:487` | intentional-diff: no 7zz comment switch |
| Link... / Alternate streams | `resource.rc:75-76` | intentional-diff: NTFS reparse points and ADS |
| Exit | `resource.rc:78`, `MyLoadMenu.cpp:611` | non-applicable: skipped for `programMenu=false` |

Dynamic Shell verbs (`PanelMenu.cpp:688-746`, query at `:743`), 7-Zip verbs (`PanelMenu.cpp:792-850`, query at `:824`) and version-control verbs (`MyLoadMenu.cpp:572-577,700-731`) stay cited limitations: they depend on selected names and registry state. The column-header popup is T23's `CTX-COLUMNS` (`PanelMenu.cpp:1085-1089`, `PanelItems.cpp:1396-1443`). T80 makes the whole row the file-menu target and right-clicks select the row under the pointer (`Panel.cpp:149`, `PanelMenu.cpp:1105-1106,1134-1147`); the header keeps its own popup and empty space opens no file menu, so no catalog row or count changed. T83 caps these popups, the column menu and the address combo to the viewport with a scrolling `egui::ScrollArea::vertical().max_height(...)` while egui flips placement (`popup.rs:522-540`); T64's below-field anchor and T76's header geometry stay pinned, and no catalog row, count or caption changed.

## Settings, dialog and engine decisions

- **System / Menu / Edit pages** (`D-SYSTEMPAGE`, `D-MENUPAGE`, `D-EDITPAGE`): `SystemPage.cpp:156-224` and `MenuPage.cpp:132-183` need Windows registry/shell state; `EditPage2.rc:3-13` configures external executables. Absent with citations ([T17](tasks/T17.md)/[T16](tasks/T16.md)); F3/F4/Diff are now bound to configured tools by T52/G6.
- **Split and related strings**: `M-SPLIT` keeps its citation — `PanelSplitFile.cpp:242` splits raw files in-process while `7zz 26.06 -v` splits archives built by `a`; T52 implements the native operation. `S-SPLIT-CONFIRM-TITLE`/`S-SPLIT-VOL-MUST-BE-SMALLER` (`resource.rc:259,261`) render with that operation. `M-COMBINE` is native too (T52).
- **Messages trigger**: upstream opens `MessagesDialog.rc:7-13` from the drag-and-drop COM message collection (`PanelDrag.cpp:1786-1790`); here Tools opens it over real operation errors. The trigger is a documented extension ([T17](tasks/T17.md)).
- **Captions**: upstream strings are used verbatim minus `&`/`\t` — `IDS_SELECT_MASK "Mask:"` (`resource.rc:240`), `IDS_SELECT`/`IDS_DESELECT` (`:238-239`), `IDS_FOLDERS_HISTORY` (`:243`), `IDS_ERROR_RENAMING` (`:213`), `IDS_CANNOT_CREATE_FOLDER` (`CPP/7zip/UI/GUI/Extract.rc:8`). Rename dialog, About body and Favorites status strings are this build's own UI (upstream renames in place at `PanelOperations.cpp:478`).
- **Unbound menu/key rows**: `M-CLOSE` is a window-manager close; `M-OPEN-INSIDE-ONE`/`PARSER` call `OpenItemInside("*"/"#")` with no mount command; `M-OPEN-OUTSIDE` is covered by T52. `K-INSERT` Ctrl/Shift variants need the Windows HDROP clipboard (`PanelKey.cpp:176-185`), numpad `*` has no egui `Key::Multiply`, `K-SHIFT` resets a native marker, `K-DIVIDE`/`K-OEM-5` are commented out upstream, and `K-DELETE-2` duplicates the wired VK_DELETE. No key dispatches an action that does not exist.
- **Time display**: `M-VIEW-TIME-UTC` (`MyLoadMenu.cpp:503`) stays a cited difference — local time only; NTFS/NS needs sub-second metadata the 7zz text listing lacks. DAY/MIN/SEC are wired by T25 (`PropVariantConv.h:12-17`).
- **Engine rows**: T18 effect-pins `b`, `d`, `h`, `i`, `rn` and every `-scrc` algorithm in `engine_surface.rs`; T26 adds GUI call sites with kittest dispatch pins only, audited complete by T18b at the T62 split without moving a row. In-archive hashing is refused because `h -scrc` hashes files on disk while upstream hashes in-process (`PanelCrc.cpp:338-425`). `7zz 26.06` accepts `-scrcMD5`, `-scrcSHA3-256`, `-scrcSHA384` and `-scrcSHA512` although `-h` omits them. `CLI-U` is expressed as `a -up…`, and `K-F7` follows the File menu's Create Folder binding (`PanelKey.cpp:27`).

## Explicit decisions (not gaps)

These rows are `intentional-diff`: the difference is understood and cited, so no task is owed.

- **Comment / Combine**: upstream `PanelOperations.cpp:487` and `PanelSplitFile.cpp:433` use in-process archive properties and volume concatenation; `7zz 26.06` has neither a comment switch nor a combine verb. Reopening the CLI decision in `docs/decisions.md` would be required.
- **Checksum captions**: `S-CHECKSUM-CALCULATING`, `S-CHECKSUM-CRC-DATA` and `S-CHECKSUM-INFORMATION` (`resourceGui.rc:11-13`) are wired by T26; the in-process `*_NAMES` variants stay non-applicable. The result window replaces upstream's native message box.
- **Windows-only surfaces**: NTFS alternate streams (`M-ALT-STREAMS`), shell shortcuts (`M-LINK`), Shell context verbs (`CTX-SHELL`), version-control popups (`M-VER-*`), the `UNDER_CE` benchmark item and the PE version resource (`D-MYVERSIONINFO`) have no Linux counterpart (`PanelMenu.cpp:743`, `MyLoadMenu.cpp:574-586`, `resource.h`). Recycle Bin deletion stays a documented permanent-delete deviation (`PanelOperations.cpp`, `SHFileOperation`).
- **Tree / drag-and-drop**: the tree pane is an extension kept by the T11 decision (no tree in 26.06 FileManager), off by default so the list matches upstream's two-panel layout; `View > Show folder tree` (above `Toolbars`) and Ctrl+B toggle it on and off, while F9 stays bound to `IDM_VIEW_TWO_PANELS` (`resource.rc:109`, `PanelKey.cpp:78`) and is never re-bound (T50). OS-level drag-out needs Win32 OLE (`PanelDrag.cpp:1438+`) and winit 0.30.13 has no `start_drag`, so in-app drag-to-extract is the alternative ([T29](tasks/T29.md)); the winit backport/fork is deferred. Drops into the window create an archive through the Add dialog, matching `FM.cpp:1154-1156` / `Panel.cpp:153-154` / `PanelDrag.cpp:2817-2874` ([T29](tasks/T29.md)), and native Wayland delivers no drops on winit 0.30.13.
- **Progress fields**: T36 renders `Files:`/`Errors:` parsed from real 7zz text and the newest streamed line as status; Elapsed, Remaining, Speed, Total size, Processed, Compressed size, Ratio and the progress bar need a 200 ms timer and in-process byte counters absent from the text stream (`ProgressDialog2.cpp:33-39,727-899`, `ProgressDialog2a.rc:46-80`). Pause/Background use a shared flag and Win32 `SetPriorityClass`, with no 7zz protocol.
- **Dialog resizability**: upstream's fixed style is `MY_MODAL_DIALOG_STYLE` (`CPP/7zip/GuiCommon.rc:56`), its resizable style adds `WS_SIZEBOX`/`WS_THICKFRAME` (`:57`), and property pages use `MY_PAGE_STYLE` (`:59,69-70`); the main frame is `WS_OVERLAPPEDWINDOW` (`FM.cpp:292`). Fixed here: About (`AboutDialog.rc:16`), password (`PasswordDialog.rc:11`), both overwrite prompts (`OverwriteDialog.rc:21,66`), Add (`GUI/CompressDialog.rc:58,162`), Extract (`GUI/ExtractDialog.rc:28,78`), Options and its pages (`OptionsDialog.cpp:64`), and the cancel/delete message boxes (`ProgressDialog2.cpp:1260`, `PanelOperations.cpp:247`). Resizable: progress (`FileManager/resource.rc:288` → `ProgressDialog2a.rc:43`), Copy/Move (`CopyDialog.rc:9`), Properties (`ListViewDialog.rc:7`), Combo prompts (`ComboDialog.rc:7`), Folders History (`PanelFolderChange.cpp:866-871`), Messages (`MessagesDialog.rc:7`) and Benchmark (`GUI/BenchmarkDialog.rc:66`). Rename and our CLI-only prompts have no upstream template (`PanelOperations.cpp:478`); the small-screen fixed Benchmark variant (`BenchmarkDialog.cpp:363-366`) stays decided.
- **G5 columns**: Created comes from `fs::Metadata::created` for real folders (`PropertyName.rc:9`) and is blank for archive rows (`7zz -slt` prints no Created); Comment is an archive property (`PropertyName.rc:32`, `OpenArchive.cpp:351`) and stays blank; Folders/Files count real child entries (`FSFolder.cpp:627-628`, `OpenArchive.cpp:348-349`).
- **G6 dialog fields**: Add's Word size (`CompressDialog.rc:80-82`), memory estimates (`:86-91`), SFX (`:117`; no Linux module) and encryption method (`:140-143`; `-mhe` is fixed AES-256) have no 7zz switch or event. Extract's rename-on-extract (`ExtractDialog.rc:35-36`), absolute paths (`Extract.rc:26`; writes outside the guarded destination) and Restore file security (`rc:51-52`; Windows-only) stay absent. Options' System and shell/Zone.Id controls (`SystemPage.rc:7-31`, `MenuPage2.rc:7-14`) are Windows-only.
- **Estimate changes**: an upstream bump changes the denominator, not just the numerator; the monthly report-only freshness job opens one deduplicated investigation issue. An effect test without a catalog row does not move these numbers, and a row cannot become `effect-pinned` unless its cited test exists and carries the row ID.
- **Bottom status bar (T63)**: the thin four-part strip now matches upstream's `CPP/7zip/UI/FileManager/Panel.cpp:578-582` boundaries (220/320/420/rest, left-aligned text, hairline dividers, no frames or path) and its cell contents from `PanelListNotify.cpp:759-828`; the path stays in the title and address row. Keeping our status, error and Wayland-drop diagnostics visible inside the last part is a deliberate extension, not a fifth part; no catalog row or count changed.
- **Address combo (T64)**: the chevron now opens a `CBS_DROPDOWN`-shaped popup below the address field instead of a side panel, with ancestors and real Linux root locations, matching `CPP/7zip/UI/FileManager/Panel.cpp:502-513` and `PanelFolderChange.cpp:627-821`. Favorites/history and the T59 breadcrumb strip are gone from this popup and keep their own surfaces; no fake Windows Shell paths are invented, `NAV-ADDRESS-DRIVES` stays an intentional difference and no catalog row or count changed.
- **Address arrow and bad listing entries (T65)**: the combo arrow is fixed down and the popup fills the address row minus 10 px (`CPP/7zip/UI/FileManager/Panel.cpp:502-513,627,634-635`), and the up action uses a filled parent-folder arrow for `VIEW_PARENTFOLDER`/`kParentFolderID` (`:444-450`). Tree and sidebar chevrons keep their legitimate expand/collapse rotation. A broken symlink no longer aborts a real-folder listing; symlinks are shown with their own timestamps and no borrowed target size, matching upstream's icon-per-row listing (`PanelItems.cpp:857-871`). This changes no parity row or count: `M-OPEN-PARENT-FOLDER`/`K-BACK` keep their existing T27 effect pin and `NAV-ADDRESS-ANCESTORS` keeps T64's content pin; only geometry and per-entry robustness were corrected.
- **Audit follow-up**: `core::fsops::copy_items` still rejects a selected broken symlink (`fs::metadata` follows the target, `fsops.rs:161,239`); that is a per-selection copy error rather than a listing abort and remains a documented limitation, not a T65 change.

## Vertical stack (T73)

Read from the pinned upstream `d3296e3`; `ChangeWindowSize` places the list at `kHeaderSize` with no gap (`Panel.cpp:604-637`) and the native header is inserted into that same list view (`PanelItems.cpp:321-335`). Normalizing the owner's captures by the 24 px upstream address band and our 22 px field / 16 px row pitch, the 19/22 logical px gaps became 4/1 px, with menu→toolbar frames meeting at one boundary and header→rows staying at 0. Not pixel-identical: the remaining 4 px above the address field is egui's toolbar-panel button padding (upstream's rebar bands and list are separate Win32 windows), the shared menu/toolbar boundary can paint two 1 px hairlines, and the flat vector parent arrow still stands in for the commctrl bitmap (`Panel.cpp:444-450`); no catalog row or count changed.

## Column fill invariant (T71)

Read from the pinned upstream `d3296e3`. Native comctl32's divider drag changes only the dragged item's width and shifts later columns with unchanged widths (Wine `05421ef`, `dlls/comctl32/listview/header.c:1827-1849,1962-1984,223-245`, `listview.c:5640-5668,10610-10649`); `PanelItems.cpp:1329-1338` only reads widths and order back for the lazy save, it does not implement resize. Native can leave a bare strip at the right edge (`header.c:627-649,680-691`, `listview.c:10670-10684`); dragging Name smaller previously left its unpainted remainder as such a band (owner screenshot `~/Desktop/Screenshot_20261210_131958.png`). Ours derives Name as `available - sum(widths)`, clamps each column to a 24 px / 60 px floor and makes the last column absorb the opposite delta, so the header fills at any window width and the panel width never follows the sum; a drag clamps when the absorber reaches its 24 px floor. Those floors and the absorber are our deviations from upstream's effective 0 px floor and bare strip. T81 keeps the same geometry while narrow headers, cells and icon labels paint `...` instead of overlapping (Wine `05421ef`, `dlls/comctl32/header.c:393,398`, `dlls/comctl32/listview.c:397-399,4744-4767`: `DT_END_ELLIPSIS` with `DT_LEFT`/`DT_RIGHT`); the full text stays in `WidgetInfo`. No catalog row or count changed.

## Listing supersession, folder totals and navigation frames (T67)

Read from the pinned upstream `d3296e3`. This is a behavior fix with no catalog row re-wiring, so no parity count changed.

| Guard site | Decision | Reason |
|---|---|---|
| `navigate_panel`, `mount_panel_archive`, `toggle_flat_view` | supersede | all three start a new listing of the same panel; upstream rebinds the panel and refreshes the list on navigation (`PanelFolderChange.cpp:76-128,315-334,917-996`), so the newest path wins and the stale receiver is dropped |
| `navigate_within_archive` | supersede before matching | an in-archive move is a local re-filter of the mounted frame; a pending worker must not later overwrite it (`PanelFolderChange.cpp:999-1014`) |
| `open_archive_with_password` | keep | the legacy archive view has one listing slot and its `list_attempt`/password retry depends on that attempt staying alive; the second open is rejected, not superseded |
| `open_add_dialog_for_panel`, `add_panel_to_archive`, `open_extract_dialog_for_names`, `request_copy`, `request_delete`, `show_info`, `request_split`, `request_combine` | keep | each resolves targets from the currently displayed entries (`operated_names`, `info_target`); while a listing is in flight those entries are cleared or belong to the old path, so operating on them would use the wrong files |
| `request_new_folder`, `request_create_file`, `request_selection_dialog` | keep | they act on the displayed folder or the displayed entry set; the pending listing has not confirmed that set yet |

Real-folder totals are bounded per listing at 512 visited nodes (`panel.rs::FOLDER_STAT_BUDGET`): exceeding the budget reports Size/Folders/Files as unknown instead of blocking the top-level result. Upstream leaves those properties unset until `IFolderCalcItemFullSize::CalcItemFullSize` is called for an operated folder (`FSFolder.cpp:557,627-628` unset unless `FolderStat_Defined`; `PanelItems.cpp:1047-1059` calls it only for selected/focused folders), so the listing itself never waits for a recursive walk. Archive folder sizes stay immediate from the mounted entry list (`archive_folder_size`). The address up arrow, dropdown, editable field and the panel's decorative frame/focus box are gone; upstream's rebar band has only its thin horizontal edges (`Panel.cpp:490-530,560-590`), which the `panel_header` separator keeps.

## Icon surfaces (T66)

Read from the pinned upstream `d3296e3`; this is an audit plus one per-row icon restoration, not a parity re-wiring, so no catalog row or count changed.

| Surface | Upstream source | Ours | Verdict |
|---|---|---|---|
| File-list rows (Details) | shell small-icon list on the list view (`Panel.cpp:424-425`) and an `iImage` per inserted item (`PanelItems.cpp:857-871`) | 16 px vector glyph by entry kind/extension, name text at +20 px, 16 px pitch (`chrome::entry_icon`/`icon`, `ui_kit::detail_name_cell`) | intentional difference (no Windows shell/registry icons here); every row has an icon (T66) |
| Split-volume names | dedicated shell icon for `.001`-style extensions (`SysIconUtils.cpp:299-305`) | one `Archive` glyph for digit-only extensions | intentional difference, same category |
| Toolbar buttons | 24x24 `g_ArchiveButtons`/`g_StandardButtons` bitmaps (`App.cpp:185-197`, `resource.rc:170-183`) | upstream BMPs converted to embedded RGBA, pinned at 24x24 (docs/ATTRIBUTION.md) | upstream-derived |
| Tree / sidebar rows | no tree pane in FileManager 26.06 (`CPP/7zip/UI/FileManager`); nearest binding is `IFolder.h::BindToFolder` | `chrome::icon` folder/bookmark/drive/history/open glyphs | ours, extension (T50/T59), already icon-bearing |
| Breadcrumb | no breadcrumb; the address is a combo (`Panel.cpp:502-513`) | removed by T64, no breadcrumb surface | no icon to restore |
| Address row / path-combo entries | combo with a shell folder icon (`Panel.cpp:502-526`, `PanelFolderChange.cpp:627-821`) | folder/drive glyphs in `address_row`/`path_choice` | ours, upstream-shaped layout, already icon-bearing |
| Dialogs | dialog `.rc` templates carry no per-row icons | none | no gap |
| Icon / List view rows | the same shell image list as Details (`Panel.cpp:424-425`, `:46`, `:871-882`) | T66 glyph in every non-details cell: 32px above the label in 80px Large Icons, 16px above the label in 44px Small Icons (9px label), 16px before the label in List; T23 metrics and interactions unchanged | intentional difference (vector categories replace shell bitmaps); no catalog row or count changed (T77) |

The window/taskbar icon is upstream's `IDI_ICON`/`FM.ico` (`resource.rc:164`), converted once to `assets/fm48.rgba` and pinned as 48x48 with 1496 non-transparent pixels; the owner's "project icon" report was the row-icon absence, since this path decoded and applied correctly.

## Interactive column layout (T68)

Read from the pinned upstream `d3296e3`. Resize and reorder are native comctl32 (`App.cpp:80` enables `LVS_EX_HEADERDRAGDROP`; `PanelItems.cpp:1329-1338` reads widths/order back); there is no 7-Zip `HDN_*` handler, no explicit minimum width, and `HDN_DIVIDERDBLCLICK` uses `LVSCW_AUTOSIZE` (longest item value, not header text). Layout is saved lazily per folder type to `HKCU\Software\7-Zip\FM\Columns` (`ViewSettings.cpp:18-77,93-119`).

- **Session-only persistence**: this build keeps `ColumnLayout` (order + per-column width overrides) in each `Panel` (one filesystem, one archive) and in `App` for the legacy archive view, so it survives navigation, archive mount/leave and view switches but not an app restart. eframe 0.38's `persistence` feature is off in `Cargo.toml`: `CreationContext::storage` is `None` and the native integration only creates storage behind that feature (`epi.rs:64`, `native/mod.rs:10`), while enabling it would pull `ron`/`serde` into the manifest and lockfile — a new dependency decision outside T68 (T69 only corrects the stack doc). Saving eagerly on each interaction would also differ from upstream's lazy save.
- **Width source and geometry**: upstream starts at Name 160 / others 100 (`PanelItems.cpp:44-51`); ours starts from the current content-measured widths so the G8 reflow and 1280 px clipping pins stay. T71 makes the total explicit: Name is the remainder column, so `Name + sum(widths) == available` at every width; a divider drag changes only the hit column's width and shifts every later column by that delta with its own width unchanged (Wine `05421ef`, `dlls/comctl32/listview/header.c:1827-1849,1962-1984,223-245`, `listview.c:5640-5668,10610-10649`; 7-Zip `d3296e3` has no `HDN_*`/`HDM_*` handler and `PanelItems.cpp:1329-1338` only reads widths and order back for the lazy save). The last column absorbs the opposite delta and clamps at its 24 px floor so no gap appears, our documented deviation from native's bare right-edge strip (`header.c:627-649,680-691`, `listview.c:10670-10684`); the panel width never follows the sum and Name's own delta is implicit in the remainder, so only the absorber is written. Our 24 px / 60 px floors are extensions (upstream's effective floor is 0, so it can shrink a column to nothing); auto-fit now measures the longest item in the cell's font (monospace for numeric columns) plus 10 px and Name's 20 px icon offset, not the header caption (Wine `05421ef`, `dlls/comctl32/listview.c:8457-8482`, `LVSCW_AUTOSIZE`; T79), applies the same shift and is capped so Name keeps its 60 px floor; the 10 px trailing padding stays against native's 12 px (`TRAILING_LABEL_PADDING`).
- **Safe interaction seam, drop commit and sorting limits (T75/T76)**: headers use stable per-column ids so a drag survives reordering, divider strips use `Sense::click_and_drag()` and do not consume layout width, and no render call lists, blocks or writes files. A header drag records only its source in egui memory until release, then inserts it at the pointer's slot so intervening columns shift right, matching upstream's `LVS_EX_HEADERDRAGDROP` (`App.cpp:80`, `PanelItems.cpp:305-307,1329-1338`); the order and header rects stay put mid-drag instead of restacking under the pointer. Sorting now follows `PanelSort.cpp:14-51,77-81,180-221`, but three upstream details stay gaps: `SortID`/`Ascending` are persisted per folder type in `HKCU\Software\7-Zip\FM\Columns` and shared between panels (`ViewSettings.cpp:18-100`), with hiding the sorted column resetting to Name ascending (`PanelItems.cpp:1440-1444`), while ours keeps per-panel session state; the flat-view `kpidPrefix` tie-break (`PanelSort.cpp:130-140,180-221`) has no `FsEntry` field, so the comparator sees the displayed name with its prefix inline and falls straight to the load index; sub-second timestamps (NTFS/NS levels, `CPP/Windows/PropVariantConv.h:12-17`) cannot come from the 7zz `l -slt` text listing. The sort triangle, locale tables and `parity_<row_id>` tags are unchanged; four `SORT-*` rows are wired with core and kittest pins.

## Consolidation audit (T69)

Read from the pinned upstream `d3296e3`; this is a refactor plus one icon-category alignment, so no catalog row or count changed.

- **Authoritative archive extension set**: `sevenz_fm_core::is_archive_candidate` (`crates/sevenz-fm-core/src/paths.rs:5-16`) now decides both candidate opening and the `chrome::entry_icon` archive glyph. Its set is `7z, zip, rar, tar, gz, tgz, bz2, tbz2, xz, txz, lzma, cab, iso, wim, swm, esd, arj, lzh, lha, z, cpio, rpm, deb, apk, jar, war, ear, xpi, 001`. The display-only digit-only suffix keeps the `Archive` glyph for split volumes (`.002`, `.003`, ...; upstream `SysIconUtils.cpp:299-305`); extensions that only appeared in the hand-rolled icon set (for example `zipx`) now render as the generic file glyph.
- **Investigated, deferred (T70)**: `ScrollArea::show_rows` would virtualize the detail list (`egui/src/containers/scroll_area.rs:1087-1118`) and `egui::Panel::left(...).resizable(true)` would give the folder tree a drag divider (`egui/src/containers/panel.rs:252,325,425`). Both are real egui 0.38 APIs, but each rewrites the current geometry/pin set, so they are queued for the owner's decision instead of being adopted here.
- **Left alone**: `panel.rs::folder_stats` (`panel.rs:47,109`) and `core::flat_entries` (`paths.rs:108-116`) return different shapes (bounded recursive sizes vs a flat path/name list); `app.rs::localized_error` (`app.rs:57-69`) needs typed core errors rather than prefix matching; `flows.rs::parts.sort()` (`flows.rs:657`) is redundant but harmless.

## Address band structure (T72)

Read from the pinned upstream `d3296e3` against the owner's crop of `~/Desktop/Screenshot_20261210_132057.png`; this is a structural fix with no catalog row or count change.

| Divergence | Upstream evidence | Resolution |
|---|---|---|
| Icon had its own allocated box and the path text a dark rounded field, instead of one combo | one `WC_COMBOBOXEXW` with `CBS_DROPDOWN` and the shell small-icon list (`Panel.cpp:502-513`); `LoadFullPathAndShow` sets text and folder `iImage` on that same combo (`PanelFolderChange.cpp:406-514`) | fixed: one 22 px flat field surface holds the icon at its left edge, the 12 px text 2 px after it and the fixed-down chevron at the right; `Frame::NONE` removes the fill and rounding; T64/T65 popup, Enter/up navigation and focus requests stay |
| Separator between parent arrow and field | parent arrow is a `VIEW_PARENTFOLDER` header-toolbar button left of the combo (`Panel.cpp:444-450`); the screenshot shows a thin divider | fixed with egui's vertical `Separator`; the horizontal band edges stay from T67 |
| Blue shell folder bitmap and green up-arrow bitmap | combo image comes from `Shell_Get_SysImageList_smallIcons(true)` (`Panel.cpp:511`); the arrow button uses `HINST_COMMCTRL`/`IDB_VIEW_SMALL_COLOR` (`Panel.cpp:449-456`) | documented difference: Windows shell/commctrl bitmaps and their colors have no Linux source, so the existing vector folder glyph and filled parent arrow stay; no color guessed |
| Native combo font metrics and DPI scaling | no explicit font is set on the combo (`Panel.cpp:502-513`), so it uses Windows UI font metrics | documented difference: a 12 px proportional font approximates the screenshot's smaller text; no pixel-identity claim |
| Rebar band borders (`WS_BORDER`/`RBS_BANDBORDERS`) | `Panel.cpp:460-476,542-572` | fixed structurally with the thin separator plus the T67 horizontal edges, not pixel-identical to Win32 rebar painting |

## Deferred API adoptions (rechecked after T73)
`ScrollArea::show_rows` (`egui/src/containers/scroll_area.rs:1087-1118`) is deferred: T73's header now sits inside the list with 0.5 px grid and 1 px gap pins, so hoisting it and adding per-cell ids for stable auto-ids is a behavior change, not cleanup. egui's native `Separator` has no stroke setter and defaults to 6 px (`widgets/separator.rs:47-108`), so T73's themed 1 px lines stay. `Panel::left` resizable, `consume_key`, `App::logic`, `Modal`, `ComboBox` and header DnD reorder remain deferred with reasons in `docs/tasks/T70.md`. The one adopted API is texture ownership: `Context::load_texture_cached` (`egui/src/context.rs:2871`) and `Image::paint_at` (`egui/src/widgets/image.rs:382`) replaced the toolbar's `Icons` slots with no pixel, caption or row change (T70).
