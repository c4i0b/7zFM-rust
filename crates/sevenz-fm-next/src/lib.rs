use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::thread;
use std::time::UNIX_EPOCH;

use egui::Ui;
use fastframe_ui::{
    Button, ButtonGroup, Column, Input, Label, Look, Menu, MenuItem, Table,
    TableHeaderConfiguration, TableRowConfiguration, TableState, TableStyle, TextRole, Theme,
};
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
        Folder => "folder",
        File => "file",
        ArchiveFile => "file-archive",
        CodeFile => "file-code",
        ImageFile => "file-image",
        TextFile => "file-text",
    }
}

pub type Lister = Arc<dyn Fn(&Path) -> io::Result<Vec<FsEntry>> + Send + Sync>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Navigate(PathBuf),
    OpenArchive(PathBuf, Option<String>),
    Up,
    Refresh,
    Exit,
    SelectAll,
    DeselectAll,
    SetMode(egui::ThemePreference),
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
    pub mode: egui::ThemePreference,
    pub about_open: bool,
    pub last_command: Option<Command>,
    archive: Option<Archive>,
    error: Option<String>,
    password_prompt: Option<PasswordPrompt>,
    pending: Option<Receiver<Listing>>,
    ctx: Option<egui::Context>,
    lister: Lister,
    icon_theme: Option<String>,
    installed_themes: Vec<String>,
    theme_candidates: Vec<String>,
    icon_cache: HashMap<String, Vec<u8>>,
    background: egui::Color32,
    exit: bool,
}

impl App {
    pub fn new(lister: Lister) -> Self {
        let path = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let mut app = Self {
            path: path.clone(),
            entries: Vec::new(),
            table: TableState::default(),
            mode: egui::ThemePreference::System,
            about_open: false,
            last_command: None,
            archive: None,
            error: None,
            password_prompt: None,
            pending: None,
            ctx: None,
            lister,
            icon_theme: None,
            installed_themes: Vec::new(),
            theme_candidates: Vec::new(),
            icon_cache: HashMap::new(),
            background: egui::Color32::WHITE,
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
            mode: egui::ThemePreference::System,
            about_open: false,
            last_command: None,
            archive: None,
            error: None,
            password_prompt: None,
            pending: None,
            ctx: None,
            lister: Arc::new(|_| Ok(Vec::new())),
            icon_theme: None,
            installed_themes: Vec::new(),
            theme_candidates: Vec::new(),
            icon_cache: HashMap::new(),
            background: egui::Color32::WHITE,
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
                    if is_archive_candidate(&path.to_string_lossy()) {
                        self.open_archive(path, None);
                    } else {
                        self.error = Some(format!("not an archive: {}", path.display()));
                    }
                } else if let Some(archive) = &mut self.archive {
                    let text = path.to_string_lossy().replace('\\', "/");
                    let base = archive.path.display().to_string();
                    if text == base {
                        archive.folder.clear();
                        self.table.selection.clear();
                        self.error = None;
                    } else if let Some(folder) = text.strip_prefix(&format!("{base}/")) {
                        archive.folder = folder.trim_end_matches('/').to_owned();
                        self.table.selection.clear();
                        self.error = None;
                    } else {
                        self.error = Some(format!("path not found: {}", path.display()));
                    }
                } else {
                    self.error = Some(format!("path not found: {}", path.display()));
                }
            }
            Command::OpenArchive(path, password) => self.open_archive(path, password),
            Command::Up => self.up(),
            Command::Refresh => self.refresh(),
            Command::Exit => self.exit = true,
            Command::SelectAll => {
                let first = usize::from(self.archive.is_some());
                let count = self.visible_entries().len();
                self.table.selection.set(first as u64..count as u64);
            }
            Command::DeselectAll => self.table.selection.clear(),
            Command::SetMode(mode) => {
                self.mode = mode;
                if let Some(ctx) = &self.ctx {
                    ctx.set_theme(mode);
                }
            }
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

