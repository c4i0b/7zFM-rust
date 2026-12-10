use eframe::egui;
use sevenz_fm_core::FsEntry;

use crate::theme::{self, ThemeId};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Flavor {
    Hairline,
    Bevel,
    Outline,
    Compact,
    Accent,
    Strong,
    Soft,
}

#[derive(Clone, Copy)]
struct Spec {
    flavor: Flavor,
    width: f32,
    radius: u8,
    line: egui::Color32,
    accent: egui::Color32,
    highlight: egui::Color32,
    shadow: egui::Color32,
    row_line: egui::Color32,
    guide: egui::Color32,
    elevated: bool,
}

#[derive(Clone, Copy)]
pub struct Decor {
    surface: egui::Color32,
    text: egui::Color32,
    select_fill: egui::Color32,
    pub select_text: egui::Color32,
    hover: egui::Color32,
    chevrons: bool,
    dotted_guides: bool,
    guide_width: f32,
    row_radius: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Folder,
    Archive,
    Document,
    Code,
    Image,
    Executable,
    Generic,
    Bookmark,
    Drive,
    History,
    Open,
}

impl Icon {
    pub fn label(self) -> &'static str {
        match self {
            Self::Folder => "folder icon",
            Self::Archive => "archive icon",
            Self::Document => "document icon",
            Self::Code => "code icon",
            Self::Image => "image icon",
            Self::Executable => "executable icon",
            Self::Generic => "file icon",
            Self::Bookmark => "bookmark icon",
            Self::Drive => "drive icon",
            Self::History => "history icon",
            Self::Open => "open icon",
        }
    }
}

pub fn entry_icon(entry: &FsEntry) -> Icon {
    if entry.is_dir {
        return Icon::Folder;
    }
    let extension = entry
        .name
        .rsplit_once('.')
        .map(|(_, ext)| ext)
        .unwrap_or("");
    if !extension.is_empty() && extension.bytes().all(|byte| byte.is_ascii_digit()) {
        return Icon::Archive;
    }
    match extension.to_ascii_lowercase().as_str() {
        "7z" | "zip" | "zipx" | "rar" | "tar" | "gz" | "bz2" | "xz" | "tgz" | "tbz2" | "txz"
        | "iso" | "cab" | "jar" | "lzh" | "arj" | "z" => Icon::Archive,
        "txt" | "text" | "md" | "markdown" | "log" | "csv" | "tsv" | "rtf" | "doc" | "docx"
        | "odt" | "pdf" | "xls" | "xlsx" | "ods" | "ppt" | "pptx" | "odp" | "tex" | "epub" => {
            Icon::Document
        }
        "rs" | "c" | "h" | "cc" | "cpp" | "hpp" | "py" | "js" | "jsx" | "ts" | "tsx" | "java"
        | "go" | "rb" | "sh" | "bash" | "zsh" | "ps1" | "bat" | "cmd" | "toml" | "json"
        | "yaml" | "yml" | "xml" | "html" | "htm" | "css" | "scss" | "sql" | "lua" | "php"
        | "swift" | "kt" | "cs" | "vb" => Icon::Code,
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "svg" | "webp" | "ico" | "tif" | "tiff"
        | "avif" | "psd" => Icon::Image,
        "exe" | "dll" | "so" | "dylib" | "bin" | "appimage" | "msi" | "com" | "mp3" | "wav"
        | "flac" | "ogg" | "opus" | "mp4" | "mkv" | "avi" | "webm" | "mov" | "wmv" | "aac"
        | "m4a" | "m4v" | "flv" => Icon::Executable,
        _ => Icon::Generic,
    }
}

fn rgb(hex: u32) -> egui::Color32 {
    egui::Color32::from_rgb(
        ((hex >> 16) & 0xff) as u8,
        ((hex >> 8) & 0xff) as u8,
        (hex & 0xff) as u8,
    )
}

