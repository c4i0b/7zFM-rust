use eframe::egui;
use sevenz_fm_core::Str;

pub const FACE: egui::Color32 = egui::Color32::from_rgb(0xC0, 0xC0, 0xC0);
pub const SHADOW: egui::Color32 = egui::Color32::from_rgb(0x80, 0x80, 0x80);
pub const DARK: egui::Color32 = egui::Color32::BLACK;
pub const HIGHLIGHT: egui::Color32 = egui::Color32::from_rgb(0xDF, 0xDF, 0xDF);
pub const WHITE: egui::Color32 = egui::Color32::WHITE;
pub const NAVY: egui::Color32 = egui::Color32::from_rgb(0x00, 0x00, 0x80);

pub const SEGOE_SANS_FONT: &[u8] = include_bytes!("assets/liberation-sans-regular.ttf");
pub const SEGOE_MONO_FONT: &[u8] = include_bytes!("assets/liberation-mono-regular.ttf");

pub const FONT_BUTTON_FALLBACK: f32 = 14.0;
pub const FONT_SMALL_FALLBACK: f32 = 11.5;
pub const FONT_REGULAR: f32 = 12.0;
pub const FONT_EXPANDER: f32 = 10.0;
pub const FONT_ICON_LABEL: f32 = 9.0;

pub fn font(ui: &egui::Ui, text_style: egui::TextStyle, fallback: f32) -> egui::FontId {
    ui.ctx()
        .style_of(if ui.visuals().dark_mode {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        })
        .text_styles
        .get(&text_style)
        .cloned()
        .unwrap_or_else(|| egui::FontId::proportional(fallback))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ThemeId {
    Egui,
    Classic,
    Fluent,
    FlatMinimal,
    Compact,
    Comfortable,
    AccentBlue,
    #[default]
    Segoe,
    HighContrast,
    SoftNeutral,
}

impl ThemeId {
    pub const ALL: [ThemeId; 10] = [
        ThemeId::Segoe,
        ThemeId::Egui,
        ThemeId::Classic,
        ThemeId::Fluent,
        ThemeId::FlatMinimal,
        ThemeId::Compact,
        ThemeId::Comfortable,
        ThemeId::AccentBlue,
        ThemeId::HighContrast,
        ThemeId::SoftNeutral,
    ];

    pub fn label(self) -> Str {
        match self {
            ThemeId::Egui => Str::ThemeEgui,
            ThemeId::Classic => Str::ThemeClassic,
            ThemeId::Fluent => Str::ThemeFluent,
            ThemeId::FlatMinimal => Str::ThemeFlatMinimal,
            ThemeId::Compact => Str::ThemeCompact,
            ThemeId::Comfortable => Str::ThemeComfortable,
            ThemeId::AccentBlue => Str::ThemeAccentBlue,
            ThemeId::Segoe => Str::ThemeSegoe,
            ThemeId::HighContrast => Str::ThemeHighContrast,
            ThemeId::SoftNeutral => Str::ThemeSoftNeutral,
        }
    }

    pub fn bevels(self) -> bool {
        matches!(self, ThemeId::Classic)
    }

    fn uses_segoe_font(self) -> bool {
        matches!(self, ThemeId::Segoe)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    Automatic,
    Light,
    Dark,
}

impl ThemeMode {
    pub const ALL: [ThemeMode; 3] = [ThemeMode::Automatic, ThemeMode::Light, ThemeMode::Dark];

    pub fn label(self) -> Str {
        match self {
            ThemeMode::Automatic => Str::ThemeAutomatic,
            ThemeMode::Light => Str::ThemeLight,
            ThemeMode::Dark => Str::ThemeDark,
        }
    }

    pub fn preference(self) -> egui::ThemePreference {
        match self {
            ThemeMode::Automatic => egui::ThemePreference::System,
            ThemeMode::Light => egui::ThemePreference::Light,
            ThemeMode::Dark => egui::ThemePreference::Dark,
        }
    }
}

fn rgb(hex: u32) -> egui::Color32 {
    egui::Color32::from_rgb(
        ((hex >> 16) & 0xff) as u8,
        ((hex >> 8) & 0xff) as u8,
        (hex & 0xff) as u8,
    )
}

fn base_style(dark: bool) -> egui::Style {
    egui::Style {
        visuals: if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        },
        ..Default::default()
    }
}

fn set_spacing(
    style: &mut egui::Style,
    item: [f32; 2],
    padding: [f32; 2],
    interact: [f32; 2],
    menu: i8,
    window: i8,
    indent: f32,
) {
    style.spacing.item_spacing = egui::vec2(item[0], item[1]);
    style.spacing.button_padding = egui::vec2(padding[0], padding[1]);
    style.spacing.interact_size = egui::vec2(interact[0], interact[1]);
    style.spacing.menu_margin = egui::Margin::same(menu);
    style.spacing.window_margin = egui::Margin::same(window);
    style.spacing.indent = indent;
}

fn round_all(visuals: &mut egui::Visuals, radius: u8) {
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(radius);
    }
    visuals.window_corner_radius = egui::CornerRadius::same(radius);
    visuals.menu_corner_radius = egui::CornerRadius::same(radius);
}

