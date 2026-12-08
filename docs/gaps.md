# Parity gaps (live)

Ranked work list derived from `parity/catalog.toml`; every applicable row whose status is `gap` carries a decision pointer to one task below. Counts use the same applicable denominator as `docs/parity.md`: **229 items, 110 gaps (48.0%)**. This file is an assessment, not a promise to implement: no gap is closed by resemblance, only by an upstream-cited change with a test.

## Ranked work

| Rank | Gap cluster | Rows | Evidence | Affected surface | Estimate | Tracking task |
|---:|---|---:|---|---|---:|---|
| 1 | Right-click context menu absent | 2 | `PanelMenu.cpp:1083-1160` builds the popup from the File menu via `MyLoadMenu.cpp:588-739`; verbs at `PanelMenu.cpp:743,824` | panel list widget, command dispatch | 8 h | T13 |
| 2 | Missing menus, accelerators and panel keys | 60 | `resource.rc` `IDM_MENU` tree, `resource.h`, `PanelKey.cpp`, `MyLoadMenu.cpp`; rows `M-*`, `K-*`, `A-*`, `S-ERROR-RENAMING`, `S-FOLDERS-HISTORY` | menu bar, keyboard bindings | 16 h | T14 |
| 3 | Missing dialogs and toolbar detail | 16 | dialog `.rc` includes in `resource.rc`, `App.cpp:185-249`, bitmap headers; rows `D-*`, `BM-*`, `CFG-TOOLBAR-SPACING` | dialogs, toolbar | 10 h | T16 |
| 4 | Engine commands and switches not exposed | 24 | `7zz -h` 26.06; upstream File menu hash/CRC/split/comment entries; rows `CLI-*`, `M-CRC*`, `M-HASH-ALL` | core command builders, GUI actions | 12 h | T18 |
| 5 | Settings, Messages and Options pages | 8 | `resource.rc` includes `MenuPage.rc`, `SystemPage.rc`, `FoldersPage.rc`, `SettingsPage.rc`, `MessagesDialog.rc`; rows `D-*`, `M-OPTIONS` | settings surface, messages | 16 h | T17 |
| 6 | Task-label names in tests (bookkeeping, owner follow-up) | — | `#[test]` names carrying `t11` tags added by the parity catalog, plus other unclear names | test names only | 2 h | T12 |

Estimates are rough engineering hours including tests and docs, not commitments. Each cluster's DoD is in the named task block in `docs/tasks.md`. The parity catalog cites the task for every individual row; `just parity` rejects a terminal row without a decision pointer. The former rank 1 gap (`CFG-PANEL-DEFAULT`) closed in T15: this build now starts with one panel as upstream does (`CPP/7zip/UI/FileManager/FM.cpp:129`, applied at `FM.cpp:315-326`), with the kittest pin and owner decision recorded in the catalog row and docs/decisions.md.

## Explicit decisions (not gaps)

These rows are `intentional-diff`: the difference is understood and cited, so no task is owed. See the anchors referenced from the catalog.

### Windows-only

- NTFS alternate streams (`M-ALT-STREAMS`), shell shortcuts (`M-LINK`), Shell context verbs (`CTX-SHELL`), version-control popups (`M-VER-*`), the `UNDER_CE` benchmark item and the PE version resource (`D-MYVERSIONINFO`): upstream integrates with Win32/Shell/registry state that has no Linux counterpart. Sources: `PanelMenu.cpp:743`, `MyLoadMenu.cpp:574-586`, `resource.h`, `resource.rc`. The native folder picker replaces the Windows custom browse dialogs (`D-BROWSEDIALOG*`).
- Recycle Bin deletion is already documented as a deliberate permanent-delete deviation in `docs/features.md` (upstream `PanelOperations.cpp` uses `SHFileOperation`).

### Timestamp display

- `M-VIEW-TIME-UTC` is a runtime-added UTC checkbox (`MyLoadMenu.cpp:503`). This build formats local time (`sevenz-fm-core::model::format_modified`); adding a UTC toggle is a task, not an audit fix.

### Other cited differences

- `CLI-U`: the four upstream update modes are expressed as `a -up…` and are effect-pinned in the core suite; there is no separate `7zz u` command in this build.
- `K-F7`: upstream `PanelKey.cpp:27` maps panel F7 to unsorted sort while the File menu maps F7 to Create Folder; this build follows the File menu binding.
- The tree pane is an extension, not a missing upstream item: `CPP/7zip/UI/FileManager` has no tree pane in 26.06. It is kept for the as-is release by the decision in `docs/decisions.md`.

## What would change the estimate

An upstream bump changes the denominator, not just the numerator: the monthly report-only freshness job detects a new tag or moved pin and opens one deduplicated investigation issue. An effect test added without a catalog row does not move these numbers; a row cannot become `effect-pinned` unless its cited test exists and carries the row ID.
