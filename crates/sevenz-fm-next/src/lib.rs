use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use egui::Ui;
use fastframe_ui::{Button, Column, Input, Label, Look, Menu, Table, TableState, TextRole, Theme};
use sevenz_fm_core::{FsEntry, SortState, format_modified, format_size, sorted_entries};

fastframe_icons::icons! {
    pub enum Icon {
        prefix: "z7fm-",
        directory: "icons/",
        Add => lucide "plus",
        Extract => lucide "copy",
        Test => lucide "eye",
        Copy => lucide "copy",
        Move => lucide "arrow-left",
        Delete => lucide "trash-2",
        Info => lucide "info",
        Up => lucide "chevron-up",
        Down => lucide "chevron-down",
    }
}

pub type Lister = Arc<dyn Fn(&Path) -> io::Result<Vec<FsEntry>> + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookId {
    Fastframe,
    Shadcn,
    Studio,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Navigate(PathBuf),
    Up,
    Refresh,
    Exit,
    SelectAll,
    DeselectAll,
    SetLook(LookId),
    About,
}

pub struct App {
    pub path: PathBuf,
    pub entries: Vec<FsEntry>,
    pub table: TableState,
    pub look: LookId,
    pub about_open: bool,
    pub last_command: Option<Command>,
    lister: Lister,
    look_applied: Option<LookId>,
    exit: bool,
}

impl App {
    pub fn new(lister: Lister) -> Self {
        let path = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let mut app = Self {
            path: path.clone(),
            entries: Vec::new(),
            table: TableState::default(),
            look: LookId::Fastframe,
            about_open: false,
            last_command: None,
            lister,
            look_applied: None,
            exit: false,
        };
        app.load(path);
        app
    }

    pub fn with_entries(path: PathBuf, entries: Vec<FsEntry>) -> Self {
        Self {
            path,
            entries,
            table: TableState::default(),
            look: LookId::Fastframe,
            about_open: false,
            last_command: None,
            lister: Arc::new(|_| Ok(Vec::new())),
            look_applied: None,
            exit: false,
        }
    }

    pub fn dispatch(&mut self, command: Command) {
        self.last_command = Some(command.clone());
        match command {
            Command::Navigate(path) => self.load(path),
            Command::Up => {
                if let Some(parent) = self.path.parent() {
                    self.load(parent.to_path_buf());
                }
            }
            Command::Refresh => self.load(self.path.clone()),
            Command::Exit => self.exit = true,
            Command::SelectAll => self.table.selection.set(0..self.entries.len() as u64),
            Command::DeselectAll => self.table.selection.clear(),
            Command::SetLook(look) => self.look = look,
            Command::About => self.about_open = true,
        }
    }

    fn load(&mut self, path: PathBuf) {
        let Ok(mut entries) = (self.lister)(&path) else {
            return;
        };
        entries = sorted_entries(&entries, SortState::default());
        self.path = path;
        self.entries = entries;
        self.table.selection.clear();
    }
}

pub fn list_directory(path: &Path) -> io::Result<Vec<FsEntry>> {
    let mut entries = Vec::new();
    for entry in std::fs::read_dir(path)? {
        let entry = entry?;
        let metadata = std::fs::symlink_metadata(entry.path())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_dir = metadata.file_type().is_dir();
        entries.push(FsEntry {
            name,
            is_dir,
            size: (!is_dir).then_some(metadata.len()),
            modified: metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs()),
            created: None,
            folders: None,
            files: None,
            archive: None,
        });
    }
    Ok(entries)
}

pub fn setup(ctx: &egui::Context) {
    egui_extras::install_image_loaders(ctx);
    fastframe_icons::install::<Icon>(ctx);

    let mut fonts = fastframe_fonts::FontSetup::default().definitions();
    let rendering = fastframe_text::detect();
    rendering.apply_to(&mut fonts);
    ctx.set_fonts(fonts);
    ctx.all_styles_mut(|style| rendering.apply_to_visuals(&mut style.visuals));
    ctx.set_theme(egui::Theme::Light);
}

pub fn setup_test(ctx: &egui::Context) {
    egui_extras::install_image_loaders(ctx);
    fastframe_icons::install::<Icon>(ctx);
    ctx.set_theme(egui::Theme::Light);
}

fn apply_look(ctx: &egui::Context, look: LookId) {
    let look = match look {
        LookId::Fastframe => Look::fastframe().with_theme(Theme::fastframe()),
        LookId::Shadcn => Look::shadcn().with_theme(Theme::neutral()),
        LookId::Studio => Look::studio().with_theme(Theme::studio()),
    };
    fastframe_ui::set_look(ctx, look);
}

fn menu_button(ui: &mut Ui, label: &str) -> egui::Response {
    ui.add(Button::new(label).small())
}

