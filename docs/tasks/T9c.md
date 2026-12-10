# T9c: GUI startup under wine (follow-up from T9b)

Status: done (owner decision recorded in docs/decisions.md: GUI-under-wine is out of scope for the as-is release; no wine command produced a frame)

## Purpose

T9b's wine acceptance proved the headless binary runs, but GUI start does not. In the pinned wine 11.0 container with Xvfb, both without and with a throwaway lavapipe Vulkan ICD install plus `LIBGL_ALWAYS_SOFTWARE=1`, the binary panics before rendering: winit `window.rs:1194` asserts `RegisterDragDrop(...) == S_OK` and gets `E_NOINTERFACE` (0x80004002). `xwininfo` shows only 1x1 and 116x27 helper windows, never the 900x600 viewport, so no egui/wgpu frame was produced. This is a wine drag-and-drop/OLE limitation in winit's window creation, not a measured failure of this build's render path; software rendering does not change it.

## Scope

decide whether GUI-under-wine is a supported target. If yes, find a wine configuration that satisfies winit's drag-drop registration (a wine build or prefix with working shell OLE drag-drop, or an explicitly justified build-time change) and then verify an actual frame renders with software Vulkan/OpenGL; if no, record the decision as out of scope with the reason. Do not change app behavior to work around wine without that decision, and do not claim GUI parity from a headless pass.

## Dependencies

Blocks: none; the T9b headless smoke remains the Windows acceptance floor, so this does not block T10

## DoD

either a reproducible wine command that creates the 900x600 window and renders at least one egui frame (screenshot or equivalent evidence, exact wine version and renderer recorded) with a bounded-time CI or documented manual check, or an owner decision in decisions.md/features.md marking GUI-under-wine out of scope with this evidence; tasks/roadmap updated; `just check` green; one commit; pushed.

## Landing note

commit: not transcribed in the source block; evidence: docs/decisions.md

the owner decision is out of scope for the as-is release, recorded in docs/decisions.md with wine 11.0, the winit `window.rs:1194` `RegisterDragDrop` panic site and `E_NOINTERFACE` (0x80004002). It is a wine/winit OLE gap, not a measured failure of this build's render path; no build-time change, app workaround or workflow change was added, and the headless smoke is not claimed as GUI parity.
