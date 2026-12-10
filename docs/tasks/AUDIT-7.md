# AUDIT-7: Owner decision: the dual browsing model (F2, resolved for the as-is release by T11)

Status: recorded in the finding text

## Purpose

`App` still carries the legacy archive view (`archive`, `entries`, `selected`, `dest`) beside the panel model. T7 added panel-driven Add/Extract that share the legacy view's dialogs, op slot and runners; Test still runs against the legacy view only. Upstream `Panel.cpp`/`PanelItemOpen.cpp` opens archives inside a panel (one browsing surface), so this split is a deviation. Decision for the as-is release: keep the archive view as the archive-work surface and panels as the filesystem/in-panel archive surface; unify after release in its own task. Recorded in decisions.md with the source citations. The mechanical first step (extract `ArchiveView` into its own struct) remains deferred with the unification task, not silently dropped.

## Scope

The work described in Purpose; no separate scope was recorded in the source block.

## Dependencies

None recorded in the source block.

## DoD

The finding stays closed only with a pin or a cited decision in the owning surface; see the audit-backlog rule in the source queue.

## Landing note

commit: not transcribed in the source block; evidence: `App`

No landing note was recorded in the source block.
