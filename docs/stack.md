# Stack libraries (reference)

The essential libraries of the GUI stack, what each is for here, and where to read more. Version numbers live only in Cargo.toml (the source). The links below are versionless on purpose: docs.rs always resolves to the current release.

## egui and eframe

The GUI. eframe is the app framework (windowing, event loop), egui the immediate-mode UI library.

What we use it for: everything rendered. Panels, tables, dialogs, progress.

- API docs: https://docs.rs/egui and https://docs.rs/eframe
- Repository and wiki: https://github.com/emilk/egui (the wiki covers FAQ, integration, common mistakes)
- Interactive demo with source: https://egui.rs

Hard-won API notes for the current line (older examples do not compile as-is):

- the app trait method is `ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame)`, not `update` with a Context
- panels are unified: `egui::Panel::top(id).show(ui, |ui| ...)`, plus left, right, bottom. `CentralPanel` stays separate
- every panel and container `show` takes `&mut Ui`
- immediate mode: the whole UI runs every frame. State lives in the app struct, never in the widgets
- background work does not repaint by itself: the worker thread calls `ctx.request_repaint_from()` (a clone of the Context is Send) after delivering a message
- `ui.dnd_drag_source` puts a drag-sense overlay on top of its contents, so clicks never reach them. For widgets that must both click and drag, give the widget itself `Sense::click_and_drag()` and set the payload with `Response::dnd_set_drag_payload`
- file drops into the window (`raw.dropped_files`) work on X11 and XWayland but not on native Wayland with the winit line eframe currently pins. The open-paths story and fallback live in features.md: do not promise drop-in on Wayland until egui adopts the fixed winit

### UI scale

`pixels_per_point = zoom_factor × native_pixels_per_point` (`egui-0.38.0/src/context.rs:2740-2804`). eframe/winit already feed the monitor's native value (`egui-winit/src/lib.rs:346,383-392`; winit x11 `util/randr.rs:38-56`), so the app only sets the optional global zoom once, on `CreationContext.egui_ctx` inside the native `AppCreator` closure, after window creation and before the first pass (`eframe-0.38.0/src/native/glow_integration.rs:411-437`). `set_zoom_factor` before the first pass is supported (`egui-0.38.0/src/context.rs:2793-2804`); the harness uses `HarnessBuilder::with_context_setup` (`egui_kittest-0.38.0/src/builder.rs:233-247`) and `with_pixels_per_point` for the OS-DPI path. Neither changes logical rects, only `pixels_per_point`. Setting zoom in `App::new`/`render` is forbidden: kittest renders `App` directly and every geometry pin would shift. GNOME's `text-scaling-factor` is not followed by winit; following it would need a `gsettings` subprocess or a new `zbus`/`gio` dependency.

eframe, egui_kittest (lockstep), and rfd are 0.x dependencies, so `cargo update` does not cross their minor versions. These updates are deliberate manual changes performed in lockstep and gated by `just check`.

## File list (no egui_extras)

There is no `egui_extras` dependency in `Cargo.toml`/`Cargo.lock` and no `TableBuilder`: the file list is hand-rolled from `egui::ScrollArea::vertical()` plus `ui_kit::detail_widths`/`detail_header`/`detail_row`, with `ColumnLayout` holding the interactive widths and order (T68). `egui::Grid` is used for the key/value grids, not the file list; neither `Grid` nor this table virtualizes rows. `ScrollArea::show_rows` is a real egui API for virtualization but is deferred as T70 because it would rewrite the detail-row pins; the verified citations are in docs/gaps.md.

## egui_kittest

Headless testing for egui, from the same repository and in the same version lockstep.

What we use it for: the UI test layer. A `Harness` renders the app off-screen and queries the widget (AccessKit) tree: `get_by_label` and friends assert what is on screen, node interactions (`click`, `type_text`) drive behavior. It is a dev-dependency of the GUI crate and needs no display, so the whole suite runs in the tooling container and CI.

- API docs: https://docs.rs/egui_kittest
- The query API comes from the underlying kittest crate, re-exported as `egui_kittest::kittest`

## rfd

Native file dialogs (open, save, pick folder), cross-platform.

What we use it for: the browse buttons of the add-to-archive dialog and open-archive. On Linux the default backend is xdg-desktop-portal with Wayland support, no GTK dependency, so the tooling image stays GUI-free.

- API docs: https://docs.rs/rfd
- Repository: https://github.com/PolyMeilex/rfd
- The blocking API (`FileDialog::new().pick_file()`) is the right fit: run it off the main thread, never inside a frame

## std::process and std::thread

Not a crate: the 7zz driver deliberately uses only std.

- spawn with `Stdio::piped`, stream stdout with `BufReader::lines` (progress percent lines)
- cancel is `Child::kill`
- the bridge into egui is `std::sync::mpsc` plus `Context::request_repaint_from` (see the egui notes above): worker thread sends, GUI drains the channel each frame

## Embedded CJK fallback font

egui's bundled Ubuntu-Light subset has no CJK glyphs, so zh-CN needs an extra font. This build embeds a development-time subset of Android's `DroidSansFallbackFull.ttf` (Apache License 2.0; notice in `crates/sevenz-fm/src/assets/DroidSansFallback-LICENSE.txt`) at `crates/sevenz-fm/src/assets/droid-sans-fallback-cjk-subset.ttf` and, for the rewritten GUI, at `crates/sevenz-fm-next/src/assets/droid-sans-fallback-cjk-subset.ttf`. The subset covers the shipped zh-CN strings plus the 3,500 common Simplified Chinese characters of the PRC 通用规范汉字表一级字表 (gist `jjgod/1432945`), generated with fontTools; no font-related runtime dependency was added. `sevenz_fm::install_cjk_font` installs it as the lowest-priority fallback for both egui families only for CJK locales, and the harness calls the same function in its context setup. `sevenz_fm_next::install_cjk_font` installs the same subset unconditionally in `setup`/`setup_test`, because the language submenu shows the zh-CN caption in every locale.

## Segoe typography fonts

The default `Segoe` theme embeds Liberation Sans/Mono TTFs from the approved prototype (SIL OFL 1.1, notice in `crates/sevenz-fm/src/assets/LiberationFonts-OFL.txt`) and installs them as the highest-priority proportional/monospace faces when that theme is applied; the CJK fallback stays lowest-priority so zh-CN keeps its glyphs. The 15 px body/button, 11.5 px small, 21 px heading and 13.5 px monospace scales are theme style data, not a new dependency.

## Deliberate absences

No archive-format crate (the official 7zz does all archive work, see architecture.md). No async runtime (no tokio): one process and one channel do not justify it. Each absence is a policy, not an oversight.
