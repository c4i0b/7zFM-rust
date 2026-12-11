use crate::ViewOptions;
use eframe::egui;
use sevenz_fm_core::{
    Column, FsEntry, Locale, ProgressCounts, SortKey, Str, TimeDisplay, column_value,
};

pub const ICON_ADD: &[u8] = include_bytes!("assets/add2.rgba");
pub const ICON_EXTRACT: &[u8] = include_bytes!("assets/extract2.rgba");
pub const ICON_TEST: &[u8] = include_bytes!("assets/test2.rgba");
pub const ICON_COPY: &[u8] = include_bytes!("assets/copy2.rgba");
pub const ICON_MOVE: &[u8] = include_bytes!("assets/move2.rgba");
pub const ICON_DELETE: &[u8] = include_bytes!("assets/delete2.rgba");
pub const ICON_INFO: &[u8] = include_bytes!("assets/info2.rgba");
const ICON_SIZE: [usize; 2] = [24, 24];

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

fn toolbar_button(
    ui: &mut egui::Ui,
    id: &'static str,
    bytes: &'static [u8],
    label: &str,
    large: bool,
    show_text: bool,
) -> egui::Response {
    let texture = ui.ctx().load_texture_cached(
        id,
        egui::Id::unique(id),
        egui::ColorImage::from_rgba_unmultiplied(ICON_SIZE, bytes),
        egui::TextureOptions::default(),
    );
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
    egui::Image::new(&texture).paint_at(ui, icon_rect);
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
    rendered: &mut Vec<&'static str>,
    labels: [&'static str; 7],
) -> Option<ToolbarSlot> {
    let mut clicked = None;
    ui.horizontal(|ui| {
        if options.show_archive_toolbar {
            if toolbar_button(
                ui,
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
                (labels[3], "icon-copy", ICON_COPY, ToolbarSlot::Copy),
                (labels[4], "icon-move", ICON_MOVE, ToolbarSlot::Move),
                (labels[5], "icon-delete", ICON_DELETE, ToolbarSlot::Delete),
                (labels[6], "icon-info", ICON_INFO, ToolbarSlot::Info),
            ];
            for (label, id, bytes, slot_kind) in standard {
                if toolbar_button(
                    ui,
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

pub const DETAIL_ROW_HEIGHT: f32 = 17.0;
pub const DETAIL_HEADER_HEIGHT: f32 = 16.0;
pub const DETAIL_ICON_SIZE: f32 = 16.0;
pub const DETAIL_ICON_PAD: f32 = 2.0;
pub const DETAIL_ICON_GAP: f32 = 2.0;

fn detail_font(ui: &egui::Ui, numeric: bool) -> egui::FontId {
    let mut font = crate::theme::font(
        ui,
        egui::TextStyle::Small,
        crate::theme::FONT_SMALL_FALLBACK,
    );
    if numeric {
        font.family = egui::FontFamily::Monospace;
    }
    font
}

fn ellipsized(ui: &egui::Ui, text: &str, font: egui::FontId, max_width: f32) -> String {
    let width = |value: &str| {
        egui::WidgetText::from(value.to_owned())
            .into_galley(
                ui,
                Some(egui::TextWrapMode::Extend),
                f32::INFINITY,
                egui::FontSelection::FontId(font.clone()),
            )
            .size()
            .x
    };
    if width(text) <= max_width {
        return text.to_owned();
    }
    if max_width <= 0.0 {
        return String::new();
    }
    let suffix = "...";
    let budget = (max_width - width(suffix)).max(0.0);
    let boundaries: Vec<usize> = text
        .char_indices()
        .map(|(index, _)| index)
        .chain(std::iter::once(text.len()))
        .collect();
    let mut low = 0;
    let mut high = boundaries.len() - 1;
    while low < high {
        let mid = (low + high).div_ceil(2);
        if width(&text[..boundaries[mid]]) <= budget {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    let mut result = String::with_capacity(boundaries[low] + suffix.len());
    result.push_str(&text[..boundaries[low]]);
    result.push_str(suffix);
    result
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
    icon: crate::chrome::Icon,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width, DETAIL_ROW_HEIGHT),
        egui::Sense::click_and_drag(),
    );
    let icon_rect = egui::Rect::from_min_size(
        egui::pos2(
            rect.min.x + DETAIL_ICON_PAD,
            rect.center().y - DETAIL_ICON_SIZE / 2.0,
        ),
        egui::vec2(DETAIL_ICON_SIZE, DETAIL_ICON_SIZE),
    );
    let mut icon_ui = ui.new_child(egui::UiBuilder::new().max_rect(icon_rect));
    let image = icon_ui.allocate_rect(icon_rect, egui::Sense::hover());
    crate::chrome::icon(&icon_ui, icon, icon_rect, cell_color(ui, selected), false);
    image.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Image, true, icon.label().to_owned())
    });
    let font = detail_font(ui, false);
    let available =
        (rect.width() - DETAIL_ICON_PAD - DETAIL_ICON_SIZE - DETAIL_ICON_GAP - 2.0).max(0.0);
    let painted = ellipsized(ui, label, font.clone(), available);
    ui.painter().with_clip_rect(rect).text(
        egui::pos2(
            rect.min.x + DETAIL_ICON_PAD + DETAIL_ICON_SIZE + DETAIL_ICON_GAP,
            rect.center().y,
        ),
        egui::Align2::LEFT_CENTER,
        &painted,
        font,
        cell_color(ui, selected),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.to_owned()));
    response
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconRowLayout {
    Large,
    Small,
    List,
}

pub struct IconRow<'a> {
    pub entry: &'a FsEntry,
    pub selected: bool,
    pub layout: IconRowLayout,
    pub min_size: egui::Vec2,
}

pub fn icon_row(ui: &mut egui::Ui, row: IconRow<'_>) -> egui::Response {
    let IconRow {
        entry,
        selected,
        layout,
        min_size,
    } = row;
    let response = ui.add(
        egui::Button::selectable(selected, "")
            .sense(egui::Sense::click_and_drag())
            .min_size(min_size),
    );
    let rect = response.rect;
    let mut font = crate::theme::font(
        ui,
        egui::TextStyle::Small,
        crate::theme::FONT_SMALL_FALLBACK,
    );
    let color = cell_color(ui, selected);
    let kind = crate::chrome::entry_icon(entry);
    if layout == IconRowLayout::Small {
        font.size = crate::theme::FONT_ICON_LABEL;
    }
    let (icon_rect, text_pos, align, available) = match layout {
        IconRowLayout::Large | IconRowLayout::Small => {
            let size = if layout == IconRowLayout::Large {
                32.0
            } else {
                DETAIL_ICON_SIZE
            };
            let top = if layout == IconRowLayout::Large {
                4.0
            } else {
                3.0
            };
            let gap = if layout == IconRowLayout::Large {
                10.0
            } else {
                4.0
            };
            let icon_rect = egui::Rect::from_min_size(
                egui::pos2(rect.center().x - size / 2.0, rect.min.y + top),
                egui::vec2(size, size),
            );
            let text_pos = egui::pos2(rect.center().x, icon_rect.max.y + gap + font.size / 2.0);
            (
                icon_rect,
                text_pos,
                egui::Align2::CENTER_CENTER,
                rect.width(),
            )
        }
        IconRowLayout::List => (
            egui::Rect::from_min_size(
                egui::pos2(
                    rect.min.x + DETAIL_ICON_PAD,
                    rect.center().y - DETAIL_ICON_SIZE / 2.0,
                ),
                egui::vec2(DETAIL_ICON_SIZE, DETAIL_ICON_SIZE),
            ),
            egui::pos2(
                rect.min.x + DETAIL_ICON_PAD + DETAIL_ICON_SIZE + DETAIL_ICON_GAP,
                rect.center().y,
            ),
            egui::Align2::LEFT_CENTER,
            (rect.width() - DETAIL_ICON_PAD - DETAIL_ICON_SIZE - DETAIL_ICON_GAP - 2.0).max(0.0),
        ),
    };
    let mut icon_ui = ui.new_child(egui::UiBuilder::new().max_rect(icon_rect));
    let image = icon_ui.allocate_rect(icon_rect, egui::Sense::hover());
    crate::chrome::icon(&icon_ui, kind, icon_rect, color, false);
    image.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Image, true, kind.label().to_owned())
    });
    let label = ellipsized(ui, &entry.name, font.clone(), available);
    ui.painter()
        .with_clip_rect(rect)
        .text(text_pos, align, &label, font, color);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, selected, entry.name.clone())
    });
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
        let font = detail_font(ui, numeric);
        let painted = ellipsized(ui, label, font.clone(), (rect.width() - 4.0).max(0.0));
        ui.painter().with_clip_rect(rect).text(
            egui::pos2(rect.max.x - 2.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            &painted,
            font,
            cell_color(ui, selected),
        );
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, label.to_owned()));
    response
}

