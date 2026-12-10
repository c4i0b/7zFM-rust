# T9a: Linux runtime smoke + distrobox

Status: done (see roadmap Done for what landed)

## Purpose

The gate runs unit/integration tests but never executes the shipped Linux binary end to end. Add the headless `--smoke` mode first (open a real archive, list, extract one entry, test it with the real 7zz, exit 0; invisible in normal use), then make the release/CI build job run that binary from the artifact with a bounded timeout and assert exit code and expected output. No wine here — this is the floor T9b builds on.

After the smoke works, install the binary in a NEW distrobox (name `7zfm-rust`, Debian-based image matching the tooling image's glibc; do NOT touch the existing `cachy-noctalia` box) so the owner can test interactively while later tasks proceed: copy the built `7zfm-rust` and the verified 7zz 26.06 into it, verify `distrobox enter 7zfm-rust -- 7zfm-rust --smoke` succeeds, and report the exact GUI launch command (host DISPLAY=:0 / WAYLAND=wayland-1 are available and distrobox forwards them). Fix whatever the in-box run reveals before marking the task done.

## Scope

The work described in Purpose; no separate scope was recorded in the source block.

## Dependencies

Blocks: T9b (shares the `--smoke` mode and the acceptance pattern)

## DoD

`7zfm-rust --smoke` succeeds in the tooling container against real 7zz 26.06; CI runs it on the packaged Linux asset and fails on crash/timeout/wrong output; the same binary + 7zz run `--smoke` inside the new distrobox and the GUI launch command is recorded in docs/development.md; `just check` green; one commit; tasks/roadmap updated; pushed.

## Landing note

commit: not transcribed in the source block; evidence: `--smoke`

No landing note was recorded in the source block.