    pub fn is_listing(&self) -> bool {
        self.pending.is_some()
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
        let mut received = false;
        loop {
            match receiver.try_recv() {
                Ok(Listing::Loaded {
                    path,
                    entries,
                    password,
                }) => {
                    received = true;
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
                    received = true;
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
            if received {
                ctx.request_repaint();
            } else if self.pending.is_some() {
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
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
    fastframe_ui::set_look(ctx, Look::studio().with_theme(Theme::studio()));
    ctx.set_theme(egui::ThemePreference::System);
    ctx.set_zoom_factor(1.15);
}

pub fn setup_test(ctx: &egui::Context) {
    egui_extras::install_image_loaders(ctx);
    fastframe_icons::install::<Icon>(ctx);
    fastframe_ui::set_look(ctx, Look::studio().with_theme(Theme::studio()));
    ctx.set_theme(egui::ThemePreference::System);
    ctx.set_zoom_factor(1.15);
}

fn menu_button(ui: &mut Ui, label: &str) -> egui::Response {
    ui.add(Button::new(label).small())
}

fn menu_bar(ui: &mut Ui, commands: &mut Vec<Command>, mode: egui::ThemePreference) {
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
            menu.submenu("Appearance", |menu| {
                for (label, value) in [
                    ("Automatic", egui::ThemePreference::System),
                    ("Light", egui::ThemePreference::Light),
                    ("Dark", egui::ThemePreference::Dark),
                ] {
                    if menu
                        .add(MenuItem::new(label).checked(mode == value))
                        .clicked()
                    {
                        commands.push(Command::SetMode(value));
                    }
                }
            });
        });

        let favorites = menu_button(ui, "Favorites");
        Menu::new().show(&favorites, |menu| {
            if menu.item("Add current folder").clicked() {
                commands.push(Command::NotImplemented("Favorites"));
            }
        });

        let tools = menu_button(ui, "Tools");
        Menu::new().show(&tools, |menu| {
            if menu.item("Options").clicked() {
                commands.push(Command::NotImplemented("Options"));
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
    let archive = [
        (Icon::Add, "Add"),
        (Icon::Extract, "Extract"),
        (Icon::Test, "Test"),
    ];
    let standard = [
        (Icon::Copy, "Copy"),
        (Icon::Move, "Move"),
        (Icon::Delete, "Delete"),
        (Icon::Info, "Info"),
    ];
    ui.horizontal(|ui| {
        let group = ButtonGroup::new()
            .buttons(
                archive
                    .iter()
                    .map(|(icon, label)| Button::new(*label).small().icon(icon.image(color, 16.0))),
            )
            .show(ui);
        if let Some(index) = group.clicked {
            commands.push(Command::NotImplemented(archive[index].1));
        }
        ui.add(egui::Separator::default().vertical());
        let group = ButtonGroup::new()
            .buttons(
                standard
                    .iter()
                    .map(|(icon, label)| Button::new(*label).small().icon(icon.image(color, 16.0))),
            )
            .show(ui);
        if let Some(index) = group.clicked {
            commands.push(Command::NotImplemented(standard[index].1));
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
        let response = Input::new(path)
            .small()
            .accessibility_label("Address")
            .show(ui);
        if response.submitted {
            commands.push(Command::Navigate(PathBuf::from(path.clone())));
        }
    });
}

fn theme_candidates() -> Vec<String> {
    let mut preferred = Vec::new();
    if let Ok(theme) = std::env::var("GTK_THEME") {
        preferred.push(theme);
    }
    if let Some(theme) = freedesktop_icons::default_theme_gtk() {
        preferred.push(theme);
    }
    preferred
}

fn icon_theme(installed: &[String], candidates: &[String]) -> Option<String> {
    candidates
        .iter()
        .find(|theme| installed.contains(theme))
        .cloned()
        .or_else(|| installed.first().cloned())
}

fn system_icon(
    name: &str,
    theme: Option<&str>,
    cache: &mut HashMap<String, Vec<u8>>,
) -> Option<egui::Image<'static>> {
    let bytes = if let Some(bytes) = cache.get(name) {
        bytes.clone()
    } else {
        let mut lookup = freedesktop_icons::lookup(name)
            .with_size(16)
            .force_svg()
            .with_cache();
        if let Some(theme) = theme {
            lookup = lookup.with_theme(theme);
        }
        let path = lookup.find()?;
        let bytes = std::fs::read(path).ok()?;
        cache.insert(name.to_owned(), bytes.clone());
        bytes
    };
    Some(egui::Image::from_bytes(
        format!("bytes://z7fm-{name}.svg"),
        bytes,
    ))
}

static PLAIN_TABLE_STYLE: PlainTableStyle = PlainTableStyle;

struct PlainTableStyle;

impl TableStyle for PlainTableStyle {
    fn paint_row(&self, row: &TableRowConfiguration<'_>) {
        let theme = row.theme;
        let fill = if row.state.selected {
            theme.table.active
        } else if row.state.hovered {
            theme.table.hover
        } else if row.state.striped {
            theme.table.even
        } else {
            egui::Color32::TRANSPARENT
        };
        row.paint_fill(fill);
        if row.state.selected {
            row.paint_outline(egui::Stroke::new(1.0, theme.table.active_border));
        }
        let stroke = egui::Stroke::new(1.0, theme.table.row_border);
        row.painter()
            .hline(row.rect.x_range(), row.rect.top() + 0.5, stroke);
        if !row.divider {
            row.painter()
                .hline(row.rect.x_range(), row.rect.bottom() - 0.5, stroke);
        }
    }

    fn paint_header(&self, header: &TableHeaderConfiguration<'_>) {
        header.paint_title(None);
    }
}

fn entry_icon(entry: &FsEntry) -> (Icon, &'static str, &'static [&'static str]) {
    if entry.is_dir {
        return (Icon::Folder, "Folder", &["folder", "inode-directory"]);
    }
    if is_archive_candidate(&entry.name) {
        return (
            Icon::ArchiveFile,
            "Archive",
            &["application-zip", "package-x-generic"],
        );
    }
    let extension = Path::new(&entry.name)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "c" | "cpp" | "h" | "js" | "json" | "py" | "rs" | "sh" | "toml" | "ts" => {
            (Icon::CodeFile, "Code", &["text-x-script", "text-x-generic"])
        }
        "bmp" | "gif" | "ico" | "jpeg" | "jpg" | "png" | "svg" | "webp" => {
            (Icon::ImageFile, "Image", &["image-x-generic"])
        }
        "log" | "md" | "rst" | "txt" => (Icon::TextFile, "Text", &["text-x-generic"]),
        _ => (Icon::File, "File", &["text-x-generic"]),
    }
}

fn row_image(
    entry: &FsEntry,
    theme: Option<&str>,
    color: egui::Color32,
    cache: &mut HashMap<String, Vec<u8>>,
) -> (egui::Image<'static>, &'static str) {
    let (fallback, alt, names) = entry_icon(entry);
    for name in names {
        if let Some(image) = system_icon(name, theme, cache) {
            return (image, alt);
        }
    }
    (fallback.image(color, 16.0), alt)
}

fn file_table(
    ui: &mut Ui,
    table: &mut TableState,
    entries: &[FsEntry],
    theme: Option<&str>,
    cache: &mut HashMap<String, Vec<u8>>,
) -> (Option<usize>, bool) {
    let columns = [
        Column::new("name", "Name")
            .width(260.0)
            .fill()
            .sortable()
            .text_center(true),
        Column::new("size", "Size")
            .width(100.0)
            .text_center(true)
            .sortable(),
        Column::new("modified", "Modified")
            .width(180.0)
            .text_center(true)
            .sortable(),
    ];
    let max_height = ui.available_height();
    let response = Table::new(table, &columns)
        .max_height(max_height)
        .row_height(24.0)
        .reorder_columns(true)
        .style(&PLAIN_TABLE_STYLE)
        .app_selection(true)
        .show_cells(ui, entries.len(), |ui, cell| {
            let entry = &entries[cell.row];
            match cell.column {
                0 => {
                    let color = fastframe_ui::tokens(ui.ctx()).foreground;
                    let (image, alt) = row_image(entry, theme, color, cache);
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(image.alt_text(alt));
                        cell.label(ui, entry.name.as_str());
                    });
                }
                1 => {
                    cell.label(ui, entry.size.map_or_else(String::new, format_size));
                }
                _ => {
                    cell.label(ui, entry.modified.map_or_else(String::new, format_modified));
                }
            };
        });
    let picked = response.picked.is_some();
    if let Some((row, pick)) = response.picked {
        table
            .selection
            .pick(row, pick, entries.len(), |row| row as u64);
    }
    (response.activated, picked)
}

fn status_bar(ui: &mut Ui, entries: &[FsEntry], table: &TableState, error: Option<&str>) {
    let selected = table.selection.len();
    let selected_size: u64 = table
        .selection
        .keys()
        .filter_map(|key| entries.get(key as usize))
        .filter_map(|entry| entry.size)
        .sum();
    let focused = table
        .selection
        .cursor()
        .and_then(|key| entries.get(key as usize));
    let parts = [
        format!("{selected} / {} object(s) selected", entries.len()),
        format_size(selected_size),
        focused
            .and_then(|entry| entry.size)
            .map_or_else(String::new, format_size),
        focused
            .and_then(|entry| entry.modified)
            .map_or_else(String::new, format_modified),
    ];
    ui.horizontal(|ui| {
        ui.add_space(8.0);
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
    app.background = fastframe_ui::tokens(ui.ctx()).background;
    app.drain_pending();

    if app.installed_themes.is_empty() {
        app.installed_themes = freedesktop_icons::list_themes();
        app.theme_candidates = theme_candidates();
    }
    let resolved = icon_theme(&app.installed_themes, &app.theme_candidates);
    if resolved != app.icon_theme {
        app.icon_theme = resolved.clone();
        app.icon_cache.clear();
    }
    let theme = resolved;
    let mut path = app.display_path();
    let entries = app.visible_entries();
    let mut commands = Vec::new();
    let mut table = std::mem::take(&mut app.table);
    let mut icon_cache = std::mem::take(&mut app.icon_cache);
    egui::Panel::top("menu").show(ui, |ui| menu_bar(ui, &mut commands, app.mode));
    egui::Panel::top("toolbar").show(ui, |ui| toolbar(ui, &mut commands));
    egui::Panel::top("address").show(ui, |ui| {
        address(ui, &mut path, &mut commands);
    });
    egui::Panel::bottom("status")
        .frame(egui::Frame::NONE)
        .show(ui, |ui| {
            status_bar(ui, &entries, &table, app.error.as_deref());
        });
    let central = egui::CentralPanel::default().show(ui, |ui| {
        file_table(ui, &mut table, &entries, theme.as_deref(), &mut icon_cache)
    });
    let activated = central.inner.0;
    let picked = central.inner.1;
    let click_in_list = ui.input(|input| {
        input.pointer.primary_clicked()
            && input
                .pointer
                .latest_pos()
                .is_some_and(|pos| central.response.rect.contains(pos))
    });
    if click_in_list && !picked {
        table.selection.clear();
    }

    app.table = table;
    app.icon_cache = icon_cache;
    if let Some(row) = activated {
        commands.push(Command::Activate(row));
    }
    for command in commands {
        app.dispatch(command);
    }
    password_dialog(ui, app);
    if app.about_open {
        let mut open = true;
        let mut close_requested = false;
        egui::Window::new("About 7-Zip")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ui.ctx(), |ui| {
                ui.label("7zFM-rust");
                ui.label("A 7-Zip file manager built with egui and fastframe");
                if ui.button("OK").clicked() {
                    close_requested = true;
                }
            });
        if close_requested || !open {
            app.about_open = false;
        }
    }
    if app.exit {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

impl eframe::App for App {
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_pending();
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        render(ui, self);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        self.background.to_normalized_gamma_f32()
    }

    fn persist_egui_memory(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn archive_app(folder: &str, entries: Vec<Entry>) -> App {
        let mut app = App::with_entries(PathBuf::from("/tmp"), Vec::new());
        app.archive = Some(Archive {
            path: PathBuf::from("/tmp/a.7z"),
            entries,
            folder: folder.into(),
            password: None,
        });
        app
    }

    #[test]
    fn select_all_skips_the_parent_row() {
        let mut app = archive_app(
            "",
            vec![Entry {
                path: "one.txt".into(),
                ..Entry::default()
            }],
        );
        app.dispatch(Command::SelectAll);
        assert_eq!(app.table.selection.len(), 1);
        assert!(!app.table.selection.contains(0));
        assert!(app.table.selection.contains(1));
    }

    #[test]
    fn navigate_to_a_plain_file_reports_an_error_without_starting_7zz() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("notes.txt");
        std::fs::write(&file, "x").unwrap();
        let mut app = App::with_entries(dir.path().to_path_buf(), Vec::new());
        app.dispatch(Command::Navigate(file));
        assert!(
            app.error
                .as_deref()
                .is_some_and(|error| error.contains("not an archive"))
        );
        assert!(app.pending.is_none());
    }

    #[test]
    fn navigate_to_an_archive_folder_from_the_address_bar() {
        let mut app = archive_app(
            "",
            vec![Entry {
                path: "dir/one.txt".into(),
                attributes: Some("D".into()),
                ..Entry::default()
            }],
        );
        app.dispatch(Command::Navigate(PathBuf::from("/tmp/a.7z/dir")));
        assert_eq!(
            app.archive.as_ref().map(|archive| archive.folder.as_str()),
            Some("dir")
        );
    }

    #[test]
    fn up_leaves_the_archive_root_for_its_parent_folder() {
        let mut app = archive_app("", vec![Entry::default()]);
        app.dispatch(Command::Up);
        assert!(app.archive_path().is_none());
        assert_eq!(app.path, PathBuf::from("/tmp"));
    }

    #[test]
    fn password_prompt_debug_redacts_the_value() {
        let prompt = PasswordPrompt {
            path: PathBuf::from("/tmp/a.7z"),
            message: "password required".into(),
            value: "secret".into(),
        };
        let debug = format!("{prompt:?}");
        assert!(!debug.contains("secret"));
        assert!(debug.contains("<redacted>"));
    }

    #[test]
    fn icon_theme_uses_only_installed_themes() {
        let installed = ["breeze".to_owned(), "Adwaita".to_owned()];
        let candidates = ["breeze".to_owned()];
        assert_eq!(
            icon_theme(&installed, &candidates).as_deref(),
            Some("breeze")
        );
        let candidates = ["missing".to_owned()];
        assert_eq!(
            icon_theme(&installed, &candidates).as_deref(),
            Some("breeze")
        );
        let installed = ["onlytheme".to_owned()];
        assert_eq!(icon_theme(&installed, &[]).as_deref(), Some("onlytheme"));
    }

    #[test]
    fn list_directory_reports_files_and_directories() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        std::fs::write(dir.path().join("a.txt"), "x").unwrap();
        let mut entries = list_directory(dir.path()).unwrap();
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, ["a.txt", "sub"]);
        assert!(!entries[0].is_dir);
        assert!(entries[1].is_dir);
    }
}