fn spec(id: ThemeId, dark: bool) -> Spec {
    let black = egui::Color32::BLACK;
    match id {
        ThemeId::Egui => Spec {
            flavor: Flavor::Hairline,
            width: 1.0,
            radius: 2,
            line: if dark {
                egui::Color32::from_white_alpha(40)
            } else {
                egui::Color32::from_black_alpha(40)
            },
            accent: if dark { rgb(0x4F8AD8) } else { rgb(0x1A5FB0) },
            highlight: egui::Color32::TRANSPARENT,
            shadow: egui::Color32::TRANSPARENT,
            row_line: if dark {
                egui::Color32::from_white_alpha(38)
            } else {
                egui::Color32::from_black_alpha(38)
            },
            guide: if dark {
                egui::Color32::from_white_alpha(32)
            } else {
                egui::Color32::from_black_alpha(32)
            },
            elevated: false,
        },
        ThemeId::Classic if dark => Spec {
            flavor: Flavor::Bevel,
            width: 2.0,
            radius: 0,
            line: rgb(0x4F4F4F),
            accent: rgb(0x7C9CD8),
            highlight: rgb(0x5A5A5A),
            shadow: black,
            row_line: rgb(0x3A3A3A),
            guide: rgb(0x4A4A4A),
            elevated: false,
        },
        ThemeId::Classic => Spec {
            flavor: Flavor::Bevel,
            width: 2.0,
            radius: 0,
            line: rgb(0x808080),
            accent: theme::NAVY,
            highlight: egui::Color32::WHITE,
            shadow: black,
            row_line: rgb(0xB0B0B0),
            guide: rgb(0xA0A0A0),
            elevated: false,
        },
        ThemeId::Fluent if dark => Spec {
            flavor: Flavor::Outline,
            width: 1.0,
            radius: 6,
            line: rgb(0x4A4A4A),
            accent: rgb(0x4CC2FF),
            highlight: egui::Color32::TRANSPARENT,
            shadow: egui::Color32::TRANSPARENT,
            row_line: rgb(0x3D3D3D),
            guide: rgb(0x454545),
            elevated: true,
        },
        ThemeId::Fluent => Spec {
            flavor: Flavor::Outline,
            width: 1.0,
            radius: 6,
            line: rgb(0xC7DCF4),
            accent: rgb(0x0067C0),
            highlight: egui::Color32::TRANSPARENT,
            shadow: egui::Color32::TRANSPARENT,
            row_line: rgb(0xE1E1E1),
            guide: rgb(0xD4D4D4),
            elevated: true,
        },
        ThemeId::FlatMinimal => Spec {
            flavor: Flavor::Hairline,
            width: 1.0,
            radius: 0,
            line: if dark { rgb(0x3A3A3A) } else { rgb(0xD6D6D6) },
            accent: if dark { rgb(0x9CA3AF) } else { rgb(0x3F3F46) },
            highlight: egui::Color32::TRANSPARENT,
            shadow: egui::Color32::TRANSPARENT,
            row_line: if dark { rgb(0x303030) } else { rgb(0xDCDCDC) },
            guide: if dark { rgb(0x363636) } else { rgb(0xD8D8D8) },
            elevated: false,
        },
        ThemeId::Compact => Spec {
            flavor: Flavor::Compact,
            width: 1.0,
            radius: 1,
            line: if dark { rgb(0x4A4A4A) } else { rgb(0xC8C8C8) },
            accent: if dark { rgb(0x60A5FA) } else { rgb(0x2563EB) },
            highlight: egui::Color32::TRANSPARENT,
            shadow: egui::Color32::TRANSPARENT,
            row_line: if dark {
                egui::Color32::from_white_alpha(36)
            } else {
                egui::Color32::from_black_alpha(36)
            },
            guide: if dark {
                egui::Color32::from_white_alpha(28)
            } else {
                egui::Color32::from_black_alpha(28)
            },
            elevated: false,
        },
        ThemeId::Comfortable => Spec {
            flavor: Flavor::Soft,
            width: 1.0,
            radius: 5,
            line: if dark { rgb(0x4A4A4A) } else { rgb(0xCCCCCC) },
            accent: if dark { rgb(0x4CC2FF) } else { rgb(0x0067C0) },
            highlight: egui::Color32::TRANSPARENT,
            shadow: egui::Color32::TRANSPARENT,
            row_line: if dark { rgb(0x3D3D3D) } else { rgb(0xE6E6E6) },
            guide: if dark { rgb(0x444444) } else { rgb(0xDCDCDC) },
            elevated: true,
        },
        ThemeId::AccentBlue if dark => Spec {
            flavor: Flavor::Accent,
            width: 1.0,
            radius: 4,
            line: rgb(0x2A4E9A),
            accent: rgb(0x60A5FA),
            highlight: egui::Color32::TRANSPARENT,
            shadow: egui::Color32::TRANSPARENT,
            row_line: rgb(0x243A5C),
            guide: rgb(0x2E4A70),
            elevated: true,
        },
        ThemeId::AccentBlue => Spec {
            flavor: Flavor::Accent,
            width: 1.0,
            radius: 4,
            line: rgb(0xBFDBFE),
            accent: rgb(0x2563EB),
            highlight: egui::Color32::TRANSPARENT,
            shadow: egui::Color32::TRANSPARENT,
            row_line: rgb(0xDCE6F4),
            guide: rgb(0xCFDEF0),
            elevated: true,
        },
        ThemeId::Segoe => Spec {
            flavor: Flavor::Hairline,
            width: 1.0,
            radius: 3,
            line: if dark { rgb(0x4A4A4A) } else { rgb(0xCECECE) },
            accent: if dark { rgb(0x6CA8F0) } else { rgb(0x005A9E) },
            highlight: egui::Color32::TRANSPARENT,
            shadow: egui::Color32::TRANSPARENT,
            row_line: if dark { rgb(0x383838) } else { rgb(0xE6E6E6) },
            guide: if dark { rgb(0x3E3E3E) } else { rgb(0xDFDFDF) },
            elevated: true,
        },
        ThemeId::HighContrast if dark => Spec {
            flavor: Flavor::Strong,
            width: 2.0,
            radius: 0,
            line: egui::Color32::WHITE,
            accent: rgb(0xFFFF00),
            highlight: egui::Color32::WHITE,
            shadow: black,
            row_line: egui::Color32::WHITE,
            guide: egui::Color32::WHITE,
            elevated: false,
        },
        ThemeId::HighContrast => Spec {
            flavor: Flavor::Strong,
            width: 2.0,
            radius: 0,
            line: black,
            accent: rgb(0x0000EE),
            highlight: black,
            shadow: egui::Color32::WHITE,
            row_line: black,
            guide: black,
            elevated: false,
        },
        ThemeId::SoftNeutral if dark => Spec {
            flavor: Flavor::Soft,
            width: 1.0,
            radius: 4,
            line: rgb(0x504D46),
            accent: rgb(0xD8C79E),
            highlight: egui::Color32::TRANSPARENT,
            shadow: egui::Color32::TRANSPARENT,
            row_line: rgb(0x423F3A),
            guide: rgb(0x494640),
            elevated: true,
        },
        ThemeId::SoftNeutral => Spec {
            flavor: Flavor::Soft,
            width: 1.0,
            radius: 4,
            line: rgb(0xCFC9BE),
            accent: rgb(0x7A6A4A),
            highlight: egui::Color32::TRANSPARENT,
            shadow: egui::Color32::TRANSPARENT,
            row_line: rgb(0xE6E2DA),
            guide: rgb(0xDDD8CE),
            elevated: true,
        },
    }
}

