# AUDIT-2: Error paths with no pin (owner: R6 for core, R8 for GUI)

Status: recorded in the finding text

## Purpose

- generic `7zz exited with N` text (only non-emptiness asserted); non-password list failure; non-password extract failure
- `file_info` on a missing/unreadable path; `copy_items` with one source missing mid-run; `create_folder` with a missing parent
- tree-listing failure state (closed by R6: `panel_tree_fail_marks_the_node_and_clears_pending`); real nested-mount failure cleanup; `split_archive_target` malformed input

## Scope

The work described in Purpose; no separate scope was recorded in the source block.

## Dependencies

None recorded in the source block.

## DoD

The finding stays closed only with a pin or a cited decision in the owning surface; see the audit-backlog rule in the source queue.

## Landing note

commit: not transcribed in the source block; evidence: `7zz exited with N`

No landing note was recorded in the source block.
