use eframe::egui;

pub const FACE: egui::Color32 = egui::Color32::from_rgb(0xC0, 0xC0, 0xC0);
pub const SHADOW: egui::Color32 = egui::Color32::from_rgb(0x80, 0x80, 0x80);
pub const DARK: egui::Color32 = egui::Color32::BLACK;
pub const HIGHLIGHT: egui::Color32 = egui::Color32::from_rgb(0xDF, 0xDF, 0xDF);
pub const WHITE: egui::Color32 = egui::Color32::WHITE;
pub const NAVY: egui::Color32 = egui::Color32::from_rgb(0x00, 0x00, 0x80);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ThemeId {
    #[default]
    System,
    Classic,
}

impl ThemeId {
    pub const ALL: [ThemeId; 2] = [ThemeId::System, ThemeId::Classic];

    pub fn theme_preference(self) -> egui::ThemePreference {
        match self {
            ThemeId::System => egui::ThemePreference::System,
            ThemeId::Classic => egui::ThemePreference::Light,
        }
    }

    fn apply_style(self, ctx: &egui::Context) {
        match self {
            ThemeId::System => ctx.set_style_of(
                egui::Theme::Light,
                egui::Style {
                    visuals: egui::Visuals::light(),
                    ..egui::Style::default()
                },
            ),
            ThemeId::Classic => ctx.set_style_of(egui::Theme::Light, classic_light_style()),
        }
    }

    pub fn bevels(self) -> bool {
        matches!(self, ThemeId::Classic)
    }
}

pub fn apply(ctx: &egui::Context, id: ThemeId) {
    ctx.set_theme(id.theme_preference());
    id.apply_style(ctx);
    set_bevels(ctx, id.bevels());
}

fn bevels_key() -> egui::Id {
    egui::Id::unique("sevenz-fm-classic-bevels")
}

pub fn set_bevels(ctx: &egui::Context, enabled: bool) {
    ctx.data_mut(|data| data.insert_temp(bevels_key(), enabled));
}

pub fn bevels_enabled(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp(bevels_key()).unwrap_or(false))
}

fn classic_light_style() -> egui::Style {
    let mut style = egui::Style::default();
    let mut visuals = egui::Visuals::light();
    visuals.override_text_color = Some(DARK);
    visuals.panel_fill = FACE;
    visuals.window_fill = FACE;
    visuals.faint_bg_color = FACE;
    visuals.extreme_bg_color = WHITE;
    visuals.hyperlink_color = NAVY;
    visuals.selection.bg_fill = NAVY;
    visuals.selection.stroke = egui::Stroke::new(1.0, WHITE);
    visuals.window_stroke = egui::Stroke::new(1.0, SHADOW);
    visuals.window_shadow = egui::Shadow::NONE;
    visuals.popup_shadow = egui::Shadow::NONE;
    visuals.menu_corner_radius = egui::CornerRadius::ZERO;
    visuals.window_corner_radius = egui::CornerRadius::ZERO;
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.bg_fill = FACE;
        widget.weak_bg_fill = FACE;
        widget.corner_radius = egui::CornerRadius::ZERO;
        widget.bg_stroke = egui::Stroke::new(1.0, SHADOW);
        widget.fg_stroke = egui::Stroke::new(1.0, DARK);
    }
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, SHADOW);
    visuals.widgets.hovered.weak_bg_fill = HIGHLIGHT;
    style.visuals = visuals;
    style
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
