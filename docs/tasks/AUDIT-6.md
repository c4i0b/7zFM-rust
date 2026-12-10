# AUDIT-6: Owner decision: tree pane extension vs strict parity (resolved by T11)

Status: recorded in the finding text

## Purpose

The tree pane is this build's extension — upstream 7zFM 26.06 has no tree pane (no `TreeView.cpp`/`PanelTree.cpp` in `CPP/7zip/UI/FileManager`). Decision for the as-is release: keep the extension; removing working navigation is a feature change outside the audit. Evidence and the revisitation are in docs/decisions.md and docs/parity.md; shape and laziness stay in features.md (Panels).

## Scope

The work described in Purpose; no separate scope was recorded in the source block.

## Dependencies

None recorded in the source block.

## DoD

The finding stays closed only with a pin or a cited decision in the owning surface; see the audit-backlog rule in the source queue.

## Landing note

commit: not transcribed in the source block; evidence: `TreeView.cpp`

No landing note was recorded in the source block.
