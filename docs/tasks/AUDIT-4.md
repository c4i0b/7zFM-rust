# AUDIT-4: Fixture discipline (owner: R5; closed)

Status: recorded in the finding text

## Purpose

`crates/sevenz-fm-core/tests/list.rs` asserts `parse_slt(list_archive(sample.7z))` equals `parse_slt(sample.slt.txt)`, so the two committed fixtures can no longer drift silently. UI mount entries and the CRLF input are synthetic by design; keep them labeled as such.

## Scope

The work described in Purpose; no separate scope was recorded in the source block.

## Dependencies

None recorded in the source block.

## DoD

The finding stays closed only with a pin or a cited decision in the owning surface; see the audit-backlog rule in the source queue.

## Landing note

commit: not transcribed in the source block; evidence: `crates/sevenz-fm-core/tests/list.rs`

No landing note was recorded in the source block.