fn classic_style(dark: bool) -> egui::Style {
    let mut style = base_style(dark);
    let face = if dark { rgb(0x2B2B2B) } else { FACE };
    let light = if dark { rgb(0x4F4F4F) } else { HIGHLIGHT };
    let shadow = if dark { rgb(0x101010) } else { SHADOW };
    let text = if dark { rgb(0xE6E6E6) } else { DARK };
    let v = &mut style.visuals;
    v.panel_fill = face;
    v.window_fill = face;
    v.faint_bg_color = if dark { rgb(0x323232) } else { rgb(0xC8C8C8) };
    v.extreme_bg_color = if dark { rgb(0x1E1E1E) } else { WHITE };
    v.hyperlink_color = if dark { rgb(0x9DB4FF) } else { NAVY };
    v.selection.bg_fill = if dark { rgb(0x103A8C) } else { NAVY };
    v.selection.stroke = egui::Stroke::new(1.0, WHITE);
    v.window_stroke = egui::Stroke::new(1.0, shadow);
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    for widget in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        widget.bg_fill = face;
        widget.weak_bg_fill = face;
        widget.corner_radius = egui::CornerRadius::ZERO;
        widget.bg_stroke = egui::Stroke::new(1.0, shadow);
        widget.fg_stroke = egui::Stroke::new(1.0, text);
    }
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, shadow);
    v.widgets.hovered.weak_bg_fill = light;
    v.widgets.open.weak_bg_fill = light;
    v.widgets.active.weak_bg_fill = if dark { rgb(0x1A1A1A) } else { rgb(0xB0B0B0) };
    round_all(v, 0);
    set_spacing(&mut style, [4.0, 3.0], [6.0, 2.0], [36.0, 22.0], 4, 5, 16.0);
    style
}

fn fluent_style(dark: bool) -> egui::Style {
    let mut style = base_style(dark);
    let accent = if dark { rgb(0x4CC2FF) } else { rgb(0x0067C0) };
    let text = if dark { WHITE } else { rgb(0x1B1B1B) };
    let surface = if dark { rgb(0x2B2B2B) } else { WHITE };
    let chrome = if dark { rgb(0x202020) } else { rgb(0xF3F3F3) };
    let line = if dark { rgb(0x3A3A3A) } else { rgb(0xDFDFDF) };
    let v = &mut style.visuals;
    v.panel_fill = chrome;
    v.window_fill = surface;
    v.faint_bg_color = if dark { rgb(0x262626) } else { rgb(0xF7F7F7) };
    v.extreme_bg_color = if dark { rgb(0x1A1A1A) } else { WHITE };
    v.hyperlink_color = accent;
    v.selection.bg_fill = if dark { rgb(0x0067C0) } else { accent };
    v.selection.stroke = egui::Stroke::new(1.0, WHITE);
    v.window_stroke = egui::Stroke::new(1.0, line);
    v.window_shadow = egui::Shadow {
        offset: [0, 4],
        blur: 18,
        spread: 0,
        color: egui::Color32::from_black_alpha(if dark { 130 } else { 38 }),
    };
    v.popup_shadow = egui::Shadow {
        offset: [0, 6],
        blur: 20,
        spread: 0,
        color: egui::Color32::from_black_alpha(if dark { 150 } else { 46 }),
    };
    for widget in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(6);
        widget.bg_fill = surface;
        widget.weak_bg_fill = surface;
        widget.bg_stroke = egui::Stroke::new(1.0, line);
        widget.fg_stroke = egui::Stroke::new(1.0, text);
    }
    v.widgets.hovered.weak_bg_fill = if dark { rgb(0x3A3A3A) } else { rgb(0xEAF2FB) };
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, accent);
    v.widgets.active.weak_bg_fill = if dark { rgb(0x454545) } else { rgb(0xD9E8FA) };
    v.widgets.active.bg_stroke = egui::Stroke::new(1.0, accent);
    v.widgets.open.weak_bg_fill = v.widgets.hovered.weak_bg_fill;
    v.widgets.open.bg_stroke = egui::Stroke::new(1.0, accent);
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, line);
    round_all(v, 6);
    v.window_corner_radius = egui::CornerRadius::same(10);
    v.menu_corner_radius = egui::CornerRadius::same(8);
    set_spacing(
        &mut style,
        [8.0, 6.0],
        [10.0, 4.0],
        [44.0, 28.0],
        8,
        10,
        18.0,
    );
    style
}