pub fn column_header(
    ui: &mut egui::Ui,
    id: egui::Id,
    label: &str,
    width: f32,
    sorted: Option<bool>,
) -> egui::Response {
    let rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(width, DETAIL_HEADER_HEIGHT));
    let response = ui.interact(rect, id, egui::Sense::click_and_drag());
    ui.advance_cursor_after_rect(rect);
    let font = detail_font(ui, false);
    let reserve = if sorted.is_some() { 14.0 } else { 2.0 };
    let painted = ellipsized(
        ui,
        label,
        font.clone(),
        (rect.width() - 2.0 - reserve).max(0.0),
    );
    ui.painter().with_clip_rect(rect).text(
        egui::pos2(rect.min.x + 2.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        &painted,
        font,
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

pub fn status_bar(ui: &mut egui::Ui, cells: &[String]) {
    const BOUNDARIES: [f32; 3] = [220.0, 320.0, 420.0];
    const ROW_HEIGHT: f32 = 18.0;
    let left = ui.max_rect().min.x;
    let widths = [
        BOUNDARIES[0],
        BOUNDARIES[1] - BOUNDARIES[0],
        BOUNDARIES[2] - BOUNDARIES[1],
        (ui.available_width() - BOUNDARIES[2]).max(0.0),
    ];
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        let rects: Vec<egui::Rect> = widths
            .into_iter()
            .map(|width| {
                ui.allocate_exact_size(egui::vec2(width, ROW_HEIGHT), egui::Sense::hover())
                    .0
            })
            .collect();
        for (index, rect) in rects.into_iter().enumerate() {
            let text = cells.get(index).map(String::as_str).unwrap_or("");
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(rect)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    ui.add(egui::Label::new(text));
                    if index == 3 {
                        for diagnostic in cells.iter().skip(4) {
                            ui.add(egui::Label::new(diagnostic.as_str()));
                        }
                    }
                },
            );
        }
        let y0 = ui.max_rect().min.y;
        let y1 = ui.max_rect().max.y;
        for boundary in BOUNDARIES {
            crate::chrome::column_divider(ui, left + boundary, y0, y1);
        }
    });
}

