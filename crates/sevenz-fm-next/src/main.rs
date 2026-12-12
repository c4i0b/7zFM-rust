use std::path::PathBuf;
use std::sync::Arc;

use sevenz_fm_core::{Locale, Str};
use sevenz_fm_next::{App, list_directory, setup};

fn main() -> eframe::Result<()> {
    let argument = std::env::args().nth(1).map(PathBuf::from);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]),
        ..Default::default()
    };
    eframe::run_native(
        Str::AppTitle.text(Locale::from_env()),
        options,
        Box::new(|cc| {
            setup(&cc.egui_ctx);
            Ok(Box::new(App::new(Arc::new(list_directory), argument)))
        }),
    )
}
