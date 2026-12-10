# T9b: Windows runtime smoke via wine (acceptance for T9)

Status: done (local acceptance and CI wiring landed; T9d currently blocks the CI job from producing the Windows artifact, so the wine job is skipped until that fix lands)

## Purpose

Follow-up from T9: CI builds and tests on `windows-latest`, but nothing proves the shipped `.exe` actually starts and drives `7z.exe`. Host has `wine 11.22 (Staging)`; the tooling container has no wine — run wine in an ephemeral container (dedicated wine image or one-off install in a throwaway container), do NOT add wine to the shared tooling image unless the task proves it necessary

## Scope

add a headless `--smoke` mode to the Windows binary (no GUI thread) that opens a real archive, lists it, extracts one entry and tests it using the resolved 7zz/7z.exe, then exits 0; keep it invisible in normal use. Add a CI job (ubuntu-latest + wine container) that downloads the Windows artifact built by `release.yml`/`ci.yml`, installs the official 7z.exe alongside it, and runs the smoke under wine with a bounded timeout. Also attempt a GUI-start smoke under wine with software rendering and report honestly whether it works (wgpu/D3D under wine may not be available) — if it cannot work, document the limitation and keep the headless smoke as the acceptance floor.

## Dependencies

Blocks: none; T9c records the GUI-start limitation.

## DoD

the Windows artifact starts under wine in a container, completes the add/list/extract/test smoke with the real 7z.exe and exits 0; the CI job runs this on every PR/push and fails on crash/timeout/wrong output; docs/development.md records the wine acceptance command and the GUI limitation; `just check` green; one commit; roadmap/tasks updated; pushed. Results may generate follow-up tasks (wine/GUI-render limitations, missing runtime deps): report the evidence and queue a task with its own DoD. Do not paper over a failure to make the acceptance green.

## Landing note

commit: not transcribed in the source block; evidence: `windows-latest`

No landing note was recorded in the source block.