fn flat_style(dark: bool) -> egui::Style {
    let mut style = base_style(dark);
    let text = if dark { rgb(0xEDEDED) } else { rgb(0x111111) };
    let surface = if dark { rgb(0x181818) } else { WHITE };
    let line = if dark { rgb(0x2C2C2C) } else { rgb(0xE2E2E2) };
    let v = &mut style.visuals;
    v.override_text_color = Some(text);
    v.panel_fill = surface;
    v.window_fill = surface;
    v.faint_bg_color = if dark { rgb(0x1E1E1E) } else { rgb(0xFBFBFB) };
    v.extreme_bg_color = if dark { rgb(0x0C0C0C) } else { WHITE };
    v.hyperlink_color = if dark { rgb(0x9CA3AF) } else { rgb(0x3F3F46) };
    v.selection.bg_fill = if dark { rgb(0x303030) } else { rgb(0xE5E7EB) };
    v.selection.stroke = egui::Stroke::new(1.0, text);
    v.window_stroke = egui::Stroke::new(1.0, line);
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    for widget in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::ZERO;
        widget.bg_fill = surface;
        widget.weak_bg_fill = surface;
        widget.bg_stroke = egui::Stroke::new(1.0, line);
        widget.fg_stroke = egui::Stroke::new(1.0, text);
    }
    v.widgets.hovered.weak_bg_fill = if dark { rgb(0x242424) } else { rgb(0xF4F4F4) };
    v.widgets.active.weak_bg_fill = if dark { rgb(0x2E2E2E) } else { rgb(0xECECEC) };
    v.widgets.open.weak_bg_fill = v.widgets.hovered.weak_bg_fill;
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, line);
    round_all(v, 0);
    set_spacing(
        &mut style,
        [10.0, 7.0],
        [12.0, 6.0],
        [40.0, 26.0],
        10,
        14,
        22.0,
    );
    style
}

fn compact_style(dark: bool) -> egui::Style {
    let mut style = base_style(dark);
    let v = &mut style.visuals;
    v.faint_bg_color = if dark { rgb(0x262626) } else { rgb(0xF7F7F7) };
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    v.selection.bg_fill = if dark { rgb(0x60A5FA) } else { rgb(0x2563EB) };
    v.selection.stroke = egui::Stroke::new(1.0, if dark { DARK } else { WHITE });
    for widget in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(2);
        widget.bg_stroke = egui::Stroke::new(1.0, if dark { rgb(0x3A3A3A) } else { rgb(0xD0D0D0) });
    }
    round_all(v, 2);
    set_spacing(&mut style, [4.0, 1.0], [4.0, 1.0], [28.0, 16.0], 3, 4, 12.0);
    style.spacing.combo_width = 80.0;
    style.spacing.text_edit_width = 120.0;
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(12.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(12.0));
    style
        .text_styles
        .insert(egui::TextStyle::Small, egui::FontId::proportional(10.0));
    style
        .text_styles
        .insert(egui::TextStyle::Heading, egui::FontId::proportional(15.0));
    style
        .text_styles
        .insert(egui::TextStyle::Monospace, egui::FontId::monospace(12.0));
    style
}

