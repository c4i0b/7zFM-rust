# AUDIT-1: Promised behaviors with no pin (owner: the task that owns the surface)

Status: recorded in the finding text

## Purpose

- drag-and-drop extraction and drop-in archive open: only the drop-zone label is tested
- address bar **Enter** navigation (only Go is covered)
- sort ties reversing under the descending flag (closed by R6: `sorted_entries_reverse_ties_with_the_descending_flag`)
- tree hidden inside virtual folders; current tree node no-op beyond focus
- nested mount temp-directory removal on leave (fakes return `temp_dir: None`)
- typed path into a nested archive stopping at the first real archive prefix (closed by R7: `core::paths::split_archive_target` unit pin)
- **add** cancel in the progress dialog (only extract/test are pinned)
- per-archive password memory: the implementation stored one `Option<(archive, password)>` slot, so two encrypted archives were not remembered independently; closed by R8 (`two_encrypted_archives_are_remembered_independently`) with a per-archive map and a wrong password clearing only its own archive
- invalid `-md`/`-mmt` text is silently ignored (`parse().ok()`), no validation or test
- split presets: closed by R9 — the dialog offers only a raw text field; features.md now says so (no KB/MB/GB presets)
- Del and other unbound keys: closed by T6 — Del is bound and pinned (`delete_key_confirms_and_removes_the_selected_file`); the no-dead-F-key test covers F2/F5/F6/F7/Enter/Backspace and asserts no command dispatches without one
- copy/delete/new-folder rejected inside an archive (refusal is implemented, unpinned)
- Yes-to-All / No-to-All UI mapping; panel refresh after copy/delete (destination shows the copy, source row disappears)

## Scope

The work described in Purpose; no separate scope was recorded in the source block.

## Dependencies

None recorded in the source block.

## DoD

The finding stays closed only with a pin or a cited decision in the owning surface; see the audit-backlog rule in the source queue.

## Landing note

commit: not transcribed in the source block; evidence: `sorted_entries_reverse_ties_with_the_descending_flag`

No landing note was recorded in the source block.
