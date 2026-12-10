# AUDIT-3: Adapters that must gain a cheap pin (owner: R6 for the remaining items)

Status: recorded in the finding text

## Purpose

Closed by R7 with unit pins in `core::paths`: `mount_join` (`..` cannot escape the base) and `split_archive_target` (prefix/suffix, non-archive input). Closed by R6: `format_modified` (round-trip on fixture timestamps) and the streaming password/classification path (the surviving real-7zz `process_errors.rs` test). Still open: `real_lister` mapping and `real_mount`.

## Scope

The work described in Purpose; no separate scope was recorded in the source block.

## Dependencies

None recorded in the source block.

## DoD

The finding stays closed only with a pin or a cited decision in the owning surface; see the audit-backlog rule in the source queue.

## Landing note

commit: not transcribed in the source block; evidence: `core::paths`

No landing note was recorded in the source block.