pub struct WindowSpec<'a> {
    pub resizable: bool,
    pub collapsible: bool,
    pub id: Option<egui::Id>,
    pub open: Option<&'a mut bool>,
    pub width: Option<f32>,
}

pub fn window<R>(
    ctx: &egui::Context,
    title: impl Into<egui::WidgetText>,
    spec: WindowSpec<'_>,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    let WindowSpec {
        resizable,
        collapsible,
        id,
        open,
        width,
    } = spec;
    let mut window = egui::Window::new(title)
        .resizable(resizable)
        .collapsible(collapsible);
    if let Some(id) = id {
        window = window.id(id);
    }
    if let Some(open) = open {
        window = window.open(open);
    }
    if let Some(width) = width {
        window = window.default_width(width).min_width(width);
    }
    window.show(ctx, body).and_then(|response| response.inner)
}

pub fn prompt_window<R>(
    ctx: &egui::Context,
    title: impl Into<egui::WidgetText>,
    resizable: bool,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    window(
        ctx,
        title,
        WindowSpec {
            resizable,
            collapsible: false,
            id: None,
            open: None,
            width: None,
        },
        body,
    )
}

pub fn output_lines(ui: &mut egui::Ui, lines: &[String], max_height: f32) {
    egui::ScrollArea::vertical()
        .max_height(max_height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for line in lines {
                ui.monospace(line);
            }
        });
}

pub fn progress_body(
    ui: &mut egui::Ui,
    description: &str,
    lines: &[String],
    counts: ProgressCounts,
    locale: Locale,
    cancel: &mut bool,
) {
    ui.strong(description);
    ui.horizontal(|ui| {
        ui.label(Str::FilesLabel.text(locale));
        ui.label(
            counts
                .files
                .map(|value| value.to_string())
                .unwrap_or_default(),
        );
    });
    ui.horizontal(|ui| {
        ui.label(Str::ProgressErrors.text(locale));
        ui.label(
            counts
                .errors
                .map(|value| value.to_string())
                .unwrap_or_default(),
        );
    });
    ui.horizontal(|ui| {
        ui.label(Str::ProgressStatus.text(locale));
        if let Some(last) = lines.last() {
            ui.monospace(last);
        }
    });
    output_lines(ui, &lines[..lines.len().saturating_sub(1)], 120.0);
    if ui.button(Str::Cancel.text(locale)).clicked() {
        *cancel = true;
    }
}

pub fn masked_field(
    ui: &mut egui::Ui,
    value: &mut String,
    hint: &str,
    masked: bool,
    width: Option<f32>,
) -> egui::Response {
    let field = egui::TextEdit::singleline(value)
        .password(masked)
        .hint_text(hint);
    let field = if let Some(width) = width {
        field.desired_width(width)
    } else {
        field
    };
    ui.add(field)
}

