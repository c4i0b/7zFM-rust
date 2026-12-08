# Upstream parity assessment (live)

<!-- parity-counts: applicable=236; catalogued=0; wired=124; effect-pinned=37; intentional-diff=13; gap=62; total=502 -->

This is the authoritative assessment of how closely this build matches the original 7zFM. It is derived from the pinned upstream source, not from resemblance or memory. Upstream: ip7z/7zip commit `d3296e39e1f1f92c7b41c0c3848e65640428d42d` (tag 26.06). Engine: 7zz 26.06, the version in the Containerfile ARG. The source of truth for each item is `parity/catalog.toml`; `docs/parity-checklist.md` is generated from it and checked in CI.

## Denominator and reading the numbers

The catalog has **502 rows**, one per upstream item extracted from `resource.rc`, `resource.h`, the included dialog `.rc` files, `CPP/7zip/UI/FileManager` C++ sources, the toolbar/bitmap resources and `7zz -h`, plus the statically enumerable panel-context-menu entries curated from those same sources. **236 rows are applicable** to this build's Linux/CLI scope; this is the denominator for every percentage below. A row is `wired` when a command or widget exists, `effect-pinned` when a real integration test asserts the effect, `intentional-diff` when the deviation is decided and cited, and `gap` when no implementation exists. `wired` is an upper bound, never a pass: it says the surface exists, not that it behaves like upstream.

| Measure | Count | Denominator | Percentage |
| Wired | 124 | 236 | 52.5% |
| Effect-pinned | 37 | 236 | 15.7% |
| Wired or effect-pinned (upper bound) | 161 | 236 | 68.2% |
| Intentional difference | 13 | 236 | 5.5% |
| Gap | 62 | 236 | 26.3% |
| Catalogued but untriaged | 0 | 236 | 0.0% |
| Not applicable (excluded from denominator) | 266 | 502 | — |
The 37 effect-pinned rows are split across dialogs (2), CLI commands (10), CLI switches (12) and file-manager menus (13): the add/extract/list/test pipeline and the switch map, including password, overwrite, split, solid, level, method, threads, dictionary, `-spd` and `--`, plus benchmark, delete/rename in an archive, hash algorithms and format info from T18. They are effect-tested against 7zz 26.06 in the core integration suite; each cited test name carries the catalog row ID and CI checks the name against `cargo test -- --list`. The T18 commands are core builders and runners only; their GUI call sites stay a documented follow-up (tasks.md T18b).

## Dimensions

Weights are judgments about what matters for an exact replica of the file manager, not measurements. "Was" is the pre-T11 estimate recorded in the old feature inventory and task prose, before any row-level comparison; it is shown to make the change in confidence explicit, not as evidence. "Measured" is the current catalog count over the 236-row denominator. "Ceiling" is optimistic: every wired row eventually gains an effect test and none of its behavior changes.

| Dimension | Weight | Was (estimate) | Measured now | Ceiling if wired rows are pinned | Evidence |
|---|---:|---|---|---|---|
| File-manager menus, keys, panel behavior and context menu | 35% | "~most browsing behavior replicated" | 53 wired + 13 effect-pinned of 111 applicable (59.5%); 38 gap, 7 intentional-diff | 59.5% | `resource.rc` menu tree, `PanelKey.cpp`, `MyLoadMenu.cpp`, `FM.cpp:129`, `PanelMenu.cpp:1083-1160`; rows `M-*`, `K-*`, `CFG-*`, `CTX-*`; UI dispatch tests |
| File-manager menus, keys and panel behavior | 35% | "~most browsing behavior replicated" | 46 wired + 13 effect-pinned of 101 applicable (58.4%); 36 gap, 6 intentional-diff (keyboard area: 10 wired, 11 gap, 3 intentional-diff of 24) | 58.4% | `resource.rc` menu tree, `PanelKey.cpp`, `MyLoadMenu.cpp`; rows `M-*`, `K-*`, `CFG-*`; UI dispatch tests and the core hash/benchmark effects |
| Dialogs and their exact strings/order | 20% | "upstream-shaped dialogs replicated" | 5 wired + 2 effect-pinned of 21 (33.3%); 11 gap, 3 intentional-diff | 33.3% | dialog `.rc` includes in `resource.rc`, `PasswordDialog.cpp`, `OverwriteDialog.cpp`, `CopyDialog.cpp`; rows `D-*` |
| Toolbar, bitmaps and spacing | 10% | "icons and order match" | 10 wired of 14 (71.4%); 4 gap | 71.4% | `App.cpp:185-197` button tables, `resource.rc` bitmaps; rows `TB-*`, `BM-*`, `CFG-TOOLBAR-SPACING` |
| Strings and exact captions | 10% | "all labels translated through the table" | 56 wired of 65 (86.2%); 7 gap, 2 intentional-diff | 86.2% | `STRINGTABLE` in upstream `.rc` files, `sevenz-fm-core::i18n`; rows `S-*` |
| Engine commands and switches | 20% | "add/extract/list/test switch map effect-tested" | 22 effect-pinned of 23 (95.7%); 0 gap, 1 intentional-diff | 95.7% | `7zz -h` 26.06, core integration suites; rows `CLI-*` |
| Visual layout and icon metrics | 5% | "24x24 icons and order match" | numeric icon and `Rect` assertions pass; no image baseline and no Windows frame comparison | numeric only | `toolbar_renders_upstream_icons_for_add_extract_and_test_in_order_t11_bm_add2_t11_bm_extract2_t11_bm_test2`, `toolbar_button_rect_gaps_are_numeric_t11_tb_add_t11_tb_extract_t11_tb_test_t11_cfg_toolbar_spacing` |

