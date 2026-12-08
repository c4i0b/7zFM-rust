use eframe::egui;
use sevenz_fm_core::{AddOptions, Entry, Format, Level, Method, UpdateMode};
use std::collections::BTreeSet;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::Duration;

mod command;
mod panel;

pub use command::{Command, DialogKind};
pub use panel::{FsEntry, FsListerProvider, Panel, SortKey};

pub const ICON_ADD: &[u8] = include_bytes!("assets/add2.rgba");
pub const ICON_EXTRACT: &[u8] = include_bytes!("assets/extract2.rgba");
pub const ICON_TEST: &[u8] = include_bytes!("assets/test2.rgba");
const ICON_SIZE: [usize; 2] = [24, 24];

#[derive(Default)]
pub struct Icons {
    pub add: Option<egui::TextureHandle>,
    pub extract: Option<egui::TextureHandle>,
    pub test: Option<egui::TextureHandle>,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    Extract {
        archive: String,
        paths: Vec<String>,
        dest: String,
    },
    Add(AddOptions),
    Test {
        archive: String,
    },
}

pub type DialogsProvider = Arc<dyn Fn(DialogKind) -> Option<Vec<PathBuf>> + Send + Sync>;
pub type ListerProvider = Arc<dyn Fn(String) -> io::Result<Vec<Entry>> + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpOutcome {
    Completed,
    Cancelled,
}

#[derive(Debug)]
pub enum OpEvent {
    Line(String),
    Finished(io::Result<OpOutcome>),
}

pub struct OpControl {
    events: mpsc::Sender<OpEvent>,
    cancel: mpsc::Receiver<()>,
    ctx: Option<egui::Context>,
}

impl OpControl {
    pub fn emit_line(&self, line: String) {
        let _ = self.events.send(OpEvent::Line(line));
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
    }

    pub fn cancel_requested(&mut self) -> bool {
        self.cancel.try_recv().is_ok()
    }

    pub fn wait_for_cancel(&mut self) {
        let _ = self.cancel.recv();
    }
}

pub type OpRunnerProvider = Arc<dyn Fn(Op, OpControl) -> io::Result<OpOutcome> + Send + Sync>;

fn real_dialogs() -> DialogsProvider {
    Arc::new(|kind: DialogKind| match kind {
        DialogKind::OpenArchive => rfd::FileDialog::new().pick_file().map(|p| vec![p]),
        DialogKind::ExtractDestination | DialogKind::AddFolder => {
            rfd::FileDialog::new().pick_folder().map(|p| vec![p])
        }
        DialogKind::AddArchivePath => rfd::FileDialog::new()
            .set_file_name("archive.7z")
            .save_file()
            .map(|p| vec![p]),
        DialogKind::AddFiles => rfd::FileDialog::new().pick_files(),
    })
}

fn real_lister() -> ListerProvider {
    Arc::new(|path: String| sevenz_fm_core::list_entries(Path::new(&path)))
}

fn real_op_runner() -> OpRunnerProvider {
    Arc::new(|op: Op, mut control: OpControl| {
        let args = match &op {
            Op::Extract {
                archive,
                paths,
                dest,
            } => sevenz_fm_core::extract_command(Path::new(archive), paths, Path::new(dest)),
            Op::Add(options) => sevenz_fm_core::add_command(options),
            Op::Test { archive } => sevenz_fm_core::test_command(Path::new(archive)),
        };
        let mut stream = sevenz_fm_core::sevenz_stream(&args)?;
        loop {
            if control.cancel_requested() {
                stream.cancel()?;
                return Ok(OpOutcome::Cancelled);
            }
            match stream.try_recv() {
                Some(sevenz_fm_core::StreamItem::Line(line)) => control.emit_line(line),
                Some(sevenz_fm_core::StreamItem::Closed) => {
                    return stream.finish().map(|()| OpOutcome::Completed);
                }
                None => std::thread::sleep(Duration::from_millis(10)),
            }
        }
    })
}

fn notify(ctx: &Option<egui::Context>) {
    if let Some(ctx) = ctx {
        ctx.request_repaint();
    }
}

const PROGRESS_LINES: usize = 10;

