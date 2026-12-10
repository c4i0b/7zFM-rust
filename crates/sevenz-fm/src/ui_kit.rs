use eframe::egui;

use crate::ViewOptions;

pub const ICON_ADD: &[u8] = include_bytes!("assets/add2.rgba");
pub const ICON_EXTRACT: &[u8] = include_bytes!("assets/extract2.rgba");
pub const ICON_TEST: &[u8] = include_bytes!("assets/test2.rgba");
pub const ICON_COPY: &[u8] = include_bytes!("assets/copy2.rgba");
pub const ICON_MOVE: &[u8] = include_bytes!("assets/move2.rgba");
pub const ICON_DELETE: &[u8] = include_bytes!("assets/delete2.rgba");
pub const ICON_INFO: &[u8] = include_bytes!("assets/info2.rgba");
const ICON_SIZE: [usize; 2] = [24, 24];

#[derive(Default)]
pub struct Icons {
    pub add: Option<egui::TextureHandle>,
    pub extract: Option<egui::TextureHandle>,
    pub test: Option<egui::TextureHandle>,
    pub copy: Option<egui::TextureHandle>,
    pub move_to: Option<egui::TextureHandle>,
    pub delete: Option<egui::TextureHandle>,
    pub info: Option<egui::TextureHandle>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarSlot {
    Add,
    Extract,
    Test,
    Copy,
    Move,
    Delete,
    Info,
}

fn toolbar_icon(
    ui: &mut egui::Ui,
    slot: &mut Option<egui::TextureHandle>,
    id: &'static str,
    bytes: &'static [u8],
) -> egui::TextureHandle {
    slot.get_or_insert_with(|| {
        ui.ctx().load_texture(
            id,
            egui::ColorImage::from_rgba_unmultiplied(ICON_SIZE, bytes),
            egui::TextureOptions::default(),
        )
    })
    .clone()
}

fn toolbar_button(
    ui: &mut egui::Ui,
    slot: &mut Option<egui::TextureHandle>,
    id: &'static str,
    bytes: &'static [u8],
    label: &str,
    large: bool,
    show_text: bool,
) -> egui::Response {
    let texture = toolbar_icon(ui, slot, id, bytes);
    let icon: f32 = if large { 40.0 } else { 24.0 };
    let galley = if show_text {
        Some(egui::WidgetText::from(label.to_owned()).into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::FontSelection::Default,
        ))
    } else {
        None
    };
    let text_size = galley.as_ref().map(|g| g.size()).unwrap_or_default();
    let scale = icon / 24.0;
    let width = (text_size.x.max(24.0) + 4.0) * scale;
    let height = icon
        + if show_text {
            (1.0 + text_size.y) * scale
        } else {
            0.0
        };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let pressed = response.is_pointer_button_down_on();
    let hovered = response.hovered() || pressed;
    let visuals = if pressed {
        ui.visuals().widgets.active
    } else if response.hovered() {
        ui.visuals().widgets.hovered
    } else {
        ui.visuals().widgets.inactive
    };
    if hovered {
        ui.painter().rect(
            rect,
            egui::CornerRadius::ZERO,
            visuals.weak_bg_fill,
            visuals.bg_stroke,
            egui::StrokeKind::Inside,
        );
    }
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.center().x, rect.min.y + icon / 2.0),
        egui::vec2(icon, icon),
    );
    ui.painter().image(
        texture.id(),
        icon_rect,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
        egui::Color32::WHITE,
    );
    if let Some(galley) = galley {
        ui.painter().galley(
            egui::pos2(
                rect.center().x - galley.size().x / 2.0,
                icon_rect.max.y + 1.0,
            ),
            galley,
            visuals.text_color(),
        );
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.to_owned()));
    response
}

