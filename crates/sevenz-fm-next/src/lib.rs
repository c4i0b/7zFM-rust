use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::thread;
use std::time::UNIX_EPOCH;

use egui::Ui;
use fastframe_ui::{Button, Column, Input, Label, Look, Menu, Table, TableState, TextRole, Theme};
use sevenz_fm_core::{
    Entry, FsEntry, SortState, archive_entry_to_fs, child_entries, format_modified, format_size,
    is_archive_candidate, is_password_error, list_entries_with_password, sorted_entries,
};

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
    OpenArchive(PathBuf, Option<String>),
    Up,
    Refresh,
    Exit,
    SelectAll,
    DeselectAll,
    SetLook(LookId),
    About,
    Activate(usize),
    NotImplemented(&'static str),
}

enum Listing {
    Loaded {
        path: PathBuf,
        entries: Vec<Entry>,
        password: Option<String>,
    },
    Failed {
        path: PathBuf,
        message: String,
        password: bool,
    },
}

struct Archive {
    path: PathBuf,
    entries: Vec<Entry>,
    folder: String,
    password: Option<String>,
}

struct PasswordPrompt {
    path: PathBuf,
    message: String,
    value: String,
}

impl std::fmt::Debug for PasswordPrompt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PasswordPrompt")
            .field("path", &self.path)
            .field("message", &self.message)
            .field("value", &"<redacted>")
            .finish()
    }
}

pub struct App {
    pub path: PathBuf,
    pub entries: Vec<FsEntry>,
    pub table: TableState,
    pub look: LookId,
    pub about_open: bool,
    pub last_command: Option<Command>,
    archive: Option<Archive>,
    error: Option<String>,
    password_prompt: Option<PasswordPrompt>,
    pending: Option<Receiver<Listing>>,
    ctx: Option<egui::Context>,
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
            archive: None,
            error: None,
            password_prompt: None,
            pending: None,
            ctx: None,
            lister,
            look_applied: None,
            exit: false,
        };
        app.load_folder(path);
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
            archive: None,
            error: None,
            password_prompt: None,
            pending: None,
            ctx: None,
            lister: Arc::new(|_| Ok(Vec::new())),
            look_applied: None,
            exit: false,
        }
    }

    pub fn dispatch(&mut self, command: Command) {
        self.last_command = Some(command.clone());
        match command {
            Command::Navigate(path) => {
                if path.is_dir() {
                    self.archive = None;
                    self.load_folder(path);
                } else if path.is_file() {
                    self.open_archive(path, None);
                } else {
                    self.error = Some(format!("path not found: {}", path.display()));
                }
            }
            Command::OpenArchive(path, password) => self.open_archive(path, password),
            Command::Up => self.up(),
            Command::Refresh => self.refresh(),
            Command::Exit => self.exit = true,
            Command::SelectAll => self
                .table
                .selection
                .set(0..self.visible_entries().len() as u64),
            Command::DeselectAll => self.table.selection.clear(),
            Command::SetLook(look) => self.look = look,
            Command::About => self.about_open = true,
            Command::Activate(row) => self.activate(row),
            Command::NotImplemented(label) => {
                self.error = Some(format!("{label} is not implemented in this build"));
            }
        }
    }

    pub fn visible_entries(&self) -> Vec<FsEntry> {
        let Some(archive) = &self.archive else {
            return self.entries.clone();
        };
        let mut rows = vec![FsEntry {
            name: "..".into(),
            is_dir: true,
            size: None,
            modified: None,
            created: None,
            folders: None,
            files: None,
            archive: None,
        }];
        rows.extend(
            child_entries(&archive.entries, &archive.folder)
                .iter()
                .map(archive_entry_to_fs),
        );
        rows
    }

    pub fn display_path(&self) -> String {
        let Some(archive) = &self.archive else {
            return self.path.display().to_string();
        };
        if archive.folder.is_empty() {
            archive.path.display().to_string()
        } else {
            format!("{}/{}", archive.path.display(), archive.folder)
        }
    }

    pub fn archive_path(&self) -> Option<&Path> {
        self.archive.as_ref().map(|archive| archive.path.as_path())
    }

    fn load_folder(&mut self, path: PathBuf) {
        let Ok(mut entries) = (self.lister)(&path) else {
            self.error = Some(format!("cannot list {}", path.display()));
            return;
        };
        entries = sorted_entries(&entries, SortState::default());
        self.path = path;
        self.entries = entries;
        self.table.selection.clear();
        self.error = None;
    }

    fn open_archive(&mut self, path: PathBuf, password: Option<String>) {
        let (tx, rx) = std::sync::mpsc::channel();
        let worker_path = path.clone();
        let worker_password = password.clone();
        thread::spawn(move || {
            let result = list_entries_with_password(&worker_path, worker_password.as_deref());
            let message = match result {
                Ok(entries) => Listing::Loaded {
                    path: worker_path,
                    entries,
                    password: worker_password,
                },
                Err(error) => {
                    let text = error.to_string();
                    Listing::Failed {
                        path: worker_path,
                        password: is_password_error(&text),
                        message: text,
                    }
                }
            };
            let _ = tx.send(message);
        });
        self.pending = Some(rx);
        self.error = None;
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
    }

    fn up(&mut self) {
        if let Some(archive) = &mut self.archive {
            if archive.folder.is_empty() {
                let parent = archive.path.parent().map(Path::to_path_buf);
                self.archive = None;
                if let Some(parent) = parent {
                    self.load_folder(parent);
                }
            } else {
                archive.folder = archive
                    .folder
                    .rsplit_once('/')
                    .map_or_else(String::new, |(parent, _)| parent.to_owned());
                self.table.selection.clear();
            }
            return;
        }
        if let Some(parent) = self.path.parent() {
            self.load_folder(parent.to_path_buf());
        }
    }

    fn refresh(&mut self) {
        if let Some(archive) = &self.archive {
            let path = archive.path.clone();
            let password = archive.password.clone();
            self.open_archive(path, password);
        } else {
            self.load_folder(self.path.clone());
        }
    }

    fn activate(&mut self, row: usize) {
        let Some(entry) = self.visible_entries().get(row).cloned() else {
            return;
        };
        if entry.name == ".." {
            self.up();
        } else if entry.is_dir {
            if let Some(archive) = &mut self.archive {
                archive.folder = if archive.folder.is_empty() {
                    entry.name
                } else {
                    format!("{}/{}", archive.folder, entry.name)
                };
                self.table.selection.clear();
            } else {
                let path = self.path.join(&entry.name);
                self.load_folder(path);
            }
        } else if is_archive_candidate(&entry.name) {
            if self.archive.is_some() {
                self.error = Some("nested archives are not implemented in this build".into());
            } else {
                let path = self.path.join(&entry.name);
                self.open_archive(path, None);
            }
        }
    }

    fn drain_pending(&mut self) {
        let Some(receiver) = &self.pending else {
            return;
        };
        loop {
            match receiver.try_recv() {
                Ok(Listing::Loaded {
                    path,
                    entries,
                    password,
                }) => {
                    self.archive = Some(Archive {
                        path,
                        entries,
                        folder: String::new(),
                        password,
                    });
                    self.entries.clear();
                    self.table.selection.clear();
                    self.error = None;
                }
                Ok(Listing::Failed {
                    path,
                    message,
                    password,
                }) => {
                    if password {
                        self.password_prompt = Some(PasswordPrompt {
                            path,
                            message,
                            value: String::new(),
                        });
                    } else {
                        self.error = Some(message);
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.pending = None;
                    break;
                }
            }
        }
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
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
                commands.push(Command::NotImplemented("Favorites"));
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
                commands.push(Command::NotImplemented(label));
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
                commands.push(Command::NotImplemented(label));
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

fn file_table(ui: &mut Ui, table: &mut TableState, entries: &[FsEntry]) -> usize {
    let columns = [
        Column::new("name", "Name").width(260.0).fill().sortable(),
        Column::new("size", "Size")
            .width(100.0)
            .text_right()
            .sortable(),
        Column::new("modified", "Modified").width(180.0).sortable(),
    ];
    let response = Table::new(table, &columns)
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
    response.activated.unwrap_or(usize::MAX)
}

fn status_bar(ui: &mut Ui, entries: &[FsEntry], table: &TableState, error: Option<&str>) {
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
        if let Some(error) = error {
            ui.colored_label(egui::Color32::RED, error);
        }
    });
}

