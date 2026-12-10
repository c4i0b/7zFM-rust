mod smoke;

use std::sync::Arc;

use eframe::egui;

fn select_backend() {
    let decision = sevenz_fm_core::BackendDecision::from_env();
    if decision.backend == sevenz_fm_core::Backend::X11 {
        unsafe {
            std::env::remove_var("WAYLAND_DISPLAY");
            std::env::remove_var("WAYLAND_SOCKET");
        }
    }
}

fn main() -> eframe::Result<()> {
    let archive = std::env::args().nth(1);
    if archive.as_deref() == Some("--smoke") {
        if let Err(error) = smoke::run() {
            eprintln!("smoke failed: {error}");
            std::process::exit(1);
        }
        println!("smoke ok: add, list, extract, test");
        return Ok(());
    }
    select_backend();
    let icon = Arc::new(egui::IconData {
        rgba: sevenz_fm::APP_ICON.to_vec(),
        width: sevenz_fm::APP_ICON_SIZE[0] as u32,
        height: sevenz_fm::APP_ICON_SIZE[1] as u32,
    });
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 600.0])
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native(
        sevenz_fm::APP_NAME,
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_zoom_factor(sevenz_fm::DEFAULT_ZOOM);
            Ok(Box::new(sevenz_fm::App::new(archive)))
        }),
    )
}
