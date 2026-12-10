# AUDIT-8: Explicit non-goals (the audits say leave alone; do not churn)

Status: recorded in the finding text

## Purpose

- the flat `Command` enum with `panel: usize` variants
- the `fsops` callback API and the `real_*` provider closures (they are the test seams)
- string-prefix error routing (`is_password_error`, `is_overwrite_error`)
- the `justfile` recipes and the pre-commit hook layout
- memory zeroization for passwords (documented limitation, needs an explicit decision)

## Scope

The work described in Purpose; no separate scope was recorded in the source block.

## Dependencies

None recorded in the source block.

## DoD

The finding stays closed only with a pin or a cited decision in the owning surface; see the audit-backlog rule in the source queue.

## Landing note

commit: not transcribed in the source block; evidence: `Command`

No landing note was recorded in the source block.