fn password_dialog(ui: &mut Ui, app: &mut App) {
    let Some(mut prompt) = app.password_prompt.take() else {
        return;
    };
    let mut submit = false;
    let mut cancel = false;
    egui::Window::new("Enter password")
        .collapsible(false)
        .resizable(false)
        .show(ui.ctx(), |ui| {
            ui.label(prompt.message.as_str());
            ui.add(egui::TextEdit::singleline(&mut prompt.value).password(true));
            ui.horizontal(|ui| {
                submit = ui.button("OK").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
    if submit {
        let value = std::mem::take(&mut prompt.value);
        let path = prompt.path.clone();
        app.dispatch(Command::OpenArchive(path, Some(value)));
    } else if cancel {
        app.password_prompt = None;
    } else {
        app.password_prompt = Some(prompt);
    }
}

pub fn render(ui: &mut Ui, app: &mut App) {
    app.ctx = Some(ui.ctx().clone());
    if app.look_applied != Some(app.look) {
        apply_look(ui.ctx(), app.look);
        app.look_applied = Some(app.look);
    }
    app.drain_pending();

    let mut path = app.display_path();
    let entries = app.visible_entries();
    let mut commands = Vec::new();
    let mut table = std::mem::take(&mut app.table);
    let activated = ui
        .vertical(|ui| {
            menu_bar(ui, &mut commands);
            toolbar(ui, &mut commands);
            address(ui, &mut path, &mut commands);
            let activated = file_table(ui, &mut table, &entries);
            status_bar(ui, &entries, &table, app.error.as_deref());
            activated
        })
        .inner;
    app.table = table;
    if activated != usize::MAX {
        commands.push(Command::Activate(activated));
    }
    for command in commands {
        app.dispatch(command);
    }
    password_dialog(ui, app);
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