pub fn decor(id: ThemeId, dark: bool) -> Decor {
    match id {
        ThemeId::Egui if dark => Decor {
            surface: rgb(0x1B1B1B),
            text: rgb(0xDCDCDC),
            select_fill: rgb(0x005C80),
            select_text: rgb(0xC0DEFF),
            hover: egui::Color32::from_white_alpha(14),
            chevrons: true,
            dotted_guides: false,
            guide_width: 1.0,
            row_radius: 2,
        },
        ThemeId::Egui => Decor {
            surface: rgb(0xF8F8F8),
            text: rgb(0x202020),
            select_fill: rgb(0x90D1FF),
            select_text: rgb(0x00537D),
            hover: egui::Color32::from_black_alpha(10),
            chevrons: true,
            dotted_guides: false,
            guide_width: 1.0,
            row_radius: 2,
        },
        ThemeId::Classic if dark => Decor {
            surface: rgb(0x2B2B2B),
            text: rgb(0xE6E6E6),
            select_fill: rgb(0x103A8C),
            select_text: egui::Color32::WHITE,
            hover: egui::Color32::TRANSPARENT,
            chevrons: false,
            dotted_guides: true,
            guide_width: 1.0,
            row_radius: 0,
        },
        ThemeId::Classic => Decor {
            surface: rgb(0xC0C0C0),
            text: egui::Color32::BLACK,
            select_fill: theme::NAVY,
            select_text: egui::Color32::WHITE,
            hover: egui::Color32::TRANSPARENT,
            chevrons: false,
            dotted_guides: true,
            guide_width: 1.0,
            row_radius: 0,
        },
        ThemeId::Fluent if dark => Decor {
            surface: rgb(0x202020),
            text: egui::Color32::WHITE,
            select_fill: rgb(0x0067C0),
            select_text: egui::Color32::WHITE,
            hover: egui::Color32::from_white_alpha(14),
            chevrons: true,
            dotted_guides: false,
            guide_width: 1.0,
            row_radius: 4,
        },
        ThemeId::Fluent => Decor {
            surface: rgb(0xF3F3F3),
            text: rgb(0x1B1B1B),
            select_fill: rgb(0x0067C0),
            select_text: egui::Color32::WHITE,
            hover: egui::Color32::from_black_alpha(10),
            chevrons: true,
            dotted_guides: false,
            guide_width: 1.0,
            row_radius: 4,
        },
        ThemeId::FlatMinimal if dark => Decor {
            surface: rgb(0x181818),
            text: rgb(0xEDEDED),
            select_fill: rgb(0x303030),
            select_text: rgb(0xEDEDED),
            hover: egui::Color32::from_white_alpha(8),
            chevrons: true,
            dotted_guides: false,
            guide_width: 1.0,
            row_radius: 0,
        },
        ThemeId::FlatMinimal => Decor {
            surface: egui::Color32::WHITE,
            text: rgb(0x111111),
            select_fill: rgb(0xE5E7EB),
            select_text: rgb(0x111111),
            hover: egui::Color32::from_black_alpha(7),
            chevrons: true,
            dotted_guides: false,
            guide_width: 1.0,
            row_radius: 0,
        },
        ThemeId::Compact if dark => Decor {
            surface: rgb(0x191919),
            text: rgb(0xDCDCDC),
            select_fill: rgb(0x60A5FA),
            select_text: rgb(0x0B1220),
            hover: egui::Color32::from_white_alpha(12),
            chevrons: true,
            dotted_guides: false,
            guide_width: 1.0,
            row_radius: 2,
        },
        ThemeId::Compact => Decor {
            surface: rgb(0xF8F8F8),
            text: rgb(0x1F1F1F),
            select_fill: rgb(0x2563EB),
            select_text: egui::Color32::WHITE,
            hover: egui::Color32::from_black_alpha(9),
            chevrons: true,
            dotted_guides: false,
            guide_width: 1.0,
            row_radius: 2,
        },
        ThemeId::Comfortable if dark => Decor {
            surface: rgb(0x1F1F1F),
            text: rgb(0xECECEC),
            select_fill: rgb(0x4CC2FF),
            select_text: rgb(0x002133),
            hover: egui::Color32::from_white_alpha(14),
            chevrons: true,
            dotted_guides: false,
            guide_width: 1.0,
            row_radius: 5,
        },
        ThemeId::Comfortable => Decor {
            surface: rgb(0xF7F7F7),
            text: rgb(0x1B1B1B),
            select_fill: rgb(0x0067C0),
            select_text: egui::Color32::WHITE,
            hover: egui::Color32::from_black_alpha(9),
            chevrons: true,
            dotted_guides: false,
            guide_width: 1.0,
            row_radius: 5,
        },
        ThemeId::AccentBlue if dark => Decor {
            surface: rgb(0x0F172A),
            text: rgb(0xE2E8F0),
            select_fill: rgb(0x60A5FA),
            select_text: rgb(0x0B1220),
            hover: egui::Color32::from_white_alpha(14),
            chevrons: true,
            dotted_guides: false,
            guide_width: 1.0,
            row_radius: 4,
        },
        ThemeId::AccentBlue => Decor {
            surface: rgb(0xF8FAFC),
            text: rgb(0x1E293B),
            select_fill: rgb(0x2563EB),
            select_text: egui::Color32::WHITE,
            hover: egui::Color32::from_black_alpha(9),
            chevrons: true,
            dotted_guides: false,
            guide_width: 1.0,
            row_radius: 4,
        },
        ThemeId::Segoe => Decor {
            surface: if dark { rgb(0x1B1B1B) } else { rgb(0xF8F8F8) },
            text: if dark { rgb(0xECECEC) } else { rgb(0x1B1B1B) },
            select_fill: if dark { rgb(0x6CA8F0) } else { rgb(0x005A9E) },
            select_text: if dark {
                rgb(0x001D33)
            } else {
                egui::Color32::WHITE
            },
            hover: if dark {
                egui::Color32::from_white_alpha(13)
            } else {
                egui::Color32::from_black_alpha(8)
            },
            chevrons: true,
            dotted_guides: false,
            guide_width: 1.0,
            row_radius: 3,
        },
        ThemeId::HighContrast if dark => Decor {
            surface: egui::Color32::BLACK,
            text: egui::Color32::WHITE,
            select_fill: rgb(0xFFFF00),
            select_text: egui::Color32::BLACK,
            hover: egui::Color32::from_white_alpha(40),
            chevrons: true,
            dotted_guides: false,
            guide_width: 2.0,
            row_radius: 0,
        },
        ThemeId::HighContrast => Decor {
            surface: egui::Color32::WHITE,
            text: egui::Color32::BLACK,
            select_fill: egui::Color32::BLACK,
            select_text: egui::Color32::WHITE,
            hover: egui::Color32::from_black_alpha(30),
            chevrons: true,
            dotted_guides: false,
            guide_width: 2.0,
            row_radius: 0,
        },
        ThemeId::SoftNeutral if dark => Decor {
            surface: rgb(0x24221F),
            text: rgb(0xECE7DE),
            select_fill: rgb(0x5A513E),
            select_text: rgb(0xECE7DE),
            hover: egui::Color32::from_white_alpha(12),
            chevrons: true,
            dotted_guides: false,
            guide_width: 1.0,
            row_radius: 5,
        },
        ThemeId::SoftNeutral => Decor {
            surface: rgb(0xF4F2ED),
            text: rgb(0x3E3A33),
            select_fill: rgb(0xD9CFB8),
            select_text: rgb(0x3E3A33),
            hover: egui::Color32::from_black_alpha(8),
            chevrons: true,
            dotted_guides: false,
            guide_width: 1.0,
            row_radius: 5,
        },
    }
}