Weighted exact-replica estimate, using the measured column and treating `wired` as half credit because it lacks effect evidence (and the visual dimension as half credit because only numeric assertions exist): about **45%** of the intended target. Counting wiring as full credit raises that to about **67%**; both numbers use the same 236-item denominator. Neither is a claim of replication: the honest claim is 37 effect-pinned rows (15.7% of applicable), 124 wired rows (52.5%), 62 gaps (26.3%) and 13 intentional differences (5.5%).

## Owner-observed divergences, resolved

- **Default panel count — now a match, not a divergence.** Upstream opens with **one** panel (`CPP/7zip/UI/FileManager/FM.cpp:129` sets `kNumDefaultPanels = 1`; `FM.cpp:315-326` applies the default when no saved window info exists and clamps an invalid saved count). T15 changed `App::empty` in `crates/sevenz-fm/src/lib.rs` to start one panel and pinned it with `fresh_app_starts_with_one_panel_t11_cfg_panel_default`; F9 still toggles to dual and back (`f9_toggles_between_dual_and_single_panel_t11_m_view_two_panels`). Row `CFG-PANEL-DEFAULT` moved from `gap` to `wired` with the owner decision in docs/decisions.md.
- **Right-click context menu — File subset now wired.** Upstream builds a panel popup in `PanelMenu.cpp:1083-1160` from the File menu via `MyLoadMenu.cpp::CFileMenu::Load` (588-739), plus 7-Zip verbs (`PanelMenu.cpp:824`) and Windows Shell verbs (`PanelMenu.cpp:743`). T13 wired Open, Open Inside, Copy To, Move To, Delete, Properties and Create Folder to their existing registry commands with kittest dispatch pins; upstream-only entries with no command here (View/Edit, Rename, CRC, Split/Combine, Comment, Create File, Link) are absent rather than disabled. 7-Zip verbs (`CTX-7Z`) and the column-header menu (`CTX-COLUMNS`) stay gaps: the former needs shell/registry state, the latter needs column-visibility state this build does not have. Shell verbs (`CTX-SHELL`) stay `intentional-diff`. The limitation is recorded in features.md.
- **Toolbar icons and spacing.** Upstream bitmaps `Add2.bmp`, `Extract2.bmp`, `Test2.bmp` are 24x24 (BMP header) and the embedded RGBA assets here are 24x24 with a numeric pin. The difference is not bitmap size but metrics: upstream `App.cpp:226-249` loads bitmaps into a native image list with a magenta mask and lets the Windows toolbar size itself; this build uses `egui::Button::image_and_text` with egui's default spacing. Measured in the pinned container: 8 logical px between the Add/Extract and Extract/Test label rects, equal within 0.5 px. Recorded as `CFG-TOOLBAR-SPACING` and task T16.
- **Missing menu items.** The upstream `IDM_MENU` tree has 83 menu rows. T14 added the View, Favorites and Help bars and the wired Edit/File actions (rename, select/deselect by mask and type, Deselect All, refresh, folders history, flat view, List/Details, Open Root Folder, Up One Level); `menu_bar_renders_every_upstream_menu_bar_t11_m_file_t11_m_edit_t11_m_tools_t11_m_view_t11_m_favorites_t11_m_help` pins the six bars. File > Split is a raw-file in-process split with no 7zz verb (docs/gaps.md), Combine/Comment stay cited intentional differences, Link/Comment/Diff and Options remain T17, and the icon-view modes, toolbar visibility toggles, UTC time and sort-by-type/unsorted rows stay gaps with citations. Benchmark and the CRC/hash entries have core commands with real-7zz effects from T18 (GUI call sites tracked as T18b).