struct RunningOp {
    description: String,
    lines: Vec<String>,
    worker: &'static str,
    rx: mpsc::Receiver<OpEvent>,
    cancel_tx: mpsc::Sender<()>,
}

impl RunningOp {
    fn request_cancel(&self) {
        let _ = self.cancel_tx.send(());
    }

    fn pump(&mut self) -> Option<io::Result<OpOutcome>> {
        loop {
            match self.rx.try_recv() {
                Ok(OpEvent::Line(line)) => {
                    self.lines.push(line);
                    let excess = self.lines.len().saturating_sub(PROGRESS_LINES);
                    self.lines.drain(..excess);
                }
                Ok(OpEvent::Finished(result)) => return Some(result),
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(mpsc::TryRecvError::Disconnected) => {
                    return Some(Err(io::Error::other(self.worker)));
                }
            }
        }
    }
}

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
    pub entries: Vec<Entry>,
    pub error: Option<String>,
    pub selected: BTreeSet<String>,
    pub dest: String,
    pub status: Option<String>,
    pub add: AddDialog,
    pub dialog_pending: Option<DialogKind>,
    pub dialogs: DialogsProvider,
    pub lister: ListerProvider,
    pub fs_lister: FsListerProvider,
    pub op_runner: OpRunnerProvider,
    dialog_rx: Option<mpsc::Receiver<(DialogKind, Option<Vec<PathBuf>>)>>,
    list_rx: Option<mpsc::Receiver<io::Result<Vec<Entry>>>>,
    extract_op: Option<RunningOp>,
    add_op: Option<RunningOp>,
    test_op: Option<RunningOp>,
    dispatched: Option<Command>,
    ctx: Option<egui::Context>,
    pending_open: Option<String>,
    pub panels: [panel::Panel; 2],
    pub panel_count: usize,
    pub focused_panel: usize,
    pub icons: Icons,
    pub icons_rendered: Vec<&'static str>,
}

fn start_folder() -> String {
    std::env::current_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "/".to_owned())
}

impl App {
    fn empty() -> Self {
        let start = start_folder();
        Self {
            archive: None,
            entries: Vec::new(),
            error: None,
            selected: BTreeSet::new(),
            dest: String::new(),
            status: None,
            add: AddDialog::default(),
            dialog_pending: None,
            dialogs: real_dialogs(),
            lister: real_lister(),
            fs_lister: panel::real_fs_lister(),
            op_runner: real_op_runner(),
            dialog_rx: None,
            list_rx: None,
            extract_op: None,
            add_op: None,
            test_op: None,
            dispatched: None,
            ctx: None,
            pending_open: None,
            panels: [panel::Panel::new(start.clone()), panel::Panel::new(start)],
            panel_count: 2,
            focused_panel: 0,
            icons: Icons::default(),
            icons_rendered: Vec::new(),
        }
    }

    pub fn new(archive: Option<String>) -> Self {
        let mut app = Self::empty();
        app.pending_open = archive;
        app
    }