pub fn error_label(ui: &mut egui::Ui, message: &str) -> egui::Response {
    ui.colored_label(egui::Color32::RED, message)
}

pub fn unlabeled_field_row(
    ui: &mut egui::Ui,
    value: &mut String,
    hint: &str,
    browse: &str,
    enabled: bool,
) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            clicked = ui.button(browse).clicked();
            ui.add_enabled(
                enabled,
                egui::TextEdit::singleline(value)
                    .hint_text(hint)
                    .desired_width(ui.available_width()),
            );
        });
    });
    clicked
}

pub fn history_row(ui: &mut egui::Ui, path: &str, remove_label: &str) -> (bool, bool) {
    ui.horizontal(|ui| {
        let open = ui.button(path).clicked();
        let label = format!("{remove_label} {path}");
        let remove = ui.button(label).clicked();
        (open, remove)
    })
    .inner
}

pub fn combo_field<T: Clone + PartialEq>(
    ui: &mut egui::Ui,
    label: &str,
    selected_text: &str,
    current: &T,
    options: &[(T, &str)],
) -> Option<T> {
    let mut picked = None;
    egui::ComboBox::from_label(label)
        .selected_text(selected_text)
        .show_ui(ui, |ui| {
            for (value, text) in options {
                let response = ui.selectable_label(*current == *value, *text);
                if response.clicked() && picked.is_none() {
                    picked = Some(value.clone());
                }
            }
        });
    picked
}

pub fn named_field_row(
    ui: &mut egui::Ui,
    value: &mut String,
    label: &str,
    hint: &str,
    width: f32,
    strong: bool,
) -> egui::Response {
    ui.horizontal(|ui| {
        if strong {
            ui.strong(label);
        } else {
            ui.label(label);
        }
        ui.add(
            egui::TextEdit::singleline(value)
                .hint_text(hint)
                .desired_width(width),
        )
    })
    .inner
}

pub fn key_value_grid(
    ui: &mut egui::Ui,
    id: &'static str,
    header: Option<(&str, &str)>,
    rows: &[(String, String)],
    strong_labels: bool,
) {
    egui::Grid::new(id)
        .num_columns(2)
        .striped(true)
        .show(ui, |ui| {
            if let Some((left, right)) = header {
                ui.label(left);
                ui.strong(right);
                ui.end_row();
            }
            for (label, value) in rows {
                if strong_labels {
                    ui.strong(label);
                } else {
                    ui.label(label);
                }
                ui.label(value);
                ui.end_row();
            }
        });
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

pub fn menu_entry(ui: &mut egui::Ui, key: Str, locale: Locale, enabled: bool) -> egui::Response {
    let label = key.text(locale);
    let mut button = egui::Button::new(label);
    if let Some(shortcut) = key.accelerator() {
        button = button.shortcut_text(shortcut);
    }
    let response = ui.add_enabled(enabled, button);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    response
}

pub fn plain_menu_entry(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    ui.add_enabled(enabled, egui::Button::new(label))
}

pub fn popup(response: &egui::Response, id: egui::Id, body: impl FnOnce(&mut egui::Ui)) {
    let viewport = response.ctx.content_rect();
    let anchor = response.interact_rect;
    let max_height = (anchor.top() - viewport.top())
        .max(viewport.bottom() - anchor.bottom())
        .min(viewport.height() - 16.0)
        .max(48.0);
    egui::Popup::context_menu(response).id(id).show(|ui| {
        egui::ScrollArea::vertical()
            .max_height(max_height)
            .show(ui, body);
    });
}

pub fn column_menu(
    response: &egui::Response,
    id: egui::Id,
    locale: Locale,
    visible: impl Fn(Column) -> bool,
) -> Option<Column> {
    let mut picked = None;
    popup(response, id, |ui| {
        for column in Column::ALL.into_iter().chain(Column::EXTRA) {
            let label = column.header().text(locale);
            let button = egui::Button::new(label).selected(visible(column));
            let response = if column == Column::Name {
                ui.add_enabled(false, button)
            } else {
                ui.add(button)
            };
            if response.clicked() {
                picked = Some(column);
            }
        }
    });
    picked
}

pub struct AddressRow<'a> {
    pub path: &'a str,
    pub input: &'a mut String,
    pub id: egui::Id,
    pub focus: bool,
    pub up_label: &'a str,
    pub dropdown_label: &'a str,
    pub hint: &'a str,
    pub ancestors: Vec<String>,
    pub roots: &'a [String],
}