The two previously open owner decisions were revisited with this comparison:

- **Tree pane.** Upstream 26.06 has no tree pane in `CPP/7zip/UI/FileManager` (the named `TreeView.cpp`/`PanelTree.cpp` files do not exist there); the pane is this build's extension. Decision for the as-is release: keep it, because removing a working navigation surface is a feature change outside this audit. Recorded in `docs/decisions.md` with the source search.
- **Dual browsing model (F2).** Upstream `App.cpp`/`Panel.cpp` model is one browsing surface per panel, with an archive opened inside the panel (`PanelItemOpen.cpp`). This build keeps a legacy archive view beside the panels; T7 routed panel Add/Extract through the same op pipeline but Test still runs on the legacy view. Decision: keep the archive view as the archive-work surface for the as-is release and defer unification to a post-release task with its own DoD. Recorded in `docs/decisions.md`.

## Not compared

- Dynamic Windows Shell and 7-Zip context-menu verb contents, favorites entries and version-control popups: they depend on shell registry state and cannot be enumerated from the pinned source alone.
- Upstream's own C++ test suite: only the official 7zz 26.06 CLI is the behavioral oracle here; no clean-room observation of the Windows GUI was used.
- Native-toolbar pixel metrics and Windows common-control layout under a real Windows session: the wine GUI-start limitation (T9c) prevents a frame; numeric `Rect` assertions are the floor.
- Cross-machine font rasterization and image baselines: no image snapshot is used, so no baseline acceptance or unstable-region masking applies.
- Dialog control-level IDs and child-widget order beyond the catalogued dialog resources and the strings extracted from upstream `.rc` files.
- `en.ttt`: absent from ip7z/7zip 26.06, so no upstream numeric string table was available to diff against the compiled locale tables.
- Runtime performance, memory use, thread affinity, Recycle Bin behavior, NTFS alternate streams, Explorer/plugin integration and packaging/installer equivalence.

## Revision history

- 2026-12-08 (T14): wired 24 menu/accelerator rows from the upstream `IDM_MENU`, `PanelKey.cpp` and `MyLoadMenu.cpp`: View/Favorites/Help bars, F2 rename, F12 folders history, refresh, select/deselect by mask and type, flat view, List/Details, root/parent navigation and Up/Down focus keys. Upstream-exact captions were adopted where `.rc`/`.cpp` defines them (`IDS_SELECT_MASK "Mask:"` at `resource.rc:240`, menu captions at `resource.rc:45,73,89-93,98-101,108,124-126,134-136,154-159`); the remaining rows carry decisions in docs/gaps.md. Counts 100→124 wired, 86→62 gaps, same 236-item denominator.
- 2026-12-08 (T18): engine command and switch surface — benchmark, delete/rename in an archive, all `-scrc` hash algorithms and format info gain core builders/runners and real-7zz 26.06 effect tests; combine, comment, external viewer/editor F3/F4 and upstream GUI-only strings become cited intentional differences. Measured 37 effect-pinned (16.2%), 92 wired (40.2%), 87 gaps (38.0%), 13 intentional differences (5.7%).
- 2026-12-08 (commit 7df315b): first source-derived catalog, 495 rows / 229 applicable. Measured 19 effect-pinned (8.3%), 92 wired (40.2%), 111 gaps (48.5%), 7 intentional differences (3.1%). Replaced the pre-T11 prose estimates recorded in the "Was" column.
- 2026-12-08 (T15): closed `CFG-PANEL-DEFAULT` by matching upstream's one-panel startup; 92→93 wired, 111→110 gaps, same 229-item denominator. The kittest pin names the upstream source line in the catalog decision.
- 2026-12-08 (T13): wired seven statically enumerable panel-context-menu entries; seven new `CTX-*` rows carry `gap → wired` history with kittest dispatch pins and upstream source citations. Denominator 229→236, wired 93→100; the two dynamic rows stay gaps with the limitation cited.