pub fn sidebar_fill(id: ThemeId, dark: bool) -> egui::Color32 {
    match id {
        ThemeId::Egui => {
            if dark {
                rgb(0x202020)
            } else {
                rgb(0xF0F0F0)
            }
        }
        ThemeId::Classic => {
            if dark {
                rgb(0x2B2B2B)
            } else {
                rgb(0xC0C0C0)
            }
        }
        ThemeId::Fluent => {
            if dark {
                rgb(0x262626)
            } else {
                egui::Color32::WHITE
            }
        }
        ThemeId::FlatMinimal => {
            if dark {
                rgb(0x181818)
            } else {
                egui::Color32::WHITE
            }
        }
        ThemeId::Compact => {
            if dark {
                rgb(0x1E1E1E)
            } else {
                rgb(0xF5F5F5)
            }
        }
        ThemeId::Comfortable => {
            if dark {
                rgb(0x242424)
            } else {
                egui::Color32::WHITE
            }
        }
        ThemeId::AccentBlue => {
            if dark {
                rgb(0x131C2E)
            } else {
                egui::Color32::WHITE
            }
        }
        ThemeId::Segoe => {
            if dark {
                rgb(0x202020)
            } else {
                rgb(0xF7F7F7)
            }
        }
        ThemeId::HighContrast => {
            if dark {
                egui::Color32::BLACK
            } else {
                egui::Color32::WHITE
            }
        }
        ThemeId::SoftNeutral => {
            if dark {
                rgb(0x2A2824)
            } else {
                rgb(0xF8F6F1)
            }
        }
    }
}

fn line_h(painter: &egui::Painter, y: f32, x0: f32, x1: f32, stroke: egui::Stroke) {
    if x1 - x0 > 0.5 {
        painter.line_segment([egui::Pos2::new(x0, y), egui::Pos2::new(x1, y)], stroke);
    }
}

fn line_v(painter: &egui::Painter, x: f32, y0: f32, y1: f32, stroke: egui::Stroke) {
    if y1 - y0 > 0.5 {
        painter.line_segment([egui::Pos2::new(x, y0), egui::Pos2::new(x, y1)], stroke);
    }
}

fn guide_v(painter: &egui::Painter, x: f32, y0: f32, y1: f32, s: Spec, d: Decor) {
    let stroke = egui::Stroke::new(d.guide_width, s.guide);
    if !d.dotted_guides {
        line_v(painter, x, y0, y1, stroke);
        return;
    }
    let mut y = y0;
    while y < y1 {
        line_v(painter, x, y, (y + 2.0).min(y1), stroke);
        y += 5.0;
    }
}

