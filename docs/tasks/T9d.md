# T9d: Windows CI setup fails to parse install-7zz-windows.ps1

Status: done

## Purpose

locally (fix, regression pin and docs committed in the worktree); remote CI verification is pending the orchestrator's cherry-pick. Blocks: the Windows artifact upload and therefore the `smoke-windows-wine` job in ci.yml and `windows-smoke` in release.yml; T10 cannot publish an unsmoked Windows asset until the remote run confirms it

## Scope

fix the PowerShell interpolation (delimit the variable before the colon, and check the whole script for the same pattern) with a regression pin that runs the script's parse step or otherwise fails on the pattern; do not silence the job or bypass the digest verification. Confirm a Windows CI run produces the artifact, the wine smoke job runs and exits 0 with the exact output, then update the CI/release docs to say the gate is live.

## Dependencies

None recorded in the source block.

## DoD

a red test for the parser failure and a green fix; a successful ci.yml run showing `check (windows)` and `smoke-windows-wine` both completed, with the wine smoke output `smoke ok: add, list, extract, test`; docs/development.md, roadmap.md and tasks.md updated; `just check` green; one commit; pushed.

## Landing note

commit: not transcribed in the source block; evidence: 48146130149

CI run 48146130149, job `check (windows)`, step `Setup 7zz` failed in one second with a PowerShell `ParserError` at `tools/install-7zz-windows.ps1:17`: `throw "digest mismatch for $asset: expected $expected, got $actual"` — `$asset:` is parsed as a variable with an invalid scope/drive qualifier ("Variable reference is not valid. ':' was not followed by a valid variable name character. Consider using ${} to delimit the name."). The format/lint, test and build steps were skipped, no artifact was uploaded, and the wine job was skipped. Earlier ci.yml runs show the same pre-existing failure; this is not caused by the wine job.