fn comfortable_style(dark: bool) -> egui::Style {
    let mut style = base_style(dark);
    style.visuals.faint_bg_color = if dark { rgb(0x262626) } else { rgb(0xF5F5F5) };
    style.visuals.selection.bg_fill = if dark { rgb(0x4CC2FF) } else { rgb(0x0067C0) };
    style.visuals.selection.stroke = egui::Stroke::new(1.0, if dark { DARK } else { WHITE });
    round_all(&mut style.visuals, 5);
    style.visuals.window_corner_radius = egui::CornerRadius::same(8);
    style.visuals.menu_corner_radius = egui::CornerRadius::same(7);
    style.visuals.window_shadow = egui::Shadow {
        offset: [0, 5],
        blur: 20,
        spread: 0,
        color: egui::Color32::from_black_alpha(if dark { 140 } else { 40 }),
    };
    style.visuals.popup_shadow = egui::Shadow {
        offset: [0, 6],
        blur: 22,
        spread: 0,
        color: egui::Color32::from_black_alpha(if dark { 150 } else { 44 }),
    };
    set_spacing(
        &mut style,
        [9.0, 6.0],
        [11.0, 5.0],
        [46.0, 28.0],
        9,
        11,
        21.0,
    );
    style
}

fn accent_style(dark: bool) -> egui::Style {
    let mut style = base_style(dark);
    let accent = if dark { rgb(0x60A5FA) } else { rgb(0x2563EB) };
    let text = if dark { rgb(0xE2E8F0) } else { rgb(0x1E293B) };
    let v = &mut style.visuals;
    v.panel_fill = if dark { rgb(0x0F172A) } else { rgb(0xF8FAFC) };
    v.window_fill = if dark { rgb(0x1E293B) } else { WHITE };
    v.faint_bg_color = if dark { rgb(0x162033) } else { rgb(0xF1F5F9) };
    v.extreme_bg_color = if dark { rgb(0x0B1220) } else { WHITE };
    v.hyperlink_color = accent;
    v.selection.bg_fill = if dark { rgb(0x1D4ED8) } else { accent };
    v.selection.stroke = egui::Stroke::new(1.0, WHITE);
    v.window_stroke = egui::Stroke::new(1.0, if dark { rgb(0x334155) } else { rgb(0xE2E8F0) });
    v.window_shadow = egui::Shadow {
        offset: [0, 3],
        blur: 14,
        spread: 0,
        color: egui::Color32::from_black_alpha(if dark { 120 } else { 32 }),
    };
    v.popup_shadow = v.window_shadow;
    for widget in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(4);
        widget.bg_fill = v.window_fill;
        widget.weak_bg_fill = if dark { rgb(0x1B2537) } else { rgb(0xEFF6FF) };
        widget.bg_stroke = egui::Stroke::new(1.0, if dark { rgb(0x1E40AF) } else { rgb(0xBFDBFE) });
        widget.fg_stroke = egui::Stroke::new(1.0, text);
    }
    v.widgets.noninteractive.bg_stroke =
        egui::Stroke::new(1.0, if dark { rgb(0x334155) } else { rgb(0xE2E8F0) });
    v.widgets.hovered.weak_bg_fill = if dark { rgb(0x1E40AF) } else { rgb(0xDBEAFE) };
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, accent);
    v.widgets.active.weak_bg_fill = if dark { rgb(0x1D4ED8) } else { rgb(0xBFDBFE) };
    v.widgets.active.bg_stroke = egui::Stroke::new(1.0, accent);
    v.widgets.open.weak_bg_fill = v.widgets.hovered.weak_bg_fill;
    v.widgets.open.bg_stroke = egui::Stroke::new(1.0, accent);
    set_spacing(
        &mut style,
        [8.0, 5.0],
        [10.0, 3.0],
        [44.0, 26.0],
        7,
        10,
        18.0,
    );
    style
}

fn segoe_style(dark: bool) -> egui::Style {
    let mut style = base_style(dark);
    for (text, size) in [
        (egui::TextStyle::Body, 15.0),
        (egui::TextStyle::Button, 15.0),
        (egui::TextStyle::Small, 11.5),
        (egui::TextStyle::Heading, 21.0),
    ] {
        style
            .text_styles
            .insert(text, egui::FontId::proportional(size));
    }
    style
        .text_styles
        .insert(egui::TextStyle::Monospace, egui::FontId::monospace(13.5));
    style.spacing.extra_text_line_spacing = 1.0;
    style.visuals.selection.bg_fill = if dark { rgb(0x6CA8F0) } else { rgb(0x005A9E) };
    style.visuals.selection.stroke = egui::Stroke::new(1.0, if dark { DARK } else { WHITE });
    round_all(&mut style.visuals, 3);
    style.visuals.window_shadow = egui::Shadow {
        offset: [0, 3],
        blur: 14,
        spread: 0,
        color: egui::Color32::from_black_alpha(if dark { 120 } else { 28 }),
    };
    style.visuals.popup_shadow = style.visuals.window_shadow;
    set_spacing(
        &mut style,
        [8.0, 6.0],
        [10.0, 4.0],
        [48.0, 30.0],
        8,
        10,
        20.0,
    );
    style
}