fn bevel(painter: &egui::Painter, rect: egui::Rect, raised: bool, s: Spec) {
    let top = egui::Rect::from_min_max(rect.min, egui::Pos2::new(rect.max.x, rect.min.y + 2.0));
    let left = egui::Rect::from_min_max(rect.min, egui::Pos2::new(rect.min.x + 2.0, rect.max.y));
    let bottom = egui::Rect::from_min_max(egui::Pos2::new(rect.min.x, rect.max.y - 2.0), rect.max);
    let right = egui::Rect::from_min_max(egui::Pos2::new(rect.max.x - 2.0, rect.min.y), rect.max);
    let (light, dark) = if raised {
        (s.highlight, s.shadow)
    } else {
        (s.shadow, s.highlight)
    };
    for (part, color) in [(top, light), (left, light), (bottom, dark), (right, dark)] {
        painter.rect_filled(part, 0.0, color);
    }
    let inner = rect.shrink(2.0);
    if inner.width() > 3.0 && inner.height() > 3.0 {
        let light_inner = if raised { rgb(0xE8E8E8) } else { rgb(0x404040) };
        let dark_inner = if raised { rgb(0x404040) } else { rgb(0xE8E8E8) };
        for (part, color) in [
            (
                egui::Rect::from_min_max(
                    inner.min,
                    egui::Pos2::new(inner.max.x, inner.min.y + 1.0),
                ),
                light_inner,
            ),
            (
                egui::Rect::from_min_max(
                    inner.min,
                    egui::Pos2::new(inner.min.x + 1.0, inner.max.y),
                ),
                light_inner,
            ),
            (
                egui::Rect::from_min_max(
                    egui::Pos2::new(inner.min.x, inner.max.y - 1.0),
                    inner.max,
                ),
                dark_inner,
            ),
            (
                egui::Rect::from_min_max(
                    egui::Pos2::new(inner.max.x - 1.0, inner.min.y),
                    inner.max,
                ),
                dark_inner,
            ),
        ] {
            painter.rect_filled(part, 0.0, color);
        }
    }
}

fn stroke_rect(painter: &egui::Painter, rect: egui::Rect, s: Spec, raised: bool) {
    if s.flavor == Flavor::Bevel {
        bevel(painter, rect, raised, s);
        return;
    }
    let stroke = egui::Stroke::new(s.width, s.line);
    if s.radius > 0 {
        painter.rect_stroke(
            rect,
            egui::CornerRadius::same(s.radius),
            stroke,
            egui::StrokeKind::Inside,
        );
        return;
    }
    let inset = s.width / 2.0;
    let r = rect.shrink(inset);
    line_h(painter, r.min.y, r.min.x, r.max.x, stroke);
    line_h(painter, r.max.y, r.min.x, r.max.x, stroke);
    line_v(painter, r.min.x, r.min.y, r.max.y, stroke);
    line_v(painter, r.max.x, r.min.y, r.max.y, stroke);
}

pub fn frame(ui: &egui::Ui, rect: egui::Rect, sunken: bool) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let id = theme::current(ui.ctx());
    if theme::bevels_enabled(ui.ctx()) {
        theme::bevel_frame(ui.painter(), rect, sunken);
        return;
    }
    stroke_rect(
        ui.painter(),
        rect,
        spec(id, ui.visuals().dark_mode),
        !sunken,
    );
}

pub fn spec_color(ui: &egui::Ui) -> egui::Color32 {
    spec(theme::current(ui.ctx()), ui.visuals().dark_mode).accent
}

pub fn row_separator(ui: &egui::Ui, rect: egui::Rect) {
    let s = spec(theme::current(ui.ctx()), ui.visuals().dark_mode);
    line_h(
        ui.painter(),
        rect.max.y,
        rect.min.x,
        rect.max.x,
        egui::Stroke::new(1.0, s.row_line),
    );
}

pub fn column_divider(ui: &egui::Ui, x: f32, y0: f32, y1: f32) {
    let s = spec(theme::current(ui.ctx()), ui.visuals().dark_mode);
    line_v(ui.painter(), x, y0, y1, egui::Stroke::new(1.0, s.row_line));
}

pub fn chevron(ui: &egui::Ui, center: egui::Pos2, open: bool, color: egui::Color32) {
    let painter = ui.painter();
    let stroke = egui::Stroke::new(1.6, color);
    let points = if open {
        [
            egui::Pos2::new(center.x - 3.5, center.y - 1.5),
            egui::Pos2::new(center.x, center.y + 2.0),
            egui::Pos2::new(center.x + 3.5, center.y - 1.5),
        ]
    } else {
        [
            egui::Pos2::new(center.x - 1.5, center.y - 3.5),
            egui::Pos2::new(center.x + 2.0, center.y),
            egui::Pos2::new(center.x - 1.5, center.y + 3.5),
        ]
    };
    painter.line_segment([points[0], points[1]], stroke);
    painter.line_segment([points[1], points[2]], stroke);
}

pub fn combo_arrow(ui: &egui::Ui, center: egui::Pos2, color: egui::Color32) {
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            egui::Pos2::new(center.x - 4.0, center.y - 1.5),
            egui::Pos2::new(center.x + 4.0, center.y - 1.5),
            egui::Pos2::new(center.x, center.y + 2.5),
        ],
        color,
        egui::Stroke::NONE,
    ));
}