pub fn toolbar(
    ui: &mut egui::Ui,
    options: ViewOptions,
    icons: &mut Icons,
    rendered: &mut Vec<&'static str>,
    labels: [&'static str; 7],
) -> Option<ToolbarSlot> {
    let mut clicked = None;
    ui.horizontal(|ui| {
        if options.show_archive_toolbar {
            if toolbar_button(
                ui,
                &mut icons.add,
                "icon-add",
                ICON_ADD,
                labels[0],
                options.large_buttons,
                options.show_buttons_text,
            )
            .clicked()
            {
                clicked = Some(ToolbarSlot::Add);
            }
            rendered.push("add");
            if toolbar_button(
                ui,
                &mut icons.extract,
                "icon-extract",
                ICON_EXTRACT,
                labels[1],
                options.large_buttons,
                options.show_buttons_text,
            )
            .clicked()
            {
                clicked = Some(ToolbarSlot::Extract);
            }
            rendered.push("extract");
            if toolbar_button(
                ui,
                &mut icons.test,
                "icon-test",
                ICON_TEST,
                labels[2],
                options.large_buttons,
                options.show_buttons_text,
            )
            .clicked()
            {
                clicked = Some(ToolbarSlot::Test);
            }
            rendered.push("test");
        }
        if options.show_standard_toolbar {
            let standard = [
                (
                    labels[3],
                    &mut icons.copy,
                    "icon-copy",
                    ICON_COPY,
                    ToolbarSlot::Copy,
                ),
                (
                    labels[4],
                    &mut icons.move_to,
                    "icon-move",
                    ICON_MOVE,
                    ToolbarSlot::Move,
                ),
                (
                    labels[5],
                    &mut icons.delete,
                    "icon-delete",
                    ICON_DELETE,
                    ToolbarSlot::Delete,
                ),
                (
                    labels[6],
                    &mut icons.info,
                    "icon-info",
                    ICON_INFO,
                    ToolbarSlot::Info,
                ),
            ];
            for (label, slot, id, bytes, slot_kind) in standard {
                if toolbar_button(
                    ui,
                    slot,
                    id,
                    bytes,
                    label,
                    options.large_buttons,
                    options.show_buttons_text,
                )
                .clicked()
                {
                    clicked = Some(slot_kind);
                }
                rendered.push(name(slot_kind));
            }
        }
    });
    clicked
}

fn name(slot: ToolbarSlot) -> &'static str {
    match slot {
        ToolbarSlot::Add => "add",
        ToolbarSlot::Extract => "extract",
        ToolbarSlot::Test => "test",
        ToolbarSlot::Copy => "copy",
        ToolbarSlot::Move => "move",
        ToolbarSlot::Delete => "delete",
        ToolbarSlot::Info => "info",
    }
}

pub fn text_width(ui: &egui::Ui, text: &str) -> f32 {
    egui::WidgetText::from(text.to_owned())
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::FontSelection::Default,
        )
        .size()
        .x
}

pub fn small_text_width(ui: &egui::Ui, text: &str) -> f32 {
    egui::WidgetText::from(text.to_owned())
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::FontSelection::Style(egui::TextStyle::Small),
        )
        .size()
        .x
}

pub fn label_reserve(ui: &egui::Ui, text: &str) -> f32 {
    egui::WidgetText::from(text.to_owned())
        .strong()
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::FontSelection::Default,
        )
        .size()
        .x
        + ui.spacing().item_spacing.x
}

pub fn dialog_field_row(
    ui: &mut egui::Ui,
    value: &mut String,
    label: &str,
    hint: &str,
    browse: Option<&str>,
) -> bool {
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut browse_clicked = false;
            let mut browse_rect = None;
            if let Some(browse) = browse {
                let response = ui.button(browse);
                if response.clicked() {
                    browse_clicked = true;
                }
                browse_rect = Some(response.rect);
            }
            let reserve = label_reserve(ui, label);
            let field = ui.add(
                egui::TextEdit::singleline(value)
                    .hint_text(hint)
                    .desired_width(ui.available_width() - reserve),
            );
            crate::chrome::frame(ui, field.rect, true);
            if let Some(rect) = browse_rect {
                crate::chrome::frame(ui, rect, false);
            }
            ui.strong(label);
            browse_clicked
        })
        .inner
    })
    .inner
}

pub const DETAIL_ROW_HEIGHT: f32 = 16.0;
pub const DETAIL_HEADER_HEIGHT: f32 = 16.0;