pub fn path_choice(
    ui: &mut egui::Ui,
    label: &str,
    indent: usize,
    icon: crate::chrome::Icon,
) -> bool {
    ui.horizontal(|ui| {
        ui.add_space(indent as f32 * 12.0);
        let rect = ui
            .allocate_exact_size(egui::vec2(11.0, 12.0), egui::Sense::hover())
            .0;
        crate::chrome::icon(ui, icon, rect, ui.visuals().text_color(), false);
        ui.button(label).clicked()
    })
    .inner
}

pub fn path_combo_surface(ui: &mut egui::Ui) {
    ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover())
        .1
        .widget_info(|| egui::WidgetInfo::new(egui::Role::List));
}

pub fn address_row(ui: &mut egui::Ui, row: AddressRow<'_>) -> (Option<String>, f32) {
    const FIELD_HEIGHT: f32 = 22.0;
    const FIELD_ICON: f32 = 16.0;
    const FIELD_GAP: f32 = 2.0;
    const FIELD_ARROW: f32 = 20.0;
    let AddressRow {
        path,
        input,
        id,
        focus,
        up_label,
        dropdown_label,
        hint,
        ancestors,
        roots,
    } = row;
    if focus {
        ui.memory_mut(|memory| memory.request_focus(id));
    }
    let mut navigate = None;
    let popup_id = id.with("path-combo");
    let row = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.spacing_mut().interact_size.y = FIELD_HEIGHT;
        ui.spacing_mut().button_padding.y = 1.0;
        let up = ui.add(
            egui::Button::new("")
                .frame(false)
                .min_size(egui::vec2(18.0, 18.0)),
        );
        up.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, up_label.to_owned()));
        crate::chrome::parent_arrow(ui, up.rect.center(), ui.visuals().text_color());
        if up.clicked()
            && let Some(parent) = sevenz_fm_core::parent_path(path)
        {
            navigate = Some(parent);
        }
        ui.add(egui::Separator::default().vertical().spacing(2.0));

        let (field_rect, surface) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), FIELD_HEIGHT),
            egui::Sense::hover(),
        );
        surface.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Group, true, "path field".to_owned())
        });
        let color = ui.visuals().text_color();
        let icon = if path == "/" {
            (crate::chrome::Icon::Drive, "path drive icon")
        } else {
            (crate::chrome::Icon::Folder, "path folder icon")
        };
        let mut dropdown = None;
        let mut field = None;
        let mut field_ui = ui.new_child(egui::UiBuilder::new().max_rect(field_rect));
        field_ui.spacing_mut().item_spacing.x = FIELD_GAP;
        field_ui.horizontal(|ui| {
            let (icon_rect, image) =
                ui.allocate_exact_size(egui::vec2(FIELD_ICON, FIELD_ICON), egui::Sense::hover());
            crate::chrome::icon(ui, icon.0, icon_rect, color, false);
            image.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Image, true, icon.1.to_owned())
            });
            let text_width =
                (field_rect.width() - FIELD_ICON - FIELD_ARROW - 2.0 * FIELD_GAP).max(8.0);
            let edit = ui.add(
                egui::TextEdit::singleline(input)
                    .id(id)
                    .hint_text(hint)
                    .frame(egui::Frame::NONE)
                    .font(egui::FontId::proportional(crate::theme::FONT_REGULAR))
                    .desired_width(text_width),
            );
            if (edit.has_focus() || edit.lost_focus())
                && ui.input(|i| i.key_pressed(egui::Key::Enter))
            {
                navigate = Some(input.clone());
            }
            field = Some(edit);
            let button = ui.add(
                egui::Button::new("")
                    .frame(false)
                    .min_size(egui::vec2(FIELD_ARROW, 18.0)),
            );
            button.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, dropdown_label.to_owned())
            });
            crate::chrome::combo_arrow(ui, button.rect.center(), color);
            dropdown = Some(button);
        });
        (up, dropdown, field, field_rect.max.y)
    });
    let row_rect = row.response.rect;
    let (up, dropdown, field, band_bottom) = row.inner;
    if let (Some(button), Some(_edit)) = (dropdown, field) {
        egui::Popup::menu(&button)
            .id(popup_id)
            .anchor(&up)
            .align(egui::RectAlign::BOTTOM_START)
            .align_alternatives(&[])
            .width(row_rect.width() - 10.0)
            .show(|ui| {
                let viewport = ui.ctx().content_rect();
                let max_height = (viewport.bottom() - band_bottom - 8.0)
                    .min(viewport.height() - 16.0)
                    .max(48.0);
                egui::ScrollArea::vertical()
                    .max_height(max_height)
                    .show(ui, |ui| {
                        path_combo_surface(ui);
                        for (depth, ancestor) in ancestors.iter().enumerate() {
                            let icon = if ancestor == "/" {
                                crate::chrome::Icon::Drive
                            } else {
                                crate::chrome::Icon::Folder
                            };
                            if path_choice(ui, ancestor, depth, icon) {
                                navigate = Some(ancestor.clone());
                            }
                        }
                        let extra: Vec<_> = roots
                            .iter()
                            .filter(|root| !ancestors.contains(root))
                            .collect();
                        if !extra.is_empty() {
                            ui.separator();
                            for root in extra {
                                let icon = if root.starts_with('/') {
                                    crate::chrome::Icon::Drive
                                } else {
                                    crate::chrome::Icon::Folder
                                };
                                if path_choice(ui, root, 0, icon) {
                                    navigate = Some(root.clone());
                                }
                            }
                        }
                    });
            });
    }
    (navigate, band_bottom)
}