pub fn parent_arrow(ui: &egui::Ui, center: egui::Pos2, color: egui::Color32) {
    let painter = ui.painter();
    painter.rect_filled(
        egui::Rect::from_center_size(
            egui::Pos2::new(center.x, center.y + 1.5),
            egui::vec2(2.4, 5.0),
        ),
        egui::CornerRadius::ZERO,
        color,
    );
    painter.add(egui::Shape::convex_polygon(
        vec![
            egui::Pos2::new(center.x, center.y - 4.0),
            egui::Pos2::new(center.x - 4.5, center.y + 1.5),
            egui::Pos2::new(center.x + 4.5, center.y + 1.5),
        ],
        color,
        egui::Stroke::NONE,
    ));
}

pub fn icon(ui: &egui::Ui, kind: Icon, rect: egui::Rect, color: egui::Color32, outline: bool) {
    let painter = ui.painter();
    match kind {
        Icon::Folder => {
            let body =
                egui::Rect::from_min_max(egui::Pos2::new(rect.min.x, rect.min.y + 3.0), rect.max);
            let tab = egui::Rect::from_min_max(
                rect.min,
                egui::Pos2::new(rect.min.x + rect.width() * 0.55, rect.min.y + 4.0),
            );
            if outline {
                painter.rect_stroke(
                    body,
                    egui::CornerRadius::same(1),
                    egui::Stroke::new(1.2, color),
                    egui::StrokeKind::Inside,
                );
                painter.rect_stroke(
                    tab,
                    egui::CornerRadius::same(1),
                    egui::Stroke::new(1.2, color),
                    egui::StrokeKind::Inside,
                );
            } else {
                painter.rect_filled(tab, egui::CornerRadius::same(1), color);
                painter.rect_filled(body, egui::CornerRadius::same(1), color);
            }
        }
        Icon::Archive => {
            painter.rect_filled(rect, egui::CornerRadius::same(1), color);
            let zipper = egui::Rect::from_min_max(
                egui::Pos2::new(rect.center().x - 1.0, rect.min.y),
                egui::Pos2::new(rect.center().x + 1.0, rect.max.y),
            );
            painter.rect_filled(zipper, 0.0, egui::Color32::from_black_alpha(70));
        }
        Icon::Document => {
            painter.rect_stroke(
                rect,
                egui::CornerRadius::same(1),
                egui::Stroke::new(1.0, color),
                egui::StrokeKind::Inside,
            );
            for step in 0..3 {
                let y = rect.min.y + 4.0 + step as f32 * 3.0;
                painter.line_segment(
                    [
                        egui::pos2(rect.min.x + 2.5, y),
                        egui::pos2(rect.max.x - 2.5, y),
                    ],
                    egui::Stroke::new(1.0, color),
                );
            }
        }
        Icon::Code => {
            painter.rect_stroke(
                rect,
                egui::CornerRadius::same(1),
                egui::Stroke::new(1.0, color),
                egui::StrokeKind::Inside,
            );
            let stroke = egui::Stroke::new(1.0, color);
            for (x, direction) in [(rect.min.x + 4.0, 1.0), (rect.max.x - 4.0, -1.0)] {
                let tip = egui::pos2(x + 2.5 * direction, rect.center().y);
                painter.line_segment([egui::pos2(x, rect.min.y + 5.0), tip], stroke);
                painter.line_segment([tip, egui::pos2(x, rect.max.y - 5.0)], stroke);
            }
        }
        Icon::Image => {
            painter.rect_stroke(
                rect,
                egui::CornerRadius::same(1),
                egui::Stroke::new(1.0, color),
                egui::StrokeKind::Inside,
            );
            painter.circle_filled(egui::pos2(rect.max.x - 5.0, rect.min.y + 5.0), 1.5, color);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(rect.min.x + 2.0, rect.max.y - 2.0),
                    egui::pos2(rect.center().x, rect.min.y + 6.0),
                    egui::pos2(rect.max.x - 2.0, rect.max.y - 2.0),
                ],
                color,
                egui::Stroke::NONE,
            ));
        }
        Icon::Executable => {
            painter.rect_stroke(
                rect,
                egui::CornerRadius::same(1),
                egui::Stroke::new(1.0, color),
                egui::StrokeKind::Inside,
            );
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(rect.center().x - 1.5, rect.center().y - 3.0),
                    egui::pos2(rect.center().x - 1.5, rect.center().y + 3.0),
                    egui::pos2(rect.center().x + 3.5, rect.center().y),
                ],
                color,
                egui::Stroke::NONE,
            ));
        }
        Icon::Generic => {
            painter.rect_stroke(
                rect,
                egui::CornerRadius::same(1),
                egui::Stroke::new(1.0, color),
                egui::StrokeKind::Inside,
            );
            let fold = 4.0;
            let stroke = egui::Stroke::new(1.0, color);
            painter.line_segment(
                [
                    egui::pos2(rect.max.x - fold, rect.min.y),
                    egui::pos2(rect.max.x - fold, rect.min.y + fold),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(rect.max.x - fold, rect.min.y + fold),
                    egui::pos2(rect.max.x, rect.min.y + fold),
                ],
                stroke,
            );
        }
        Icon::Bookmark => {
            let points = vec![
                rect.left_top(),
                rect.right_top(),
                rect.right_bottom(),
                egui::Pos2::new(rect.center().x, rect.max.y - 3.0),
                rect.left_bottom(),
            ];
            painter.add(egui::Shape::convex_polygon(
                points,
                color,
                egui::Stroke::NONE,
            ));
        }
        Icon::Drive => {
            painter.rect_stroke(
                rect,
                egui::CornerRadius::same(2),
                egui::Stroke::new(1.2, color),
                egui::StrokeKind::Inside,
            );
            painter.circle_filled(
                egui::Pos2::new(rect.max.x - 3.0, rect.center().y),
                1.3,
                color,
            );
        }
        Icon::History => {
            let radius = rect.width().min(rect.height()) / 2.0;
            painter.circle_stroke(rect.center(), radius - 1.0, egui::Stroke::new(1.2, color));
            painter.line_segment(
                [
                    rect.center(),
                    egui::Pos2::new(rect.center().x, rect.center().y - 3.0),
                ],
                egui::Stroke::new(1.2, color),
            );
            painter.line_segment(
                [
                    rect.center(),
                    egui::Pos2::new(rect.center().x + 3.0, rect.center().y + 1.0),
                ],
                egui::Stroke::new(1.2, color),
            );
        }
        Icon::Open => {
            let body =
                egui::Rect::from_min_max(egui::Pos2::new(rect.min.x, rect.min.y + 3.0), rect.max);
            painter.rect_filled(body, egui::CornerRadius::same(1), color);
            painter.line_segment(
                [
                    egui::Pos2::new(rect.max.x - 5.0, rect.max.y - 4.0),
                    egui::Pos2::new(rect.max.x - 1.0, rect.max.y - 8.0),
                ],
                egui::Stroke::new(1.1, color),
            );
        }
    }
}

