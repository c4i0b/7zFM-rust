# Tasks (live) — Short index of the delegation queue. Each row links to one file holding the full task: title, status, purpose, scope, dependencies, DoD and landing note. The eight AUDIT-* rows are the backlog findings that had no numeric ID; no source block was dropped. Workflow rules and worktree/gate conventions live in docs/development.md, Development workflow.
| ID | Title | Status | Priority | Task |
|---|---|---|---|---|
| O1 | pre-commit gate freshness marker | done | — | [O1](tasks/O1.md) |
| T1 | progress and cancel UI | done | — | [T1](tasks/T1.md) |
| T2 | test operation UI | done | — | [T2](tasks/T2.md) |
| R1 | effect-verify the add-dialog switches | done | — | [R1](tasks/R1.md) |
| T3 | shell layout — menu bar, toolbar with icons, status bar | done | — | [T3](tasks/T3.md) |
| T4 | panel component — dual panels, filesystem browsing | done | — | [T4](tasks/T4.md) |
| R2 | password prompt for encrypted archives | done | — | [R2](tasks/R2.md) |
| T4b | panel tree pane | done | — | [T4b](tasks/T4b.md) |
| T5 | virtual folder navigation into archives | done | — | [T5](tasks/T5.md) |
| R3 | overwrite dialog for extraction | done | — | [R3](tasks/R3.md) |
| T6 | panel operations — Copy, Move, Delete, Info + dialogs | done | — | [T6](tasks/T6.md) |
| R4 | archive path safety (BUG, do first) | done | — | [R4](tasks/R4.md) |
| R5 | test pyramid cleanup — remove duplicate pins, move pure checks down | done | — | [R5](tasks/R5.md) |
| R7 | core modularity — split lib.rs, ExtractOptions, move path helpers | done | — | [R7](tasks/R7.md) |
| R6 | move the pure panel/domain model into core, unit-pin it, harden the seams | done | — | [R6](tasks/R6.md) |
| R8 | one op slot + unified retry state | done | — | [R8](tasks/R8.md) |
| R9 | encode the anti-recurrence rules in the docs | done | — | [R9](tasks/R9.md) |
| AUDIT-1 | Promised behaviors with no pin (owner: the task that owns the surface) | finding | — | [AUDIT-1](tasks/AUDIT-1.md) |
| AUDIT-2 | Error paths with no pin (owner: R6 for core, R8 for GUI) | finding | — | [AUDIT-2](tasks/AUDIT-2.md) |
| AUDIT-3 | Adapters that must gain a cheap pin (owner: R6 for the remaining items) | finding | — | [AUDIT-3](tasks/AUDIT-3.md) |
| AUDIT-4 | Fixture discipline (owner: R5; closed) | finding | — | [AUDIT-4](tasks/AUDIT-4.md) |
| AUDIT-5 | Tooling gap found by the T9 validator (owner: before T10) | finding | — | [AUDIT-5](tasks/AUDIT-5.md) |
| AUDIT-6 | Owner decision: tree pane extension vs strict parity (resolved by T11) | finding | — | [AUDIT-6](tasks/AUDIT-6.md) |
| AUDIT-7 | Owner decision: the dual browsing model (F2, resolved for the as-is release by T11) | finding | — | [AUDIT-7](tasks/AUDIT-7.md) |
| AUDIT-8 | Explicit non-goals (the audits say leave alone; do not churn) | finding | — | [AUDIT-8](tasks/AUDIT-8.md) |
| T7 | archive flows through the panels — Add/Extract with dialogs | done | — | [T7](tasks/T7.md) |
| T8 | language switch — EN, pt-BR, es, zh-CN, ru, de, fr | done | — | [T8](tasks/T8.md) |
| T9 | Windows port | done | — | [T9](tasks/T9.md) |
| T9a | Linux runtime smoke + distrobox | done | — | [T9a](tasks/T9a.md) |
| T9b | Windows runtime smoke via wine (acceptance for T9) | done | — | [T9b](tasks/T9b.md) |
| T9c | GUI startup under wine (follow-up from T9b) | done | — | [T9c](tasks/T9c.md) |
| T9d | Windows CI setup fails to parse install-7zz-windows.ps1 | done | — | [T9d](tasks/T9d.md) |
| T11 | upstream parity comparison — exact-replica audit, generated and CI-enforced | done | — | [T11](tasks/T11.md) |
| T19 | gate-freshness test must not inherit Git env | done | — | [T19](tasks/T19.md) |
| T12 | test-name cleanup (owner follow-up, bookkeeping) | done | — | [T12](tasks/T12.md) |
| T22 | Windows UI path-neutral assertions (bookkeeping, owner follow-up) | done | — | [T22](tasks/T22.md) |
| T13 | upstream panel context menu | done | — | [T13](tasks/T13.md) |
| T14 | menu and accelerator parity | done | — | [T14](tasks/T14.md) |
| T15 | default panel count | done | — | [T15](tasks/T15.md) |
| T16 | dialog and toolbar detail parity | done | — | [T16](tasks/T16.md) |
| T17 | settings and Messages pages | done | — | [T17](tasks/T17.md) |
| T18 | engine command and switch surface | done | — | [T18](tasks/T18.md) |
| T18b | GUI call sites for the new engine commands | done | — | [T18b](tasks/T18b.md) |
| T20 | tools-test must use the shell declared by each test script | done | — | [T20](tasks/T20.md) |
| T21 | panel archive flow tests must assert platform-shaped paths | done | — | [T21](tasks/T21.md) |
| T10 | as-is release | done | — | [T10](tasks/T10.md) |
| T23 | View modes, toolbar toggles and column visibility (P1) | done | P1 | [T23](tasks/T23.md) |
| T24 | Keyboard navigation and selection bindings (P1, after T23) | done | P1 | [T24](tasks/T24.md) |
| T25 | Settings, time, temp and stranded strings (P2) | done | P2 | [T25](tasks/T25.md) |
| T26 | GUI surface for effect-tested engine commands (P2, after T18b) | done | P2 | [T26](tasks/T26.md) |
| T27 | wired → effect-pinned conversion (P1, after the UI gaps) | done | P1 | [T27](tasks/T27.md) |
| T28 | Windows second plan (P3, never before the Linux release) | done | P3 | [T28](tasks/T28.md) |
| T29 | drag-and-drop semantics and Wayland/XWayland (P1, after T24) | done | P1 | [T29](tasks/T29.md) |
| T30 | Dialog resizability parity (P2, after T28) | done | P2 | [T30](tasks/T30.md) |
| T31 | Context menu completeness review (P2, after T28) | done | P2 | [T31](tasks/T31.md) |
| T32 | Navigation-port review (P2, after T28) | done | P2 | [T32](tasks/T32.md) |
| T33 | Menu dismissal behavior (P2, after T28) | done | P2 | [T33](tasks/T33.md) |
| T34 | GUI launch under distrobox/Wayland (P3, after T28) | done | P3 | [T34](tasks/T34.md) |
| T35 | Test-operation parity (P1, released-user-visible) | done | P1 | [T35](tasks/T35.md) |
| T36 | Progress dialog parity (P2) | done | P2 | [T36](tasks/T36.md) |
| T37 | Development workflow speed (P2, docs-only, no CI/build change) | done | P2 | [T37](tasks/T37.md) |
| T38 | Publish the verified Windows asset (P2, after T30–T34/T37) | done | P2 | [T38](tasks/T38.md) |
| T39 | Directory-navigation parity and hidden-file toggle (P2, after T34–T38) | done | P2 | [T39](tasks/T39.md) |
| T41 | Application icon parity | done | — | [T41](tasks/T41.md) |
| T42 | Desktop integration (distrobox app entry) | done | — | [T42](tasks/T42.md) |
| G8 | Resize and layout-reflow parity | done | P1 | [G8](tasks/G8.md) |
| T43 | Win32-classic theme (light) + bevel helpers | done | — | [T43](tasks/T43.md) |
| T44 | Componentize the repeated UI patterns (ui_kit) | done | — | [T44](tasks/T44.md) |
| T47 | Directory argument opens the panel browser (P0, released bug) | done | P0 | [T47](tasks/T47.md) |
| T48 | File-list visual parity deltas (measured, P1 after T45/T23) | done | P1 | [T48](tasks/T48.md) |
| T49 | Simplify the bottom area (remove the inline extract strip) | done | P1 | [T49](tasks/T49.md) |
| T50 | Folder tree as an optional, off-by-default extension | done | P2 | [T50](tasks/T50.md) |
| T51 | Parity re-audit against the RUNNING original, including our extensions | done | P1 | [T51](tasks/T51.md) |
| T52 | Context menu second pass — the entries that are now feasible | done | P1 | [T52](tasks/T52.md) |
| T53 | Address row parity (single combo, no duplicate path line) | done | P1 | [T53](tasks/T53.md) |
| T54 | Toolbar geometry parity (compact, no per-button frames) | done | P1 | [T54](tasks/T54.md) |
| T55 | Window title follows the focused panel path | done | P2 | [T55](tasks/T55.md) |
| T56 | Show ".." item defaults off | done | P2 | [T56](tasks/T56.md) |
| T57 | All ten approved themes, Segoe default, Automatic/Light/Dark switch | done | P1 | [T57](tasks/T57.md) |
| T59 | Implement the prototype's structural visuals | done | — | [T59](tasks/T59.md) |
| T60 | Split the task queue into one file per task and cap doc growth | done | P0 | [T60](tasks/T60.md) |
| T61 | Full UI componentization audit (finish what T44 left inline) | done | P1 | [T61](tasks/T61.md) |
| T62 | Split the oversized source modules and guard source-file growth | done | P1 | [T62](tasks/T62.md) |
| T63 | Realign the bottom status bar with upstream 7zFM | done | P0 | [T63](tasks/T63.md) |
| T64 | Realign the address dropdown with the upstream path combo | done | P0 | [T64](tasks/T64.md) |
| T65 | Address-row chevron, full-width combo and parent-navigation robustness | done | P0 | [T65](tasks/T65.md) |
| T66 | Restore file/folder icons in the list and verify the application icon | done | P0 | [T66](tasks/T66.md) |
| T67 | Supersede pending listings, unblock folder sizes and remove navigation frames | done | P0 | [T67](tasks/T67.md) |
| T68 | Interactive file-list column resizing, reordering and auto-fit | done | P0 | [T68](tasks/T68.md) |
| T69 | Consolidate duplicated helpers and correct the stack doc | done | P1 | [T69](tasks/T69.md) |
| T70 | Let egui own the toolbar texture lifecycle | done | P1 | [T70](tasks/T70.md) |
| T71 | Keep file-list columns filling the row after a resize | done | P0 | [T71](tasks/T71.md) |
| T72 | Put the folder icon inside the address field and align the band | done | P0 | [T72](tasks/T72.md) |
| T73 | Fix address/filename alignment and vertical spacing versus 7zFM | done | P0 | [T73](tasks/T73.md) |
| T74 | Match upstream row pitch and default grid/separator state | done | P0 | [T74](tasks/T74.md) |
| T75 | Reflect upstream sorting rules for every visible column | done | P0 | [T75](tasks/T75.md) |
| T76 | Commit header reorder on drop and shift the intervening columns | done | P0 | [T76](tasks/T76.md) |
| T77 | Restore icons in Large Icons, Small Icons and List views | done | P0 | [T77](tasks/T77.md) |
| T78 | Match native column-resize shift semantics | done | P0 | [T78](tasks/T78.md) |
| T79 | Make divider double-click auto-fit exact | done | P0 | [T79](tasks/T79.md) |
| T80 | Right-click selects the row and opens its context menu anywhere on it | done | P0 | [T80](tasks/T80.md) |
| T81 | Truncate narrow cell and header text with ellipsis instead of overlap | done | P0 | [T81](tasks/T81.md) |
| T82 | Adopt a system-aware UI scale pattern (app zoom + font tokens) | done | P0 | [T82](tasks/T82.md) |
| T83 | Keep menus inside the viewport when the window is small | done | P0 | [T83](tasks/T83.md) |
| T40 | Verify the two-asset release remotely (P1, after T39) | done | P1 | [T40](tasks/T40.md) |
| G1–G3 | Golden capture harness, region comparison and divergence report, task generation (throwaway) | done | — | [G1](tasks/G1.md), [G2](tasks/G2.md), [G3](tasks/G3.md) |
| G4 | cheap shell-parity fixes (menu order, toolbar, status bar) | done | P1 | [G4](tasks/G4.md) |
| G5 | panel columns parity | done | P1 | [G5](tasks/G5.md) |
| G6 | dialog field parity (Add, Extract, Options) | done | P1 | [G6](tasks/G6.md) |
| G7 | close the golden capture gaps and re-score | done | P2 | [G7](tasks/G7.md) |
| T45 | Revert the Win32-classic palette; follow the system theme | done | — | [T45](tasks/T45.md) |
| T46 | Ten UI prototypes for the owner to choose the final look | done | P1 | [T46](tasks/T46.md) |