pub fn panel_header(
    ui: &mut egui::Ui,
    row: AddressRow<'_>,
    pending: Option<&str>,
    locale: Locale,
) -> Option<String> {
    ui.spacing_mut().item_spacing.y = 0.0;
    let (navigate, band_bottom) = address_row(ui, row);
    if let Some(pending) = pending {
        ui.label(Str::Listing.fmt(locale, &[("{path}", pending)]));
    }
    let y = if pending.is_some() {
        ui.cursor().min.y
    } else {
        band_bottom
    };
    let edge = egui::Rect::from_min_max(
        egui::pos2(ui.max_rect().min.x, y),
        egui::pos2(ui.max_rect().max.x, y + 1.0),
    );
    ui.allocate_rect(edge, egui::Sense::hover());
    crate::chrome::row_separator(ui, edge);
    navigate
}

pub fn sidebar_pane(ui: &mut egui::Ui, width: f32, body: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        ui.set_width(width);
        let area = ui.max_rect();
        let id = crate::theme::current(ui.ctx());
        let dark = ui.visuals().dark_mode;
        ui.painter()
            .rect_filled(area, 0.0, crate::chrome::sidebar_fill(id, dark));
        body(ui);
        crate::chrome::frame(ui, area, false);
        crate::chrome::sidebar_elevation(ui, area);
    });
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ColumnLayout {
    order: Vec<Column>,
    widths: Vec<(Column, f32)>,
}

impl ColumnLayout {
    pub fn ordered(&self, columns: &[Column]) -> Vec<Column> {
        if self.order.is_empty() {
            return columns.to_vec();
        }
        let mut remaining: Vec<Column> = columns
            .iter()
            .copied()
            .filter(|column| *column != Column::Name)
            .collect();
        let mut ordered = Vec::new();
        if columns.contains(&Column::Name) {
            ordered.push(Column::Name);
        }
        for column in self.order.iter().copied() {
            if let Some(index) = remaining.iter().position(|item| *item == column) {
                ordered.push(remaining.remove(index));
            }
        }
        ordered.extend(remaining);
        ordered
    }

    fn sync(&mut self, columns: &[Column]) {
        if self.order.is_empty() {
            self.order = columns
                .iter()
                .copied()
                .filter(|column| *column != Column::Name)
                .collect();
            return;
        }
        self.order.retain(|column| columns.contains(column));
        for column in columns {
            if *column != Column::Name && !self.order.contains(column) {
                self.order.push(*column);
            }
        }
    }

    fn move_to(&mut self, source: Column, index: usize) {
        if source == Column::Name {
            return;
        }
        if let Some(from) = self.order.iter().position(|column| *column == source) {
            let column = self.order.remove(from);
            self.order.insert(index.min(self.order.len()), column);
        }
    }

    fn width(&self, column: Column) -> Option<f32> {
        self.widths
            .iter()
            .find(|(entry, _)| *entry == column)
            .map(|(_, width)| *width)
    }

    fn has_overrides(&self) -> bool {
        !self.widths.is_empty()
    }

    fn set_width(&mut self, column: Column, width: f32) {
        if let Some(entry) = self.widths.iter_mut().find(|(entry, _)| *entry == column) {
            entry.1 = width;
        } else {
            self.widths.push((column, width));
        }
    }
}

fn detail_content_width(ui: &egui::Ui, column: Column, rows: &[FsEntry], time: TimeDisplay) -> f32 {
    let font = detail_font(ui, DETAIL_NUMERIC_COLUMNS.contains(&column));
    let measured = |ui: &egui::Ui, text: &str| {
        egui::WidgetText::from(text.to_owned())
            .into_galley(
                ui,
                Some(egui::TextWrapMode::Extend),
                f32::INFINITY,
                egui::FontSelection::FontId(font.clone()),
            )
            .size()
            .x
            + 10.0
    };
    let mut width: f32 = 0.0;
    for row in rows {
        width = width.max(measured(ui, &column_value(row, column, time)));
    }
    if column == Column::Name {
        width += DETAIL_ICON_PAD + DETAIL_ICON_SIZE + DETAIL_ICON_GAP;
    }
    width
}