pub fn full_row_selection(ui: &egui::Ui, row: egui::Rect) {
    let id = theme::current(ui.ctx());
    let dark = ui.visuals().dark_mode;
    let s = spec(id, dark);
    let d = decor(id, dark);
    let fill = egui::Rect::from_min_max(
        egui::Pos2::new(row.min.x, row.min.y + 1.0),
        egui::Pos2::new(row.max.x, row.max.y - 1.0),
    );
    let painter = ui.painter();
    painter.rect_filled(fill, egui::CornerRadius::same(d.row_radius), d.select_fill);
    let bar = egui::Rect::from_min_max(fill.min, egui::Pos2::new(fill.min.x + 4.0, fill.max.y));
    painter.rect_filled(bar, 0.0, s.accent);
    if s.flavor == Flavor::Bevel {
        bevel(painter, fill, true, s);
    } else {
        let outline = if s.flavor == Flavor::Strong {
            s.accent
        } else {
            s.line
        };
        painter.rect_stroke(
            fill,
            egui::CornerRadius::same(d.row_radius),
            egui::Stroke::new(2.0, outline),
            egui::StrokeKind::Inside,
        );
    }
}

pub struct TreeRow {
    pub row: egui::Rect,
    pub label_rect: egui::Rect,
    pub toggle: Option<egui::Rect>,
    pub label: String,
    pub current: bool,
    pub depth: usize,
    pub expanded: bool,
}

pub fn tree_row(ui: &egui::Ui, tree: TreeRow) {
    let TreeRow {
        row,
        label_rect,
        toggle,
        label,
        current,
        depth,
        expanded,
    } = tree;
    let id = theme::current(ui.ctx());
    let dark = ui.visuals().dark_mode;
    let s = spec(id, dark);
    let d = decor(id, dark);
    row_separator(ui, row);
    for guide_depth in 1..=depth {
        guide_v(
            ui.painter(),
            row.min.x + guide_depth as f32 * 10.0 - 2.0,
            row.min.y,
            row.max.y,
            s,
            d,
        );
    }
    let band = egui::Rect::from_min_max(
        egui::Pos2::new(row.min.x, row.min.y - 1.0),
        egui::Pos2::new(row.max.x, row.max.y + 1.0),
    );
    if current {
        ui.painter()
            .rect_filled(band, egui::CornerRadius::same(d.row_radius), d.select_fill);
    }
    let text_color = if current { d.select_text } else { d.text };
    if let Some(toggle) = toggle {
        if d.chevrons {
            chevron(ui, toggle.center(), expanded, text_color);
        } else {
            frame(ui, toggle.expand(1.5), false);
        }
    }
    let icon_rect = egui::Rect::from_min_size(
        egui::Pos2::new(label_rect.min.x - 11.0, label_rect.center().y - 5.0),
        egui::vec2(9.0, 9.0),
    );
    let icon_color = if current {
        d.select_text
    } else if s.flavor == Flavor::Strong {
        d.text
    } else {
        s.accent
    };
    icon(
        ui,
        Icon::Folder,
        icon_rect,
        icon_color,
        s.flavor == Flavor::Strong,
    );
    if current {
        let style = ui.ctx().style_of(if dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        });
        let font = style
            .text_styles
            .get(&egui::TextStyle::Button)
            .cloned()
            .unwrap_or_else(|| egui::FontId::proportional(14.0));
        ui.painter().text(
            egui::Pos2::new(label_rect.min.x, band.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            font,
            d.select_text,
        );
        let bar = egui::Rect::from_min_max(
            egui::Pos2::new(band.min.x, band.min.y),
            egui::Pos2::new(band.min.x + 4.0, band.max.y),
        );
        ui.painter().rect_filled(bar, 0.0, s.accent);
        if s.flavor == Flavor::Bevel {
            bevel(ui.painter(), band, true, s);
        } else {
            let outline = if s.flavor == Flavor::Strong {
                s.accent
            } else {
                s.line
            };
            ui.painter().rect_stroke(
                band,
                egui::CornerRadius::same(d.row_radius),
                egui::Stroke::new(2.0, outline),
                egui::StrokeKind::Inside,
            );
        }
    }
}

