use eframe::egui;
use sevenz_fm_core::{AddOptions, Format, Level, Method, UpdateMode};
use std::collections::BTreeSet;
use std::fmt;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

mod command;

pub use command::Command;

#[derive(Clone, PartialEq, Eq)]
pub struct AddDialog {
    pub open: bool,
    pub archive_path: String,
    pub paths: Vec<String>,
    pub format: Format,
    pub level: Level,
    pub method: Option<Method>,
    pub dict_mb: String,
    pub threads: String,
    pub update: UpdateMode,
    pub password: String,
    pub password_repeat: String,
    pub encrypt_filenames: bool,
    pub solid: bool,
    pub split: String,
}

impl fmt::Debug for AddDialog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AddDialog")
            .field("open", &self.open)
            .field("archive_path", &self.archive_path)
            .field("paths", &self.paths)
            .field("format", &self.format)
            .field("level", &self.level)
            .field("method", &self.method)
            .field("dict_mb", &self.dict_mb)
            .field("threads", &self.threads)
            .field("update", &self.update)
            .field("password", &"<redacted>")
            .field("password_repeat", &"<redacted>")
            .field("encrypt_filenames", &self.encrypt_filenames)
            .field("solid", &self.solid)
            .field("split", &self.split)
            .finish()
    }
}

impl Default for AddDialog {
    fn default() -> Self {
        Self {
            open: false,
            archive_path: String::new(),
            paths: Vec::new(),
            format: Format::SevenZ,
            level: Level::Normal,
            method: None,
            dict_mb: String::new(),
            threads: String::new(),
            update: UpdateMode::AddAndReplace,
            password: String::new(),
            password_repeat: String::new(),
            encrypt_filenames: false,
            solid: false,
            split: String::new(),
        }
    }
}

fn format_name(format: Format) -> &'static str {
    match format {
        Format::SevenZ => "7z",
        Format::Zip => "zip",
    }
}

fn level_name(level: Level) -> &'static str {
    match level {
        Level::Store => "Store",
        Level::Fastest => "Fastest",
        Level::Fast => "Fast",
        Level::Normal => "Normal",
        Level::Maximum => "Maximum",
        Level::Ultra => "Ultra",
    }
}

fn method_name(method: Method) -> &'static str {
    match method {
        Method::Lzma2 => "LZMA2",
        Method::Lzma => "LZMA",
    }
}

fn update_name(update: UpdateMode) -> &'static str {
    match update {
        UpdateMode::AddAndReplace => "Add and replace files",
        UpdateMode::UpdateAndAdd => "Update and add files",
        UpdateMode::FreshenExisting => "Freshen existing files",
        UpdateMode::Synchronize => "Synchronize files",
    }
}

impl AddDialog {
    fn options(&self) -> AddOptions {
        AddOptions {
            archive: self.archive_path.clone(),
            paths: self.paths.clone(),
            format: self.format,
            level: self.level,
            method: self.method,
            dict_mb: self.dict_mb.parse().ok(),
            threads: self.threads.parse().ok(),
            update: self.update,
            password: (!self.password.is_empty()).then(|| self.password.clone()),
            encrypt_filenames: self.encrypt_filenames,
            solid: self.solid,
            split: (!self.split.is_empty()).then(|| self.split.clone()),
        }
    }

    fn summary(&self) -> String {
        format!(
            "{}, {}, {}",
            format_name(self.format),
            level_name(self.level),
            update_name(self.update)
        )
    }
}

pub struct App {
    archive: Option<String>,
    pub entries: Vec<sevenz_fm_core::Entry>,
    pub error: Option<String>,
    pub selected: BTreeSet<String>,
    pub dest: String,
    pub status: Option<String>,
    pub add: AddDialog,
    extract_rx: Option<mpsc::Receiver<std::io::Result<()>>>,
    add_rx: Option<mpsc::Receiver<std::io::Result<()>>>,
    dispatched: Option<Command>,
}