fn fit_widths(widths: &mut [f32], budget: f32) {
    const FLOOR: f32 = 24.0;
    let mut sum: f32 = widths.iter().sum();
    while sum > budget + 0.001 {
        let adjustable: Vec<usize> = (0..widths.len())
            .filter(|&index| widths[index] > FLOOR + 0.001)
            .collect();
        if adjustable.is_empty() {
            break;
        }
        let adjustable_sum: f32 = adjustable.iter().map(|&index| widths[index]).sum();
        let spare = sum - adjustable_sum;
        let target = budget - spare;
        if target <= 0.0 {
            for index in adjustable {
                widths[index] = FLOOR;
            }
            break;
        }
        let scale = target / adjustable_sum;
        sum = spare;
        for &index in &adjustable {
            widths[index] = (widths[index] * scale).max(FLOOR);
            sum += widths[index];
        }
    }
}

fn redistribute_widths(widths: &mut [f32], index: usize, target: f32) {
    let last = widths.len() - 1;
    let floor = |position: usize| if position == 0 { 60.0 } else { 24.0 };
    let absorber = if index == last { 0 } else { last };
    let capacity = (widths[absorber] - floor(absorber)).max(0.0);
    let upper = widths[index] + capacity;
    let new_width = target.clamp(floor(index), upper.max(floor(index)));
    let delta = new_width - widths[index];
    if index > 0 && index < last {
        widths[index] = new_width;
    }
    if index == last {
        widths[last] = new_width;
    } else {
        widths[last] -= delta;
    }
}

pub fn detail_widths(
    ui: &egui::Ui,
    layout: &ColumnLayout,
    columns: &[Column],
    rows: &[FsEntry],
    time: TimeDisplay,
    name_fraction: f32,
) -> (f32, Vec<f32>) {
    let available = ui.available_width();
    let mut widths: Vec<f32> = columns
        .iter()
        .skip(1)
        .map(|column| {
            layout
                .width(*column)
                .unwrap_or_else(|| detail_content_width(ui, *column, rows, time))
                .max(24.0)
        })
        .collect();
    let reserved = if layout.has_overrides() {
        60.0
    } else {
        (available * name_fraction).max(60.0)
    };
    fit_widths(&mut widths, (available - reserved).max(0.0));
    let name = (available - widths.iter().sum::<f32>()).max(60.0);
    (name, widths)
}

pub struct DetailHeader<'a> {
    pub id: egui::Id,
    pub locale: Locale,
    pub layout: &'a mut ColumnLayout,
    pub name_width: f32,
    pub columns: &'a [Column],
    pub widths: &'a [f32],
    pub rows: &'a [FsEntry],
    pub time: TimeDisplay,
    pub sorted: Option<(SortKey, bool)>,
}

pub fn detail_header(ui: &mut egui::Ui, header: DetailHeader<'_>) -> Vec<(Column, egui::Response)> {
    let DetailHeader {
        id,
        locale,
        layout,
        name_width,
        columns,
        widths,
        rows,
        time,
        sorted,
    } = header;
    layout.sync(columns);
    let mut headers = Vec::new();
    let mut rects = Vec::new();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (column, width) in std::iter::once((&Column::Name, &name_width))
            .chain(columns.iter().skip(1).zip(widths.iter()))
        {
            let label = column.header().text(locale);
            let sorted_column = sorted
                .filter(|(key, _)| column.sort_key() == Some(*key))
                .map(|(_, ascending)| ascending);
            let response = column_header(
                ui,
                id.with(format!("header-{column:?}")),
                label,
                *width,
                sorted_column,
            );
            rects.push(response.rect);
            headers.push((*column, response));
        }
    });
    for (index, rect) in rects.iter().enumerate().take(rects.len().saturating_sub(1)) {
        let boundary = rect.max.x;
        let strip = egui::Rect::from_min_max(
            egui::pos2(boundary - 3.0, rect.min.y),
            egui::pos2(boundary + 3.0, rect.max.y),
        );
        let column = headers[index].0;
        let response = ui.interact(
            strip,
            id.with(format!("divider-{column:?}")),
            egui::Sense::click_and_drag(),
        );
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeColumn);
        }
        let mut all: Vec<f32> = std::iter::once(name_width)
            .chain(widths.iter().copied())
            .collect();
        let target = if response.dragged() {
            Some(all[index] + response.drag_delta().x)
        } else if response.double_clicked() {
            Some(detail_content_width(ui, column, rows, time))
        } else {
            None
        };
        if let Some(target) = target {
            redistribute_widths(&mut all, index, target);
            for (position, &width) in all.iter().enumerate().skip(1) {
                if (width - widths[position - 1]).abs() > 0.001 {
                    layout.set_width(columns[position], width);
                }
            }
        }
    }
    let source_id = id.with("header-drag-source");
    for (column, response) in &headers {
        if *column != Column::Name && response.drag_started() {
            ui.ctx()
                .memory_mut(|memory| memory.data.insert_temp(source_id, *column));
        }
    }
    if headers.iter().any(|(_, response)| response.drag_stopped()) {
        let source = ui
            .ctx()
            .memory(|memory| memory.data.get_temp::<Column>(source_id));
        ui.ctx()
            .memory_mut(|memory| memory.data.remove::<Column>(source_id));
        if let (Some(source), Some(pointer)) = (source, ui.ctx().pointer_interact_pos()) {
            let index = headers
                .iter()
                .zip(rects.iter())
                .filter(|((column, _), rect)| {
                    *column != Column::Name && rect.center().x < pointer.x
                })
                .count();
            layout.move_to(source, index);
        }
    }
    headers
}