fn high_contrast_style(dark: bool) -> egui::Style {
    let mut style = base_style(dark);
    let text = if dark { WHITE } else { DARK };
    let bg = if dark { DARK } else { WHITE };
    let line = if dark { WHITE } else { DARK };
    let v = &mut style.visuals;
    v.panel_fill = bg;
    v.window_fill = bg;
    v.faint_bg_color = bg;
    v.extreme_bg_color = bg;
    v.hyperlink_color = if dark { rgb(0x00FFFF) } else { rgb(0x0000EE) };
    v.selection.bg_fill = if dark { rgb(0xFFFF00) } else { DARK };
    v.selection.stroke = egui::Stroke::new(1.0, if dark { DARK } else { WHITE });
    v.window_stroke = egui::Stroke::new(2.0, line);
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    for widget in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        widget.bg_fill = bg;
        widget.weak_bg_fill = bg;
        widget.bg_stroke = egui::Stroke::new(2.0, line);
        widget.fg_stroke = egui::Stroke::new(1.0, text);
        widget.corner_radius = egui::CornerRadius::ZERO;
    }
    v.widgets.hovered.weak_bg_fill = if dark { rgb(0x333333) } else { rgb(0xFFF7CC) };
    v.widgets.active.weak_bg_fill = if dark { rgb(0xFFFF00) } else { rgb(0xFFE066) };
    v.widgets.active.fg_stroke = egui::Stroke::new(1.0, DARK);
    v.widgets.open.weak_bg_fill = v.widgets.hovered.weak_bg_fill;
    round_all(v, 0);
    set_spacing(
        &mut style,
        [8.0, 5.0],
        [10.0, 4.0],
        [44.0, 26.0],
        8,
        12,
        20.0,
    );
    style
}

fn soft_style(dark: bool) -> egui::Style {
    let mut style = base_style(dark);
    let text = if dark { rgb(0xECE7DE) } else { rgb(0x3E3A33) };
    let v = &mut style.visuals;
    v.override_text_color = Some(text);
    v.panel_fill = if dark { rgb(0x24221F) } else { rgb(0xF4F2ED) };
    v.window_fill = if dark { rgb(0x2C2A27) } else { rgb(0xFBFAF7) };
    v.faint_bg_color = if dark { rgb(0x2A2824) } else { rgb(0xEFEDE7) };
    v.extreme_bg_color = if dark { rgb(0x1A1916) } else { WHITE };
    v.hyperlink_color = if dark { rgb(0xD8C79E) } else { rgb(0x7A6A4A) };
    v.selection.bg_fill = if dark { rgb(0x5A513E) } else { rgb(0xD9CFB8) };
    v.selection.stroke = egui::Stroke::new(1.0, text);
    v.window_stroke = egui::Stroke::new(1.0, if dark { rgb(0x504D46) } else { rgb(0xCFC9BE) });
    v.window_shadow = egui::Shadow {
        offset: [0, 4],
        blur: 16,
        spread: 0,
        color: egui::Color32::from_black_alpha(if dark { 120 } else { 26 }),
    };
    v.popup_shadow = v.window_shadow;
    for widget in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(4);
        widget.bg_fill = v.window_fill;
        widget.weak_bg_fill = v.window_fill;
        widget.bg_stroke = egui::Stroke::new(1.0, if dark { rgb(0x504D46) } else { rgb(0xCFC9BE) });
        widget.fg_stroke = egui::Stroke::new(1.0, text);
    }
    v.widgets.hovered.weak_bg_fill = if dark { rgb(0x3A3834) } else { rgb(0xEAE6DE) };
    v.widgets.active.weak_bg_fill = if dark { rgb(0x44423D) } else { rgb(0xDFD9CC) };
    v.widgets.open.weak_bg_fill = v.widgets.hovered.weak_bg_fill;
    round_all(v, 4);
    v.window_corner_radius = egui::CornerRadius::same(7);
    v.menu_corner_radius = egui::CornerRadius::same(6);
    set_spacing(
        &mut style,
        [8.0, 5.0],
        [10.0, 4.0],
        [42.0, 26.0],
        8,
        10,
        18.0,
    );
    style
}