fn detail_font(ui: &egui::Ui, numeric: bool) -> egui::FontId {
    let style = ui.ctx().style_of(if ui.visuals().dark_mode {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    let mut font = style
        .text_styles
        .get(&egui::TextStyle::Small)
        .cloned()
        .unwrap_or_else(|| egui::FontId::proportional(11.5));
    if numeric {
        font.family = egui::FontFamily::Monospace;
    }
    font
}

fn cell_color(ui: &egui::Ui, selected: bool) -> egui::Color32 {
    if selected {
        crate::chrome::decor(crate::theme::current(ui.ctx()), ui.visuals().dark_mode).select_text
    } else {
        ui.visuals().text_color()
    }
}

pub fn detail_name_cell(
    ui: &mut egui::Ui,
    label: &str,
    width: f32,
    selected: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width, DETAIL_ROW_HEIGHT),
        egui::Sense::click_and_drag(),
    );
    ui.painter().with_clip_rect(rect).text(
        egui::pos2(rect.min.x + 2.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        detail_font(ui, false),
        cell_color(ui, selected),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.to_owned()));
    response
}

pub fn detail_value_cell(
    ui: &mut egui::Ui,
    label: &str,
    width: f32,
    numeric: bool,
    selected: bool,
) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, DETAIL_ROW_HEIGHT), egui::Sense::hover());
    if !label.is_empty() {
        ui.painter().with_clip_rect(rect).text(
            egui::pos2(rect.max.x - 2.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            label,
            detail_font(ui, numeric),
            cell_color(ui, selected),
        );
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, label.to_owned()));
    response
}

pub fn column_header(
    ui: &mut egui::Ui,
    label: &str,
    width: f32,
    sorted: Option<bool>,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width, DETAIL_HEADER_HEIGHT),
        egui::Sense::click(),
    );
    ui.painter().text(
        egui::pos2(rect.min.x + 2.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        detail_font(ui, false),
        ui.visuals().text_color(),
    );
    if let Some(ascending) = sorted {
        let tip = if ascending {
            rect.max.y - 3.0
        } else {
            rect.min.y + 3.0
        };
        let base = rect.max.x - 9.0;
        let color = crate::chrome::spec_color(ui);
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                egui::pos2(base - 3.0, tip),
                egui::pos2(base + 3.0, tip),
                egui::pos2(
                    base,
                    if ascending {
                        rect.min.y + 3.0
                    } else {
                        rect.max.y - 3.0
                    },
                ),
            ],
            color,
            egui::Stroke::NONE,
        ));
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.to_owned()));
    response
}

pub fn status_bar(ui: &mut egui::Ui, path: &str, cells: &[String]) {
    let rhythm = crate::theme::status_rhythm(ui.ctx());
    ui.vertical(|ui| {
        ui.add_space(rhythm.y);
        ui.horizontal(|ui| {
            let item_spacing = ui.spacing().item_spacing;
            ui.spacing_mut().item_spacing.x = 0.0;
            let gaps = cells.len() as f32 * (2.0 * rhythm.x + 2.0);
            let path_width = (ui.available_width()
                - cells.iter().map(|cell| text_width(ui, cell)).sum::<f32>()
                - gaps
                - 24.0)
                .max(40.0);
            ui.add_sized(
                [path_width, 18.0],
                egui::Label::new(egui::WidgetText::from(path).monospace()).truncate(),
            );
            let mut cells_rects = Vec::new();
            for cell in cells {
                ui.add_space(rhythm.x);
                ui.separator();
                ui.add_space(rhythm.x);
                let response = ui.label(cell);
                cells_rects.push(response.rect);
            }
            for rect in cells_rects {
                crate::chrome::frame(ui, rect.expand2(egui::vec2(6.0, 2.0)), true);
            }
            ui.spacing_mut().item_spacing.x = item_spacing.x;
        });
        ui.add_space(rhythm.y);
    });
}

pub fn prompt_window<R>(
    ctx: &egui::Context,
    title: impl Into<egui::WidgetText>,
    resizable: bool,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    egui::Window::new(title)
        .resizable(resizable)
        .collapsible(false)
        .show(ctx, body)
        .and_then(|response| response.inner)
}

pub fn choice_row(ui: &mut egui::Ui, buttons: &[&str]) -> Option<usize> {
    let mut picked = None;
    ui.horizontal(|ui| {
        for (index, label) in buttons.iter().enumerate() {
            let response = ui.button(*label);
            crate::chrome::frame(ui, response.rect, response.is_pointer_button_down_on());
            if response.clicked() {
                picked = Some(index);
            }
        }
    });
    picked
}