pub fn detail_band(ui: &egui::Ui, width: f32) -> egui::Rect {
    egui::Rect::from_min_size(ui.cursor().min, egui::vec2(width, DETAIL_ROW_HEIGHT))
}

pub const DETAIL_NUMERIC_COLUMNS: &[Column] = &[
    Column::Size,
    Column::PackedSize,
    Column::Folders,
    Column::Files,
    Column::Block,
    Column::Crc,
];

pub const ARCHIVE_NUMERIC_COLUMNS: &[Column] =
    &[Column::Size, Column::PackedSize, Column::Crc, Column::Block];

pub struct DetailRow<'a> {
    pub entry: &'a FsEntry,
    pub time: TimeDisplay,
    pub name_width: f32,
    pub columns: &'a [Column],
    pub widths: &'a [f32],
    pub numeric_columns: &'a [Column],
    pub selected: bool,
}

pub fn detail_row(ui: &mut egui::Ui, row: DetailRow<'_>) -> egui::Response {
    let DetailRow {
        entry,
        time,
        name_width,
        columns,
        widths,
        numeric_columns,
        selected,
    } = row;
    let response = detail_name_cell(
        ui,
        &entry.name,
        name_width,
        selected,
        crate::chrome::entry_icon(entry),
    );
    for (column, width) in columns.iter().skip(1).zip(widths.iter()) {
        detail_value_cell(
            ui,
            &column_value(entry, *column, time),
            *width,
            numeric_columns.contains(column),
            selected,
        );
    }
    response
}

pub fn menu_bar(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui)) {
    egui::menu::MenuBar::new().ui(ui, body);
}

fn menu_scroll_height(ui: &egui::Ui) -> f32 {
    let viewport = ui.ctx().content_rect();
    let reserved = ui.spacing().interact_size.y * 2.0 + 12.0;
    (viewport.height() - reserved).max(ui.spacing().interact_size.y * 2.0)
}

pub fn menu_button(
    ui: &mut egui::Ui,
    label: impl Into<egui::WidgetText>,
    body: impl FnOnce(&mut egui::Ui),
) {
    egui::menu::MenuButton::new(label.into()).ui(ui, |ui| {
        egui::ScrollArea::vertical()
            .max_height(menu_scroll_height(ui))
            .show(ui, body);
    });
}

pub fn sub_menu_button(
    ui: &mut egui::Ui,
    label: impl Into<egui::WidgetText>,
    body: impl FnOnce(&mut egui::Ui),
) {
    egui::menu::SubMenuButton::new(label.into()).ui(ui, |ui| {
        egui::ScrollArea::vertical()
            .max_height(menu_scroll_height(ui))
            .show(ui, body);
    });
}

pub fn toolbar_panel(
    ui: &mut egui::Ui,
    options: ViewOptions,
    rendered: &mut Vec<&'static str>,
    labels: [&'static str; 7],
) -> Option<ToolbarSlot> {
    let response =
        egui::Panel::top("toolbar").show(ui, |ui| toolbar(ui, options, rendered, labels));
    crate::chrome::frame(ui, response.response.rect, false);
    crate::chrome::elevation(ui, response.response.rect);
    response.inner
}

pub fn status_panel(ui: &mut egui::Ui, cells: &[String]) {
    egui::Panel::bottom("statusbar")
        .frame(egui::Frame::new().fill(ui.visuals().panel_fill))
        .show(ui, |ui| status_bar(ui, cells));
}
