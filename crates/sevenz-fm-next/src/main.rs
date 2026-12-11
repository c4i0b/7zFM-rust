use std::sync::Arc;

use sevenz_fm_next::{App, list_directory, setup};

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]),
        ..Default::default()
    };
    eframe::run_native(
        "7zFM-rust",
        options,
        Box::new(|cc| {
            setup(&cc.egui_ctx);
            Ok(Box::new(App::new(Arc::new(list_directory))))
        }),
    )
}