fn menu_bar(ui: &mut Ui, commands: &mut Vec<Command>) {
    ui.horizontal(|ui| {
        let file = menu_button(ui, "File");
        Menu::new().show(&file, |menu| {
            if menu.item("Exit").clicked() {
                commands.push(Command::Exit);
            }
        });

        let edit = menu_button(ui, "Edit");
        Menu::new().show(&edit, |menu| {
            if menu.item("Select All").clicked() {
                commands.push(Command::SelectAll);
            }
            if menu.item("Deselect All").clicked() {
                commands.push(Command::DeselectAll);
            }
        });

        let view = menu_button(ui, "View");
        Menu::new().show(&view, |menu| {
            if menu.item("Refresh").clicked() {
                commands.push(Command::Refresh);
            }
        });

        let favorites = menu_button(ui, "Favorites");
        Menu::new().show(&favorites, |menu| {
            if menu.item("Add current folder").clicked() {
                commands.push(Command::Refresh);
            }
        });

        let tools = menu_button(ui, "Tools");
        Menu::new().show(&tools, |menu| {
            if menu.item("Fastframe look").clicked() {
                commands.push(Command::SetLook(LookId::Fastframe));
            }
            if menu.item("Shadcn look").clicked() {
                commands.push(Command::SetLook(LookId::Shadcn));
            }
            if menu.item("Studio look").clicked() {
                commands.push(Command::SetLook(LookId::Studio));
            }
        });

        let help = menu_button(ui, "Help");
        Menu::new().show(&help, |menu| {
            if menu.item("About").clicked() {
                commands.push(Command::About);
            }
        });
    });
}

fn toolbar(ui: &mut Ui, commands: &mut Vec<Command>) {
    let color = fastframe_ui::tokens(ui.ctx()).foreground;
    ui.horizontal(|ui| {
        for (icon, label) in [
            (Icon::Add, "Add"),
            (Icon::Extract, "Extract"),
            (Icon::Test, "Test"),
        ] {
            if ui
                .add(Button::new(label).small().icon(icon.image(color, 16.0)))
                .clicked()
            {
                commands.push(Command::Refresh);
            }
        }
        ui.add(egui::Separator::default().vertical());
        for (icon, label) in [
            (Icon::Copy, "Copy"),
            (Icon::Move, "Move"),
            (Icon::Delete, "Delete"),
            (Icon::Info, "Info"),
        ] {
            if ui
                .add(Button::new(label).small().icon(icon.image(color, 16.0)))
                .clicked()
            {
                commands.push(Command::Refresh);
            }
        }
    });
}

fn address(ui: &mut Ui, path: &mut String, commands: &mut Vec<Command>) {
    let color = fastframe_ui::tokens(ui.ctx()).foreground;
    ui.horizontal(|ui| {
        if ui
            .add(
                Button::icon_only(Icon::Up.image(color, 14.0))
                    .small()
                    .tooltip("Up"),
            )
            .clicked()
        {
            commands.push(Command::Up);
        }
        let width = ui.available_width() - 72.0;
        let response = Input::new(path)
            .small()
            .width(width)
            .accessibility_label("Address")
            .show(ui);
        if response.submitted {
            commands.push(Command::Navigate(PathBuf::from(path.clone())));
        }
        if ui
            .add(
                Button::icon_only(Icon::Down.image(color, 14.0))
                    .small()
                    .tooltip("Open folder"),
            )
            .clicked()
        {
            commands.push(Command::Navigate(PathBuf::from(path.clone())));
        }
    });
}

fn file_table(ui: &mut Ui, table: &mut TableState, entries: &[FsEntry]) {
    let columns = [
        Column::new("name", "Name").width(260.0).fill().sortable(),
        Column::new("size", "Size")
            .width(100.0)
            .text_right()
            .sortable(),
        Column::new("modified", "Modified").width(180.0).sortable(),
    ];
    Table::new(table, &columns)
        .max_height(f32::INFINITY)
        .row_height(24.0)
        .reorder_columns(true)
        .show_cells(ui, entries.len(), |ui, cell| {
            let entry = &entries[cell.row];
            match cell.column {
                0 => cell.label(ui, entry.name.as_str()),
                1 => cell.label(ui, entry.size.map_or_else(String::new, format_size)),
                _ => cell.label(ui, entry.modified.map_or_else(String::new, format_modified)),
            };
        });
}

fn status_bar(ui: &mut Ui, entries: &[FsEntry], table: &TableState) {
    let selected = table.selection.len();
    let focused = table
        .selection
        .cursor()
        .and_then(|key| entries.get(key as usize));
    let parts = [
        format!("{selected} / {} object(s) selected", entries.len()),
        focused
            .and_then(|entry| entry.size)
            .map_or_else(String::new, format_size),
        focused
            .and_then(|entry| entry.modified)
            .map_or_else(String::new, format_modified),
    ];
    ui.horizontal(|ui| {
        for part in parts {
            ui.add(Label::new(part).font(TextRole::Caption));
            ui.add(egui::Separator::default().vertical());
        }
    });
}

pub fn render(ui: &mut Ui, app: &mut App) {
    if app.look_applied != Some(app.look) {
        apply_look(ui.ctx(), app.look);
        app.look_applied = Some(app.look);
    }
    let mut path = app.path.display().to_string();
    let mut commands = Vec::new();
    ui.vertical(|ui| {
        menu_bar(ui, &mut commands);
        toolbar(ui, &mut commands);
        address(ui, &mut path, &mut commands);
        file_table(ui, &mut app.table, &app.entries);
        status_bar(ui, &app.entries, &app.table);
    });
    for command in commands {
        app.dispatch(command);
    }
    if app.about_open {
        egui::Window::new("About 7-Zip")
            .collapsible(false)
            .resizable(false)
            .show(ui.ctx(), |ui| {
                ui.label("7zFM-rust");
                ui.label("A 7-Zip file manager built with egui and fastframe");
                if ui.button("OK").clicked() {
                    app.about_open = false;
                }
            });
    }
    if app.exit {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let background = fastframe_ui::tokens(ui.ctx()).background;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(background))
            .show(ui, |ui| render(ui, self));
    }
}