pub fn section(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let response = ui.weak(label);
    let s = spec(theme::current(ui.ctx()), ui.visuals().dark_mode);
    line_h(
        ui.painter(),
        response.rect.max.y + 3.0,
        response.rect.min.x,
        response.rect.max.x,
        egui::Stroke::new(1.0, s.row_line),
    );
    response
}

pub struct SidebarRow {
    pub x0: f32,
    pub width: f32,
    pub depth: usize,
    pub label: String,
    pub icon: Icon,
    pub expandable: bool,
    pub expanded: bool,
    pub selected: bool,
}

pub fn sidebar_row(ui: &mut egui::Ui, row: SidebarRow) -> egui::Response {
    let SidebarRow {
        x0,
        width,
        depth,
        label,
        icon: kind,
        expandable,
        expanded,
        selected,
    } = row;
    let id = theme::current(ui.ctx());
    let dark = ui.visuals().dark_mode;
    let s = spec(id, dark);
    let d = decor(id, dark);
    ui.add_space(10.0 + depth as f32 * 14.0);
    let label_width = crate::ui_kit::text_width(ui, &label) + 4.0;
    let (_, response) = ui.allocate_exact_size(
        egui::vec2(label_width.min(ui.available_width().max(20.0)), 18.0),
        egui::Sense::hover(),
    );
    let hovered = response.hovered();
    let row = egui::Rect::from_min_max(
        egui::Pos2::new(x0 + 4.0, response.rect.min.y - 2.0),
        egui::Pos2::new(x0 + width - 4.0, response.rect.max.y + 2.0),
    );
    let painter = ui.painter();
    if selected {
        painter.rect_filled(row, egui::CornerRadius::same(d.row_radius), d.select_fill);
    } else if hovered {
        painter.rect_filled(row, egui::CornerRadius::same(d.row_radius), d.hover);
    }
    let text_color = if selected { d.select_text } else { d.text };
    let icon_color = if selected {
        d.select_text
    } else if s.flavor == Flavor::Strong {
        d.text
    } else {
        s.accent
    };
    let indent = x0 + 6.0 + depth as f32 * 14.0;
    if expandable {
        if d.chevrons {
            chevron(
                ui,
                egui::Pos2::new(indent, row.center().y),
                expanded,
                text_color,
            );
        } else {
            let box_rect = egui::Rect::from_center_size(
                egui::Pos2::new(indent, row.center().y),
                egui::vec2(11.0, 11.0),
            );
            painter.rect_filled(box_rect, 0.0, d.surface);
            stroke_rect(painter, box_rect, s, true);
            painter.text(
                box_rect.center(),
                egui::Align2::CENTER_CENTER,
                if expanded { "-" } else { "+" },
                egui::FontId::proportional(10.0),
                d.text,
            );
        }
    }
    let icon_rect = egui::Rect::from_min_size(
        egui::Pos2::new(indent + 14.0, row.center().y - 5.0),
        egui::vec2(11.0, 10.0),
    );
    icon(ui, kind, icon_rect, icon_color, false);
    for guide_depth in 1..=depth {
        guide_v(
            painter,
            x0 + 6.0 + guide_depth as f32 * 14.0 - 5.0,
            row.min.y,
            row.max.y,
            s,
            d,
        );
    }
    painter.text(
        egui::Pos2::new(response.rect.min.x, row.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(12.0),
        text_color,
    );
    if selected {
        let bar = egui::Rect::from_min_max(
            egui::Pos2::new(row.min.x, row.min.y),
            egui::Pos2::new(row.min.x + 4.0, row.max.y),
        );
        painter.rect_filled(bar, 0.0, s.accent);
    }
    response
}

pub fn elevation(ui: &egui::Ui, rect: egui::Rect) {
    let id = theme::current(ui.ctx());
    let dark = ui.visuals().dark_mode;
    let s = spec(id, dark);
    if !s.elevated {
        return;
    }
    let band = if dark { 36i16 } else { 18i16 };
    let painter = ui.painter();
    for step in 0..5 {
        let alpha = (band - step as i16 * 2).max(0) as u8;
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::Pos2::new(rect.min.x, rect.max.y + step as f32),
                egui::Pos2::new(rect.max.x, rect.max.y + step as f32 + 1.0),
            ),
            0.0,
            egui::Color32::from_black_alpha(alpha),
        );
    }
}

pub fn sidebar_elevation(ui: &egui::Ui, rect: egui::Rect) {
    let s = spec(theme::current(ui.ctx()), ui.visuals().dark_mode);
    if !s.elevated {
        return;
    }
    let painter = ui.painter();
    for step in 0..5 {
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::Pos2::new(rect.max.x + step as f32, rect.min.y + 2.0),
                egui::Pos2::new(rect.max.x + step as f32 + 1.0, rect.max.y - 2.0),
            ),
            0.0,
            egui::Color32::from_black_alpha((18 - step * 3).max(0) as u8),
        );
    }
}
