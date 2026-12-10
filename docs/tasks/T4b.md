# T4b: panel tree pane

Status: done (see roadmap Done for what landed)

## Purpose

Closes the one T4 gap: the list view landed, the tree did not

Upstream 7zFM panels show a tree plus a list. Add the tree pane (folders only, expand/collapse, current-folder marker, follows and drives the panel path) shaped on upstream `CPP/7zip/UI/FileManager/TreeView.cpp` / `PanelTree.cpp` (read and cite). Lazy-load children per expanded node, async through the existing panel lister worker/seam, no blocking in render.

## Scope

The work described in Purpose; no separate scope was recorded in the source block.

## Dependencies

Blocks: T6 (the tree is the second navigation surface the panel operations act on).

## DoD

kittest pins tree rendering, expand/collapse laziness (children requested only on expand), clicking a node navigates the panel (through the registry), the tree follows external navigation, and the reject policy holds; `just check` green, one commit, docs updated, pushed.

## Landing note

commit: not transcribed in the source block; evidence: `Panel.cpp`

the named upstream tree files do not exist in ip7z/7zip 26.06, and the FileManager has no tree pane (the upstream request is open since 2003), so the pane ships as a documented extension with the layout and laziness model recorded in features.md; the navigation behavior it drives follows the real upstream panel files (`Panel.cpp`, `PanelFolderChange.cpp`, `PanelKey.cpp`, `App.cpp`).
