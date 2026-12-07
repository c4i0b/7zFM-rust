use eframe::egui;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

pub struct App {
    archive: Option<String>,
    pub entries: Vec<sevenz_fm_core::Entry>,
    pub error: Option<String>,
    pub selected: BTreeSet<String>,
    pub dest: String,
    pub status: Option<String>,
    extract_rx: Option<mpsc::Receiver<std::io::Result<()>>>,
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
            extract_rx: None,
        };
        if let Some(path) = archive {
            app.open_archive(path);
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
            extract_rx: None,
        }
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

    pub fn request_extract(&mut self, paths: Vec<String>) {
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

    fn open_dropped_archives(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
        if let Some(path) = dropped {
            self.open_archive(path.display().to_string());
        }
    }

    pub fn open_archive(&mut self, path: String) {
        self.selected.clear();
        self.status = None;
        self.archive = Some(path.clone());
        self.reload(&path);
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

    pub fn render(&mut self, ui: &mut egui::Ui) {
        self.open_dropped_archives(ui.ctx());
        self.drain_extract_result();
        if self.extract_rx.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        egui::Panel::top("top").show(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(file) = ui
                    .button("Open")
                    .clicked()
                    .then(|| rfd::FileDialog::new().pick_file())
                    .flatten()
                {
                    self.open_archive(file.display().to_string());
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
                    self.dest = folder.display().to_string();
                }
                let count = self.selected.len();
                let label = if count == 0 {
                    "Extract selection".to_owned()
                } else {
                    format!("Extract {count}")
                };
                if ui.button(label).clicked() {
                    let paths = self.selected.iter().cloned().collect();
                    self.request_extract(paths);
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
                self.request_extract(paths);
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
                            if let Some(path) = toggled.filter(|p| !self.selected.remove(p)) {
                                self.selected.insert(path);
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