impl App {
    pub fn new(archive: Option<String>) -> Self {
        let mut app = Self {
            entries: Vec::new(),
            error: None,
            archive: None,
            selected: BTreeSet::new(),
            dest: String::new(),
            status: None,
            add: AddDialog::default(),
            extract_rx: None,
            add_rx: None,
            dispatched: None,
        };
        if let Some(path) = archive {
            app.open_archive(&path);
        }
        app
    }

    pub fn from_entries(archive: Option<String>, entries: Vec<sevenz_fm_core::Entry>) -> Self {
        Self {
            archive,
            entries,
            error: None,
            selected: BTreeSet::new(),
            dest: String::new(),
            status: None,
            add: AddDialog::default(),
            extract_rx: None,
            add_rx: None,
            dispatched: None,
        }
    }

    pub fn dispatch(&mut self, command: Command) {
        self.dispatched = Some(command.clone());
        match command {
            Command::OpenArchive { path } => self.open_archive(&path),
            Command::ToggleSelection { path } => {
                if !self.selected.remove(&path) {
                    self.selected.insert(path);
                }
            }
            Command::RequestExtract { paths } => self.request_extract(paths),
            Command::RequestAdd => self.request_add(),
            Command::OpenAddDialog => self.add.open = true,
            Command::SetDestination { path } => self.dest = path,
            Command::RemoveFileFromAddDialog { index } => {
                if index < self.add.paths.len() {
                    self.add.paths.remove(index);
                }
            }
        }
    }

    pub fn last_command(&self) -> Option<&Command> {
        self.dispatched.as_ref()
    }

    fn reload(&mut self, path: &str) {
        match sevenz_fm_core::list_entries(Path::new(path)) {
            Ok(entries) => {
                self.entries = entries;
                self.error = None;
            }
            Err(e) => {
                self.entries.clear();
                self.error = Some(e.to_string());
            }
        }
    }

    fn request_extract(&mut self, paths: Vec<String>) {
        if self.dest.is_empty() {
            self.error = Some("choose a destination first".to_owned());
            return;
        }
        if paths.is_empty() {
            self.error = Some("nothing selected".to_owned());
            return;
        }
        let Some(archive) = self.archive.clone() else {
            self.error = Some("no archive open".to_owned());
            return;
        };
        let dest = self.dest.clone();
        let (tx, rx) = mpsc::channel();
        self.extract_rx = Some(rx);
        self.status = Some(format!("extracting {} items", paths.len()));
        self.error = None;
        std::thread::spawn(move || {
            let result = sevenz_fm_core::extract(Path::new(&archive), &paths, Path::new(&dest));
            let _ = tx.send(result);
        });
    }

    fn request_add(&mut self) {
        if self.add.archive_path.is_empty() {
            self.error = Some("choose an archive path first".to_owned());
            return;
        }
        if self.add.paths.is_empty() {
            self.error = Some("no files selected".to_owned());
            return;
        }
        if self.add.password != self.add.password_repeat {
            self.error = Some("passwords do not match".to_owned());
            return;
        }
        if self.add.encrypt_filenames && self.add.password.is_empty() {
            self.error = Some("encrypting filenames requires a password".to_owned());
            return;
        }
        let options = self.add.options();
        self.add.password.clear();
        self.add.password_repeat.clear();
        let (tx, rx) = mpsc::channel();
        self.add_rx = Some(rx);
        self.status = Some(format!("adding {} items", options.paths.len()));
        self.error = None;
        self.add.open = false;
        std::thread::spawn(move || {
            let result = sevenz_fm_core::add(&options);
            let _ = tx.send(result);
        });
    }

    fn open_dropped_archives(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
        if let Some(path) = dropped {
            self.dispatch(Command::OpenArchive {
                path: path.display().to_string(),
            });
        }
    }

    fn open_archive(&mut self, path: &str) {
        self.selected.clear();
        self.status = None;
        self.archive = Some(path.to_owned());
        self.reload(path);
    }

