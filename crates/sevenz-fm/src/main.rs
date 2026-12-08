mod smoke;

use eframe::egui;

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
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "7zFM-rust",
        options,
        Box::new(move |_cc| Ok(Box::new(sevenz_fm::App::new(archive)))),
    )
}
