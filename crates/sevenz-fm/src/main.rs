use eframe::egui;

fn main() -> eframe::Result<()> {
    let archive = std::env::args().nth(1);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "7zFM-rust",
        options,
        Box::new(|_cc| Ok(Box::new(sevenz_fm::App::new(archive)))),
    )
}
