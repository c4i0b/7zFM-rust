mod app;
mod chrome;
mod command;
mod dialogs;
mod drains;
mod flows;
mod op;
mod panel;
mod providers;
pub mod theme;
mod ui_kit;

pub use app::App;
pub use command::{
    Command, DialogKind, ExternalTool, OptionsPage, ViewMode, ViewOption, WorkFolderMode,
};
pub use op::*;
pub use panel::{FlatListerProvider, FsListerProvider, Panel};
pub use sevenz_fm_core::{
    BenchmarkOptions, Column, ColumnVisibility, ConflictInfo, FileInfo, FileOverwrite, FsEntry,
    HashAlgorithm, HashOptions, Locale, SortKey, SortState, Str, TimeDisplay, column_value,
    format_time,
};
pub use theme::{ThemeId, ThemeMode};
pub use ui_kit::{
    ColumnLayout, ICON_ADD, ICON_COPY, ICON_DELETE, ICON_EXTRACT, ICON_INFO, ICON_MOVE, ICON_TEST,
    ToolbarSlot,
};

pub const APP_NAME: &str = "7zFM-rust";
pub const DEFAULT_ZOOM: f32 = 1.25;
pub const APP_ICON: &[u8] = include_bytes!("assets/fm48.rgba");
pub const APP_ICON_SIZE: [usize; 2] = [48, 48];
pub const CJK_FONT: &[u8] = include_bytes!("assets/droid-sans-fallback-cjk-subset.ttf");
pub const HELP_URL: &str = "https://github.com/c4i0b/7zFM-rust#readme";

use eframe::egui;

pub fn install_cjk_font(ctx: &egui::Context) {
    ctx.add_font(egui::FontInsert::new(
        "cjk-fallback",
        egui::FontData::from_static(CJK_FONT),
        vec![
            egui::InsertFontFamily {
                family: egui::FontFamily::Proportional,
                priority: egui::FontPriority::Lowest,
            },
            egui::InsertFontFamily {
                family: egui::FontFamily::Monospace,
                priority: egui::FontPriority::Lowest,
            },
        ],
    ));
}

#[cfg(test)]
mod tests {
    use super::{APP_ICON, APP_ICON_SIZE};

    #[test]
    fn app_icon_from_upstream_fm_ico_is_48x48_rgba_with_alpha() {
        assert!(!APP_ICON.is_empty());
        assert_eq!(APP_ICON_SIZE, [48, 48]);
        assert_eq!(APP_ICON.len(), APP_ICON_SIZE[0] * APP_ICON_SIZE[1] * 4);
        let (pixels, remainder) = APP_ICON.as_chunks::<4>();
        assert!(remainder.is_empty());
        assert_eq!(pixels.len(), 48 * 48);
        assert!(
            pixels
                .iter()
                .any(|pixel| pixel[..3].iter().any(|channel| *channel != 0))
        );
        assert!(pixels.iter().any(|pixel| pixel[3] == 0));
        assert!(pixels.iter().any(|pixel| pixel[3] == 255));
        let visible = pixels.iter().filter(|pixel| pixel[3] != 0).count();
        assert_eq!(visible, 1496, "the FM.ico glyph must stay visible");
        assert!(
            pixels.iter().all(|pixel| pixel[3] == 0 || pixel[3] == 255),
            "the ICO AND mask must map to binary alpha"
        );
    }
}