pub fn style(id: ThemeId, variant: egui::Theme) -> egui::Style {
    let dark = variant == egui::Theme::Dark;
    match id {
        ThemeId::Egui => base_style(dark),
        ThemeId::Classic => classic_style(dark),
        ThemeId::Fluent => fluent_style(dark),
        ThemeId::FlatMinimal => flat_style(dark),
        ThemeId::Compact => compact_style(dark),
        ThemeId::Comfortable => comfortable_style(dark),
        ThemeId::AccentBlue => accent_style(dark),
        ThemeId::Segoe => segoe_style(dark),
        ThemeId::HighContrast => high_contrast_style(dark),
        ThemeId::SoftNeutral => soft_style(dark),
    }
}

pub fn status_rhythm(ctx: &egui::Context) -> egui::Vec2 {
    let spacing = &ctx.global_style().spacing;
    egui::vec2(
        spacing.item_spacing.x.max(4.0),
        spacing.item_spacing.y.clamp(2.0, 8.0),
    )
}

pub fn install_segoe_font(ctx: &egui::Context) {
    ctx.add_font(egui::FontInsert::new(
        "segoe-sans",
        egui::FontData::from_static(SEGOE_SANS_FONT),
        vec![egui::InsertFontFamily {
            family: egui::FontFamily::Proportional,
            priority: egui::FontPriority::Highest,
        }],
    ));
    ctx.add_font(egui::FontInsert::new(
        "segoe-mono",
        egui::FontData::from_static(SEGOE_MONO_FONT),
        vec![egui::InsertFontFamily {
            family: egui::FontFamily::Monospace,
            priority: egui::FontPriority::Highest,
        }],
    ));
}

pub fn apply(ctx: &egui::Context, id: ThemeId, mode: ThemeMode) {
    for variant in [egui::Theme::Light, egui::Theme::Dark] {
        ctx.set_style_of(variant, style(id, variant));
    }
    ctx.set_theme(mode.preference());
    set_current(ctx, id);
    set_bevels(ctx, id.bevels());
    if id.uses_segoe_font() {
        install_segoe_font(ctx);
    }
}

fn bevels_key() -> egui::Id {
    egui::Id::unique("sevenz-fm-classic-bevels")
}

fn current_key() -> egui::Id {
    egui::Id::unique("sevenz-fm-current-theme")
}

pub fn set_current(ctx: &egui::Context, id: ThemeId) {
    ctx.data_mut(|data| data.insert_temp(current_key(), id));
}

pub fn current(ctx: &egui::Context) -> ThemeId {
    ctx.data(|data| data.get_temp(current_key()).unwrap_or_default())
}

pub fn set_bevels(ctx: &egui::Context, enabled: bool) {
    ctx.data_mut(|data| data.insert_temp(bevels_key(), enabled));
}

pub fn bevels_enabled(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp(bevels_key()).unwrap_or(false))
}

pub fn bevel_frame(painter: &egui::Painter, rect: egui::Rect, sunken: bool) {
    if !bevels_enabled(painter.ctx()) {
        return;
    }
    let (top_left, bottom_right) = if sunken {
        (SHADOW, WHITE)
    } else {
        (WHITE, SHADOW)
    };
    let stroke = egui::Stroke::new(1.0, top_left);
    painter.line_segment([rect.left_top(), rect.right_top()], stroke);
    painter.line_segment([rect.left_top(), rect.left_bottom()], stroke);
    let stroke = egui::Stroke::new(1.0, bottom_right);
    painter.line_segment([rect.left_bottom(), rect.right_bottom()], stroke);
    painter.line_segment([rect.right_top(), rect.right_bottom()], stroke);
}

pub fn bevel_button(ui: &mut egui::Ui, button: egui::Button) -> egui::Response {
    let response = ui.add(button);
    bevel_frame(
        ui.painter(),
        response.rect,
        response.is_pointer_button_down_on(),
    );
    response
}