    fn drain_extract_result(&mut self) {
        let Some(rx) = &self.extract_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(())) => {
                self.status = Some("extracted".to_owned());
                self.extract_rx = None;
            }
            Ok(Err(e)) => {
                self.error = Some(e.to_string());
                self.status = None;
                self.extract_rx = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.extract_rx = None;
            }
        }
    }

    fn drain_add_result(&mut self) {
        let Some(rx) = &self.add_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(())) => {
                self.status = Some("added".to_owned());
                self.add_rx = None;
            }
            Ok(Err(e)) => {
                self.error = Some(e.to_string());
                self.status = None;
                self.add_rx = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.add_rx = None;
            }
        }
    }

    fn render_add_dialog(&mut self, ctx: &egui::Context) {
        let mut request = false;
        let mut open = self.add.open;
        egui::Window::new("Add to archive")
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("Archive path:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add.archive_path)
                            .hint_text("new archive file")
                            .desired_width(240.0),
                    );
                    if let Some(file) = ui
                        .button("Browse")
                        .clicked()
                        .then(|| {
                            rfd::FileDialog::new()
                                .set_file_name("archive.7z")
                                .save_file()
                        })
                        .flatten()
                    {
                        self.add.archive_path = file.display().to_string();
                    }
                });
                ui.horizontal(|ui| {
                    egui::ComboBox::from_label("Format:")
                        .selected_text(format_name(self.add.format))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.add.format, Format::SevenZ, "7z");
                            ui.selectable_value(&mut self.add.format, Format::Zip, "zip");
                        });
                    egui::ComboBox::from_label("Level:")
                        .selected_text(level_name(self.add.level))
                        .show_ui(ui, |ui| {
                            for level in [
                                Level::Store,
                                Level::Fastest,
                                Level::Fast,
                                Level::Normal,
                                Level::Maximum,
                                Level::Ultra,
                            ] {
                                ui.selectable_value(&mut self.add.level, level, level_name(level));
                            }
                        });
                });
                if self.add.format == Format::SevenZ {
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_label("Method:")
                            .selected_text(self.add.method.map_or_else(
                                || "Default".to_owned(),
                                |m| method_name(m).to_owned(),
                            ))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.add.method, None, "Default");
                                ui.selectable_value(
                                    &mut self.add.method,
                                    Some(Method::Lzma2),
                                    "LZMA2",
                                );
                                ui.selectable_value(
                                    &mut self.add.method,
                                    Some(Method::Lzma),
                                    "LZMA",
                                );
                            });
                        ui.checkbox(&mut self.add.solid, "solid block");
                    });
                }
                ui.horizontal(|ui| {
                    ui.strong("Dictionary (MB):");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add.dict_mb)
                            .hint_text("default")
                            .desired_width(60.0),
                    );
                    ui.strong("Threads:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add.threads)
                            .hint_text("default")
                            .desired_width(60.0),
                    );
                    ui.strong("Split:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add.split)
                            .hint_text("eg 100m")
                            .desired_width(80.0),
                    );
                });
                ui.horizontal(|ui| {
                    egui::ComboBox::from_label("Update mode:")
                        .selected_text(update_name(self.add.update))
                        .show_ui(ui, |ui| {
                            for mode in [
                                UpdateMode::AddAndReplace,
                                UpdateMode::UpdateAndAdd,
                                UpdateMode::FreshenExisting,
                                UpdateMode::Synchronize,
                            ] {
                                ui.selectable_value(&mut self.add.update, mode, update_name(mode));
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.strong("Password:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add.password)
                            .password(true)
                            .hint_text("password"),
                    );
                    ui.strong("Repeat:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add.password_repeat)
                            .password(true)
                            .hint_text("repeat"),
                    );
                    ui.checkbox(&mut self.add.encrypt_filenames, "encrypt filenames");
                });
                ui.separator();
                ui.strong("Files:");
                ui.horizontal(|ui| {
                    if let Some(files) = ui
                        .button("Add files…")
                        .clicked()
                        .then(|| rfd::FileDialog::new().pick_files())
                        .flatten()
                    {
                        self.add
                            .paths
                            .extend(files.iter().map(|f| f.display().to_string()));
                    }
                    if let Some(folder) = ui
                        .button("Add folder…")
                        .clicked()
                        .then(|| rfd::FileDialog::new().pick_folder())
                        .flatten()
                    {
                        self.add.paths.push(folder.display().to_string());
                    }
                });
                let mut removed: Option<usize> = None;
                for (index, path) in self.add.paths.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.monospace(path);
                        if ui.button("Remove").clicked() {
                            removed = Some(index);
                        }
                    });
                }
                if let Some(index) = removed {
                    self.dispatch(Command::RemoveFileFromAddDialog { index });
                }
                ui.separator();
                ui.weak(self.add.summary());
                if ui.button("Add").clicked() {
                    request = true;
                }
            });
        self.add.open = open;
        if request {
            self.dispatch(Command::RequestAdd);
        }
    }

    pub fn render(&mut self, ui: &mut egui::Ui) {
        self.open_dropped_archives(ui.ctx());
        self.drain_extract_result();
        self.drain_add_result();
        if self.extract_rx.is_some() || self.add_rx.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        if self.add.open {
            self.render_add_dialog(ui.ctx());
        }
        egui::Panel::top("top").show(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(file) = ui
                    .button("Open")
                    .clicked()
                    .then(|| rfd::FileDialog::new().pick_file())
                    .flatten()
                {
                    self.dispatch(Command::OpenArchive {
                        path: file.display().to_string(),
                    });
                }
                if ui.button("New archive…").clicked() {
                    self.dispatch(Command::OpenAddDialog);
                }
                ui.strong("Archive:");
                ui.monospace(
                    self.archive
                        .as_deref()
                        .unwrap_or("(none, pass a path as argument or drop one)"),
                );
                if let Some(status) = &self.status {
                    ui.label(status);
                }
            });
        });
        egui::Panel::bottom("extract").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong("Extract to:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.dest)
                        .hint_text("destination folder")
                        .desired_width(280.0),
                );
                if let Some(folder) = ui
                    .button("Browse")
                    .clicked()
                    .then(|| rfd::FileDialog::new().pick_folder())
                    .flatten()
                {
                    self.dispatch(Command::SetDestination {
                        path: folder.display().to_string(),
                    });
                }
                let count = self.selected.len();
                let label = if count == 0 {
                    "Extract selection".to_owned()
                } else {
                    format!("Extract {count}")
                };
                if ui.button(label).clicked() {
                    let paths = self.selected.iter().cloned().collect();
                    self.dispatch(Command::RequestExtract { paths });
                }
            });
            let (_, payload) = ui.dnd_drop_zone::<String, ()>(egui::Frame::default(), |ui| {
                ui.set_min_height(36.0);
                ui.vertical_centered(|ui| {
                    ui.add_space(8.0);
                    ui.weak("drop entries here to extract them");
                    ui.add_space(8.0);
                });
            });
            if let Some(payload) = payload {
                let dropped: &str = payload.as_str();
                let paths: Vec<String> = if self.selected.contains(dropped) {
                    self.selected.iter().cloned().collect()
                } else {
                    vec![dropped.to_owned()]
                };
                self.dispatch(Command::RequestExtract { paths });
            }
            if let Some(error) = &self.error {
                ui.colored_label(egui::Color32::RED, format!("error: {error}"));
            }
        });
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Grid::new("entries")
                        .striped(true)
                        .num_columns(3)
                        .show(ui, |ui| {
                            ui.strong("Name");
                            ui.strong("Size");
                            ui.strong("Modified");
                            ui.end_row();
                            let mut toggled: Option<String> = None;
                            for entry in &self.entries {
                                let selected = self.selected.contains(&entry.path);
                                let response = ui.add(
                                    egui::Button::selectable(selected, &entry.path)
                                        .sense(egui::Sense::click_and_drag()),
                                );
                                if response.clicked() {
                                    toggled = Some(entry.path.clone());
                                }
                                response.dnd_set_drag_payload(entry.path.clone());
                                ui.label(entry.size.map(|s| s.to_string()).unwrap_or_default());
                                ui.label(entry.modified.clone().unwrap_or_default());
                                ui.end_row();
                            }
                            if let Some(path) = toggled {
                                self.dispatch(Command::ToggleSelection { path });
                            }
                        });
                });
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render(ui);
    }
}