    pub fn from_entries(archive: Option<String>, entries: Vec<Entry>) -> Self {
        let mut app = Self::empty();
        app.archive = archive;
        app.entries = entries;
        app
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
            Command::RequestDialog { kind } => self.request_dialog(kind),
            Command::SetAddArchivePath { path } => self.add.archive_path = path,
            Command::AddFilesToAddDialog { paths } => self.add.paths.extend(paths),
            Command::AddFolderToAddDialog { path } => self.add.paths.push(path),
            Command::RequestCancel => {
                if let Some(op) = &self.extract_op {
                    op.request_cancel();
                }
                if let Some(op) = &self.add_op {
                    op.request_cancel();
                }
                if let Some(op) = &self.test_op {
                    op.request_cancel();
                }
            }
            Command::RequestTest => self.request_test(),
            Command::TogglePanels => {
                self.panel_count = if self.panel_count == 2 { 1 } else { 2 };
            }
            Command::FocusPanel { panel } => self.focused_panel = panel,
            Command::NavigatePanel { panel, path } => {
                self.focused_panel = panel;
                self.navigate_panel(panel, &path);
            }
            Command::SelectPanelRow {
                panel,
                name,
                ctrl,
                shift,
            } => {
                self.focused_panel = panel;
                self.panels[panel].select_row(&name, ctrl, shift);
            }
            Command::SelectAllPanel { panel } => {
                self.focused_panel = panel;
                self.panels[panel].select_all();
            }
            Command::InvertPanelSelection { panel } => {
                self.focused_panel = panel;
                self.panels[panel].invert_selection();
            }
            Command::SortPanel { panel, key } => {
                self.focused_panel = panel;
                self.panels[panel].apply_sort(key);
            }
        }
    }

    pub fn last_command(&self) -> Option<&Command> {
        self.dispatched.as_ref()
    }

    fn request_dialog(&mut self, kind: DialogKind) {
        if self.dialog_rx.is_some() {
            self.error = Some("a file dialog is already open".to_owned());
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.dialog_rx = Some(rx);
        self.dialog_pending = Some(kind);
        self.error = None;
        let dialogs = self.dialogs.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let outcome = dialogs(kind);
            let _ = tx.send((kind, outcome));
            notify(&ctx);
        });
    }

    fn navigate_panel(&mut self, index: usize, path: &str) {
        if self.panels[index].list_rx.is_some() {
            self.error = Some("a listing is already running".to_owned());
            return;
        }
        self.error = None;
        self.begin_panel_listing(index, path);
    }

    fn begin_panel_listing(&mut self, index: usize, path: &str) {
        let panel = &mut self.panels[index];
        panel.path = path.to_owned();
        panel.address_input = path.to_owned();
        panel.selected.clear();
        panel.entries.clear();
        panel.anchor = None;
        panel.focused_row = None;
        let (tx, rx) = mpsc::channel();
        panel.list_rx = Some(rx);
        let lister = self.fs_lister.clone();
        let ctx = self.ctx.clone();
        let path = path.to_owned();
        std::thread::spawn(move || {
            let result = lister(path);
            let _ = tx.send(result);
            notify(&ctx);
        });
    }

    fn open_archive(&mut self, path: &str) {
        if self.list_rx.is_some() {
            self.error = Some("a listing is already running".to_owned());
            return;
        }
        self.selected.clear();
        self.entries.clear();
        self.archive = Some(path.to_owned());
        self.status = Some(format!("listing {path}"));
        let (tx, rx) = mpsc::channel();
        self.list_rx = Some(rx);
        let lister = self.lister.clone();
        let ctx = self.ctx.clone();
        let path = path.to_owned();
        std::thread::spawn(move || {
            let result = lister(path);
            let _ = tx.send(result);
            notify(&ctx);
        });
    }

    fn spawn_op(&mut self, op: Op, description: String, worker: &'static str) -> RunningOp {
        let (event_tx, event_rx) = mpsc::channel();
        let (cancel_tx, cancel_rx) = mpsc::channel();
        let runner = self.op_runner.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let control = OpControl {
                events: event_tx.clone(),
                cancel: cancel_rx,
                ctx: ctx.clone(),
            };
            let result = runner(op, control);
            let _ = event_tx.send(OpEvent::Finished(result));
            notify(&ctx);
        });
        RunningOp {
            description,
            lines: Vec::new(),
            worker,
            rx: event_rx,
            cancel_tx,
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
        if self.extract_op.is_some() {
            self.error = Some("an extract is already running".to_owned());
            return;
        }
        let count = paths.len();
        let status = format!("extracting {count} items");
        self.status = Some(status.clone());
        let op = Op::Extract {
            archive,
            paths,
            dest,
        };
        self.error = None;
        self.extract_op = Some(self.spawn_op(op, status, "extract worker died without reporting"));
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
        if self.add_op.is_some() {
            self.error = Some("an add is already running".to_owned());
            return;
        }
        let options = self.add.options();
        self.add.password.clear();
        self.add.password_repeat.clear();
        let count = options.paths.len();
        let status = format!("adding {count} items");
        self.status = Some(status.clone());
        self.error = None;
        self.add.open = false;
        let op = Op::Add(options);
        self.add_op = Some(self.spawn_op(op, status, "add worker died without reporting"));
    }

    fn request_test(&mut self) {
        let Some(archive) = self.archive.clone() else {
            self.error = Some("no archive open".to_owned());
            return;
        };
        if self.test_op.is_some() {
            self.error = Some("a test is already running".to_owned());
            return;
        }
        let status = format!("testing {archive}");
        self.status = Some(status.clone());
        self.error = None;
        let op = Op::Test { archive };
        self.test_op = Some(self.spawn_op(op, status, "test worker died without reporting"));
    }

    fn open_dropped_archives(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
        if let Some(path) = dropped {
            self.dispatch(Command::OpenArchive {
                path: path.display().to_string(),
            });
        }
    }

    fn idle_status(&mut self) {
        if self.dialog_rx.is_none()
            && self.list_rx.is_none()
            && self.extract_op.is_none()
            && self.add_op.is_none()
            && self.test_op.is_none()
        {
            self.status = None;
        }
    }

    fn drain_dialog(&mut self) {
        let Some(rx) = &self.dialog_rx else {
            return;
        };
        match rx.try_recv() {
            Ok((kind, Some(paths))) => {
                self.dialog_rx = None;
                self.dialog_pending = None;
                let picked: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
                if picked.is_empty() {
                    return;
                }
                let command = match kind {
                    DialogKind::OpenArchive => Command::OpenArchive {
                        path: picked[0].clone(),
                    },
                    DialogKind::ExtractDestination => Command::SetDestination {
                        path: picked[0].clone(),
                    },
                    DialogKind::AddArchivePath => Command::SetAddArchivePath {
                        path: picked[0].clone(),
                    },
                    DialogKind::AddFiles => Command::AddFilesToAddDialog { paths: picked },
                    DialogKind::AddFolder => Command::AddFolderToAddDialog {
                        path: picked[0].clone(),
                    },
                };
                self.dispatch(command);
            }
            Ok((_, None)) => {
                self.dialog_rx = None;
                self.dialog_pending = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.dialog_rx = None;
                self.dialog_pending = None;
                self.error = Some("file dialog worker died without reporting".to_owned());
            }
        }
    }

    fn drain_listing(&mut self) {
        let Some(rx) = &self.list_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(entries)) => {
                self.list_rx = None;
                self.entries = entries;
                self.error = None;
                self.idle_status();
            }
            Ok(Err(e)) => {
                self.list_rx = None;
                self.entries.clear();
                self.error = Some(e.to_string());
                self.idle_status();
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.list_rx = None;
                self.entries.clear();
                self.error = Some("listing worker died without reporting".to_owned());
                self.idle_status();
            }
        }
    }

    fn drain_panel_listings(&mut self) {
        for index in 0..2 {
            let Some(rx) = &self.panels[index].list_rx else {
                continue;
            };
            match rx.try_recv() {
                Ok(Ok(entries)) => {
                    let panel = &mut self.panels[index];
                    panel.list_rx = None;
                    panel.entries = entries;
                    panel.listed_once = true;
                }
                Ok(Err(e)) => {
                    let panel = &mut self.panels[index];
                    panel.list_rx = None;
                    panel.entries.clear();
                    panel.listed_once = true;
                    self.error = Some(e.to_string());
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    let panel = &mut self.panels[index];
                    panel.list_rx = None;
                    panel.entries.clear();
                    panel.listed_once = true;
                    self.error = Some("panel listing worker died without reporting".to_owned());
                }
            }
        }
    }

    fn panel_key_command(&mut self, ctx: &egui::Context) -> Option<Command> {
        if ctx.input(|i| {
            i.key_pressed(egui::Key::F9)
                && !i.modifiers.ctrl
                && !i.modifiers.alt
                && !i.modifiers.shift
        }) {
            Some(Command::TogglePanels)
        } else if self.archive.is_some() {
            None
        } else {
            let index = self.focused_panel;
            let panel = &self.panels[index];
            if ctx.input(|i| {
                i.key_pressed(egui::Key::Enter)
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                panel
                    .focused_row
                    .as_deref()
                    .and_then(|name| {
                        if name == panel::PARENT_NAME {
                            panel::parent_path(&panel.path)
                        } else {
                            panel
                                .entries
                                .iter()
                                .find(|e| e.name == name && e.is_dir)
                                .map(|_| panel::child_path(&panel.path, name))
                        }
                    })
                    .map(|path| Command::NavigatePanel { panel: index, path })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::Backspace)
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                panel::parent_path(&panel.path)
                    .map(|path| Command::NavigatePanel { panel: index, path })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::A)
                    && i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::SelectAllPanel { panel: index })
            } else {
                None
            }
        }
    }

    fn finish_op(&mut self, result: io::Result<OpOutcome>, done_status: &str) {
        match result {
            Ok(OpOutcome::Completed) => self.status = Some(done_status.to_owned()),
            Ok(OpOutcome::Cancelled) => {
                self.status = Some("cancelled".to_owned());
                self.error = None;
            }
            Err(e) => {
                self.error = Some(e.to_string());
                self.idle_status();
            }
        }
    }

    fn drain_extract_result(&mut self) {
        let outcome = self.extract_op.as_mut().map(RunningOp::pump);
        if let Some(result) = outcome.flatten() {
            self.extract_op = None;
            self.finish_op(result, "extracted");
        }
    }

    fn drain_add_result(&mut self) {
        let outcome = self.add_op.as_mut().map(RunningOp::pump);
        if let Some(result) = outcome.flatten() {
            self.add_op = None;
            self.finish_op(result, "added");
        }
    }

    fn drain_test_result(&mut self) {
        let outcome = self.test_op.as_mut().map(RunningOp::pump);
        if let Some(result) = outcome.flatten() {
            self.test_op = None;
            self.finish_op(result, "tested OK");
        }
    }

    fn render_progress(&mut self, ctx: &egui::Context) {
        let mut cancel = false;
        for (id, op) in [
            ("progress-extract", &mut self.extract_op),
            ("progress-add", &mut self.add_op),
            ("progress-test", &mut self.test_op),
        ] {
            if let Some(op) = op {
                egui::Window::new("Progress")
                    .id(egui::Id::unique(id))
                    .collapsible(false)
                    .show(ctx, |ui| {
                        ui.strong(&op.description);
                        egui::ScrollArea::vertical()
                            .max_height(160.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for line in &op.lines {
                                    ui.monospace(line);
                                }
                            });
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                    });
            }
        }
        if cancel {
            self.dispatch(Command::RequestCancel);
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
                    if ui.button("Browse").clicked() {
                        self.dispatch(Command::RequestDialog {
                            kind: DialogKind::AddArchivePath,
                        });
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
                    if ui.button("Add files…").clicked() {
                        self.dispatch(Command::RequestDialog {
                            kind: DialogKind::AddFiles,
                        });
                    }
                    if ui.button("Add folder…").clicked() {
                        self.dispatch(Command::RequestDialog {
                            kind: DialogKind::AddFolder,
                        });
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
        self.ctx = Some(ui.ctx().clone());
        if let Some(path) = self.pending_open.take() {
            self.open_archive(&path);
        }
        self.open_dropped_archives(ui.ctx());
        self.drain_dialog();
        self.drain_listing();
        self.drain_panel_listings();
        self.drain_extract_result();
        self.drain_add_result();
        self.drain_test_result();
        for index in 0..2 {
            if !self.panels[index].listed_once && self.panels[index].list_rx.is_none() {
                let path = self.panels[index].path.clone();
                self.begin_panel_listing(index, &path);
            }
        }
        if !ui.ctx().egui_wants_keyboard_input()
            && let Some(command) = self.panel_key_command(ui.ctx())
        {
            self.dispatch(command);
        }
        if self.dialog_rx.is_some()
            || self.list_rx.is_some()
            || self.extract_op.is_some()
            || self.add_op.is_some()
            || self.test_op.is_some()
            || self.panels.iter().any(|p| p.list_rx.is_some())
        {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        if self.add.open {
            self.render_add_dialog(ui.ctx());
        }
        self.render_progress(ui.ctx());
        self.icons_rendered.clear();
        egui::Panel::top("menubar").show(ui, |ui| {
            let mut command: Option<Command> = None;
            egui::menu::MenuBar::new().ui(ui, |ui| {
                egui::menu::MenuButton::new("File").ui(ui, |ui| {
                    if ui.button("Open archive…").clicked() {
                        command = Some(Command::RequestDialog {
                            kind: DialogKind::OpenArchive,
                        });
                    }
                    if ui.button("New archive").clicked() {
                        command = Some(Command::OpenAddDialog);
                    }
                    if ui.button("Test archive").clicked() {
                        command = Some(Command::RequestTest);
                    }
                });
                egui::menu::MenuButton::new("Edit").ui(ui, |ui| {
                    if ui.button("Select All").clicked() {
                        command = Some(Command::SelectAllPanel {
                            panel: self.focused_panel,
                        });
                    }
                    if ui.button("Invert Selection").clicked() {
                        command = Some(Command::InvertPanelSelection {
                            panel: self.focused_panel,
                        });
                    }
                });
            });
            if let Some(command) = command {
                self.dispatch(command);
            }
        });
        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.horizontal(|ui| {
                let mut command: Option<Command> = None;
                if ui.button("Open").clicked() {
                    command = Some(Command::RequestDialog {
                        kind: DialogKind::OpenArchive,
                    });
                }
                let add = toolbar_icon(ui, &mut self.icons.add, "icon-add", ICON_ADD);
                if ui
                    .add(egui::Button::image_and_text(
                        egui::Image::from_texture(&add),
                        "New archive…",
                    ))
                    .clicked()
                {
                    command = Some(Command::OpenAddDialog);
                }
                self.icons_rendered.push("add");
                let extract =
                    toolbar_icon(ui, &mut self.icons.extract, "icon-extract", ICON_EXTRACT);
                if ui
                    .add(egui::Button::image_and_text(
                        egui::Image::from_texture(&extract),
                        "Extract",
                    ))
                    .clicked()
                {
                    let paths: Vec<String> = self.selected.iter().cloned().collect();
                    command = Some(Command::RequestExtract { paths });
                }
                self.icons_rendered.push("extract");
                let test = toolbar_icon(ui, &mut self.icons.test, "icon-test", ICON_TEST);
                if ui
                    .add(egui::Button::image_and_text(
                        egui::Image::from_texture(&test),
                        "Test",
                    ))
                    .clicked()
                {
                    command = Some(Command::RequestTest);
                }
                self.icons_rendered.push("test");
                if let Some(command) = command {
                    self.dispatch(command);
                }
            });
        });
        egui::Panel::bottom("statusbar").show(ui, |ui| {
            ui.horizontal(|ui| {
                if self.archive.is_some() {
                    ui.monospace(
                        self.archive
                            .as_deref()
                            .unwrap_or("(none, pass a path as argument or drop one)"),
                    );
                } else {
                    ui.monospace(&self.panels[self.focused_panel].path);
                }
                ui.separator();
                let count = if self.archive.is_some() {
                    self.selected.len()
                } else {
                    self.panels[self.focused_panel].selected.len()
                };
                ui.label(format!("{count} object(s) selected"));
                if let Some(status) = &self.status {
                    ui.separator();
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
                if ui.button("Browse").clicked() {
                    self.dispatch(Command::RequestDialog {
                        kind: DialogKind::ExtractDestination,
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
            if self.archive.is_some() {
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
            } else {
                let mut commands = Vec::new();
                if self.panel_count == 2 {
                    let focused = self.focused_panel;
                    let (left, right) = self.panels.split_at_mut(1);
                    ui.columns(2, |columns| {
                        panel::show(
                            &mut columns[0],
                            &mut left[0],
                            0,
                            focused == 0,
                            &mut commands,
                        );
                        panel::show(
                            &mut columns[1],
                            &mut right[0],
                            1,
                            focused == 1,
                            &mut commands,
                        );
                    });
                } else {
                    let index = self.focused_panel;
                    let panel = &mut self.panels[index];
                    ui.columns(1, |columns| {
                        panel::show(&mut columns[0], panel, index, true, &mut commands);
                    });
                }
                for command in commands {
                    self.dispatch(command);
                }
            }
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render(ui);
    }
}
