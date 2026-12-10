# AUDIT-5: Tooling gap found by the T9 validator (owner: before T10)

Status: recorded in the finding text

## Purpose

The multi-asset create/verify flow in `tools/publish-release.sh:40-88` had no automated pin. Closing it needs a fake-`gh` shell harness wired into `tools-test` — larger than a small correction, so the validator deliberately did not attempt it. Closed by T28: `tools/test_publish_release.py` drives a fake `gh` through create and update with both assets, checks each SHA-256, and fails loudly on a missing asset, a missing or wrong digest, a failed create/upload and a failed stale-asset query; the red case exposed the process-substitution query whose failure was swallowed, now a command substitution.

## Scope

The work described in Purpose; no separate scope was recorded in the source block.

## Dependencies

None recorded in the source block.

## DoD

The finding stays closed only with a pin or a cited decision in the owning surface; see the audit-backlog rule in the source queue.

## Landing note

commit: not transcribed in the source block; evidence: `tools/publish-release.sh:40-88`

No landing note was recorded in the source block.
