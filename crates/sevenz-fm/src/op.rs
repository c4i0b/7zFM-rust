use crate::*;

use eframe::egui;
use sevenz_fm_core::{
    AddOptions, Entry, ExtractOptions, Format, Level, Method, OverwriteMode, PathMode,
    ProgressCounts, UpdateMode,
};
use std::fmt;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::Duration;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TestTarget {
    pub archive: String,
    pub paths: Vec<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Op {
    Extract {
        archive: String,
        paths: Vec<String>,
        dest: String,
        password: Option<String>,
        overwrite: Option<OverwriteMode>,
        eliminate_dup: bool,
    },
    Add(AddOptions),
    Test {
        targets: Vec<TestTarget>,
        password: Option<String>,
    },
    Benchmark(BenchmarkOptions),
    Hash(HashOptions),
    FormatInfo,
    DeleteFromArchive {
        archive: String,
        paths: Vec<String>,
    },
    RenameInArchive {
        archive: String,
        pairs: Vec<(String, String)>,
    },
}

impl fmt::Debug for Op {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Op::Extract {
                archive,
                paths,
                dest,
                password,
                overwrite,
                eliminate_dup,
            } => f
                .debug_struct("Extract")
                .field("archive", archive)
                .field("paths", paths)
                .field("dest", dest)
                .field("password", &password.as_ref().map(|_| "<redacted>"))
                .field("overwrite", overwrite)
                .field("eliminate_dup", eliminate_dup)
                .finish(),
            Op::Add(options) => f.debug_tuple("Add").field(options).finish(),
            Op::Test { targets, password } => f
                .debug_struct("Test")
                .field("targets", targets)
                .field("password", &password.as_ref().map(|_| "<redacted>"))
                .finish(),
            Op::Benchmark(_) => f.write_str("Benchmark"),
            Op::Hash(options) => f
                .debug_struct("Hash")
                .field("algorithm", &options.algorithm)
                .field("paths", &options.paths)
                .finish(),
            Op::FormatInfo => f.write_str("FormatInfo"),
            Op::DeleteFromArchive { archive, paths } => f
                .debug_struct("DeleteFromArchive")
                .field("archive", archive)
                .field("paths", paths)
                .finish(),
            Op::RenameInArchive { archive, pairs } => f
                .debug_struct("RenameInArchive")
                .field("archive", archive)
                .field("pairs", pairs)
                .finish(),
        }
    }
}

pub type DialogsProvider = Arc<dyn Fn(DialogKind) -> Option<Vec<PathBuf>> + Send + Sync>;
pub type ListerProvider =
    Arc<dyn Fn(String, Option<String>) -> io::Result<Vec<Entry>> + Send + Sync>;
pub type HelpProvider = Arc<dyn Fn() -> io::Result<()> + Send + Sync>;
pub type ClockProvider = Arc<dyn Fn() -> u64 + Send + Sync>;
pub type ExternalToolProvider = Arc<dyn Fn(String, Vec<String>) -> io::Result<()> + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FsOp {
    Copy {
        sources: Vec<String>,
        dest: String,
        move_mode: bool,
    },
    Delete {
        paths: Vec<String>,
    },
    CreateFolder {
        path: String,
    },
    CreateFile {
        path: String,
    },
    Rename {
        path: String,
        new_name: String,
    },
    Split {
        path: String,
        dest: String,
        volumes: Vec<u64>,
    },
    Combine {
        parts: Vec<String>,
        dest: String,
    },
}

#[derive(Debug)]
pub enum FsOpEvent {
    Progress(String),
    Conflict(ConflictInfo),
    Finished(io::Result<OpOutcome>),
}

pub struct FsOpControl {
    pub(crate) events: mpsc::Sender<FsOpEvent>,
    pub(crate) answers: mpsc::Receiver<FileOverwrite>,
    pub(crate) cancel: mpsc::Receiver<()>,
    pub(crate) ctx: Option<egui::Context>,
}

impl FsOpControl {
    pub fn progress(&self, line: impl Into<String>) {
        let _ = self.events.send(FsOpEvent::Progress(line.into()));
        notify(&self.ctx);
    }

    pub fn ask(&self, info: &ConflictInfo) -> FileOverwrite {
        let _ = self.events.send(FsOpEvent::Conflict(info.clone()));
        notify(&self.ctx);
        loop {
            if self.cancel.try_recv().is_ok() {
                return FileOverwrite::Cancel;
            }
            match self.answers.recv_timeout(Duration::from_millis(20)) {
                Ok(choice) => return choice,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => return FileOverwrite::Cancel,
            }
        }
    }

    pub fn cancel_requested(&self) -> bool {
        self.cancel.try_recv().is_ok()
    }
}

pub type FsOpsProvider = Arc<dyn Fn(FsOp, FsOpControl) -> io::Result<OpOutcome> + Send + Sync>;

#[derive(Clone, PartialEq, Eq, Default)]
pub struct CopyPrompt {
    pub open: bool,
    pub move_mode: bool,
    pub panel: usize,
    pub sources: Vec<String>,
    pub dest: String,
    pub info: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SplitDialog {
    pub open: bool,
    pub panel: usize,
    pub source: String,
    pub destination: String,
    pub volume: String,
}

impl Default for SplitDialog {
    fn default() -> Self {
        Self {
            open: false,
            panel: 0,
            source: String::new(),
            destination: String::new(),
            volume: "10M".to_owned(),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Default)]
pub struct CombineDialog {
    pub open: bool,
    pub panel: usize,
    pub parts: Vec<String>,
    pub destination: String,
    pub info: String,
}

#[derive(Clone, PartialEq, Eq, Default)]
pub struct FileOverwritePrompt {
    pub open: bool,
    pub question: Option<ConflictInfo>,
}

#[derive(Clone, PartialEq, Eq, Default)]
pub struct DeletePrompt {
    pub open: bool,
    pub panel: usize,
    pub paths: Vec<String>,
    pub title: String,
    pub message: String,
}

#[derive(Clone, PartialEq, Eq, Default)]
pub struct InfoDialog {
    pub open: bool,
    pub title: String,
    pub rows: Vec<(String, String)>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewFolderDialog {
    pub open: bool,
    pub panel: usize,
    pub name: String,
}

impl Default for NewFolderDialog {
    fn default() -> Self {
        Self {
            open: false,
            panel: 0,
            name: Str::NewFolder.text(Locale::En).to_owned(),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct CreateFileDialog {
    pub open: bool,
    pub panel: usize,
    pub name: String,
}

impl Default for CreateFileDialog {
    fn default() -> Self {
        Self {
            open: false,
            panel: 0,
            name: Str::NewFile.text(Locale::En).to_owned(),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Default)]
pub struct RenameDialog {
    pub open: bool,
    pub panel: usize,
    pub name: String,
    pub input: String,
}

#[derive(Clone, PartialEq, Eq, Default)]
pub struct SelectionDialog {
    pub open: bool,
    pub panel: usize,
    pub select: bool,
    pub mask: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct NestedSource {
    pub parent_source: String,
    pub entry: String,
    pub parent_password: Option<String>,
}

impl fmt::Debug for NestedSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NestedSource")
            .field("parent_source", &self.parent_source)
            .field("entry", &self.entry)
            .field(
                "parent_password",
                &self.parent_password.as_ref().map(|_| "<redacted>"),
            )
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct MountRequest {
    pub source: String,
    pub logical: String,
    pub inner: String,
    pub password: Option<String>,
    pub nested: Option<NestedSource>,
    pub temp_base: Option<String>,
}

impl fmt::Debug for MountRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MountRequest")
            .field("source", &self.source)
            .field("logical", &self.logical)
            .field("inner", &self.inner)
            .field("password", &self.password.as_ref().map(|_| "<redacted>"))
            .field("nested", &self.nested)
            .field("temp_base", &self.temp_base)
            .finish()
    }
}

pub struct MountOutcome {
    pub source: String,
    pub entries: Vec<Entry>,
    pub temp_dir: Option<PathBuf>,
}

pub type MountProvider = Arc<dyn Fn(MountRequest) -> io::Result<MountOutcome> + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpOutcome {
    Completed,
    Cancelled,
}

#[derive(Debug)]
pub enum OpEvent {
    Line(String),
    Result(Vec<String>),
    Finished(io::Result<OpOutcome>),
}

pub struct OpControl {
    pub(crate) events: mpsc::Sender<OpEvent>,
    pub(crate) cancel: mpsc::Receiver<()>,
    pub(crate) ctx: Option<egui::Context>,
    pub(crate) path_mode: PathMode,
}

impl OpControl {
    pub fn path_mode(&self) -> PathMode {
        self.path_mode
    }

    pub fn emit_line(&self, line: String) {
        let _ = self.events.send(OpEvent::Line(line));
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
    }

    pub fn emit_result(&self, lines: Vec<String>) {
        let _ = self.events.send(OpEvent::Result(lines));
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

pub(crate) fn notify(ctx: &Option<egui::Context>) {
    if let Some(ctx) = ctx {
        ctx.request_repaint();
    }
}

pub(crate) const PROGRESS_LINES: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum OpKind {
    Extract,
    Add,
    Test,
    Benchmark,
    Hash,
    FormatInfo,
    DeleteFromArchive,
    RenameInArchive,
}

impl OpKind {
    pub(crate) fn messages(self) -> (Str, Str) {
        match self {
            Self::Extract => (Str::Extracted, Str::ExtractAlready),
            Self::Add => (Str::Added, Str::AddAlready),
            Self::Test => (Str::TestedOk, Str::TestAlready),
            Self::Benchmark
            | Self::Hash
            | Self::FormatInfo
            | Self::DeleteFromArchive
            | Self::RenameInArchive => (Str::EngineDone, Str::EngineAlready),
        }
    }

    pub(crate) fn done_status(self) -> Str {
        self.messages().0
    }

    pub(crate) fn reject_message(self) -> Str {
        self.messages().1
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct ExtractJob {
    pub(crate) archive: String,
    pub(crate) paths: Vec<String>,
    pub(crate) dest: String,
    pub(crate) password: Option<String>,
    pub(crate) path_mode: PathMode,
    pub(crate) eliminate_dup: bool,
}

impl fmt::Debug for ExtractJob {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExtractJob")
            .field("archive", &self.archive)
            .field("paths", &self.paths)
            .field("dest", &self.dest)
            .field("password", &self.password.as_ref().map(|_| "<redacted>"))
            .field("eliminate_dup", &self.eliminate_dup)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum PasswordRetry {
    Open {
        path: String,
    },
    Extract(ExtractJob),
    Test {
        targets: Vec<TestTarget>,
    },
    Mount {
        panel: usize,
        request: Box<MountRequest>,
    },
}

impl PasswordRetry {
    pub(crate) fn archive(&self) -> &str {
        match self {
            Self::Open { path } => path,
            Self::Extract(job) => &job.archive,
            Self::Test { targets } => &targets[0].archive,
            Self::Mount { request, .. } => &request.logical,
        }
    }
}

pub(crate) enum Retry {
    Password(PasswordRetry),
    Extract(ExtractJob),
}

#[derive(Clone, PartialEq, Eq, Default)]
pub struct PasswordPrompt {
    pub open: bool,
    pub archive: String,
    pub password: String,
    pub show_password: bool,
    pub message: Option<String>,
    pub(crate) retry: Option<PasswordRetry>,
}

impl fmt::Debug for PasswordPrompt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PasswordPrompt")
            .field("open", &self.open)
            .field("archive", &self.archive)
            .field("password", &"<redacted>")
            .field("show_password", &self.show_password)
            .field("message", &self.message)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq, Default)]
pub struct OverwritePrompt {
    pub open: bool,
    pub archive: String,
    pub message: Option<String>,
    pub(crate) retry: Option<ExtractJob>,
}

impl fmt::Debug for OverwritePrompt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OverwritePrompt")
            .field("open", &self.open)
            .field("archive", &self.archive)
            .field("message", &self.message)
            .finish()
    }
}

pub(crate) struct OpExtras {
    pub(crate) retry: Option<Retry>,
    pub(crate) remember: Option<(String, String)>,
    pub(crate) path_mode: PathMode,
}

pub(crate) struct RunningOp {
    pub(crate) kind: OpKind,
    pub(crate) description: String,
    pub(crate) lines: Vec<String>,
    pub(crate) result: Vec<String>,
    pub(crate) counts: ProgressCounts,
    pub(crate) worker: &'static str,
    pub(crate) rx: mpsc::Receiver<OpEvent>,
    pub(crate) cancel_tx: mpsc::Sender<()>,
    pub(crate) retry: Option<Retry>,
    pub(crate) remember: Option<(String, String)>,
}

impl RunningOp {
    pub(crate) fn request_cancel(&self) {
        let _ = self.cancel_tx.send(());
    }

    pub(crate) fn pump(&mut self) -> Option<io::Result<OpOutcome>> {
        loop {
            match self.rx.try_recv() {
                Ok(OpEvent::Line(line)) => {
                    self.counts.observe(&line);
                    self.lines.push(line);
                    let excess = self.lines.len().saturating_sub(PROGRESS_LINES);
                    self.lines.drain(..excess);
                }
                Ok(OpEvent::Result(lines)) => self.result.extend(lines),
                Ok(OpEvent::Finished(result)) => return Some(result),
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(mpsc::TryRecvError::Disconnected) => {
                    return Some(Err(io::Error::other(self.worker)));
                }
            }
        }
    }
}

pub(crate) struct RunningFsOp {
    pub(crate) description: String,
    pub(crate) lines: Vec<String>,
    pub(crate) worker: &'static str,
    pub(crate) rx: mpsc::Receiver<FsOpEvent>,
    pub(crate) cancel_tx: mpsc::Sender<()>,
    pub(crate) answer_tx: mpsc::Sender<FileOverwrite>,
    pub(crate) done_status: String,
    pub(crate) create_path: Option<String>,
    pub(crate) error_caption: Option<Str>,
}

pub(crate) enum FsPump {
    Idle,
    Conflict(ConflictInfo),
    Finished(io::Result<OpOutcome>),
}

impl RunningFsOp {
    pub(crate) fn request_cancel(&self) {
        let _ = self.cancel_tx.send(());
    }

    pub(crate) fn answer(&self, choice: FileOverwrite) {
        let _ = self.answer_tx.send(choice);
    }

    pub(crate) fn pump(&mut self) -> FsPump {
        loop {
            match self.rx.try_recv() {
                Ok(FsOpEvent::Progress(line)) => {
                    self.lines.push(line);
                    let excess = self.lines.len().saturating_sub(PROGRESS_LINES);
                    self.lines.drain(..excess);
                }
                Ok(FsOpEvent::Conflict(info)) => return FsPump::Conflict(info),
                Ok(FsOpEvent::Finished(result)) => return FsPump::Finished(result),
                Err(mpsc::TryRecvError::Empty) => return FsPump::Idle,
                Err(mpsc::TryRecvError::Disconnected) => {
                    return FsPump::Finished(Err(io::Error::other(self.worker)));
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
    pub show_password: bool,
    pub encrypt_filenames: bool,
    pub solid: bool,
    pub split: String,
    pub compress_shared: bool,
    pub delete_after: bool,
    pub parameters: String,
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
            .field("show_password", &self.show_password)
            .field("encrypt_filenames", &self.encrypt_filenames)
            .field("solid", &self.solid)
            .field("split", &self.split)
            .field("compress_shared", &self.compress_shared)
            .field("delete_after", &self.delete_after)
            .field("parameters", &self.parameters)
            .finish()
    }
}

impl Default for AddDialog {
    fn default() -> Self {
        let defaults = AddOptions::default();
        Self {
            open: false,
            archive_path: String::new(),
            paths: Vec::new(),
            format: defaults.format,
            level: defaults.level,
            method: defaults.method,
            dict_mb: String::new(),
            threads: String::new(),
            update: defaults.update,
            password: String::new(),
            password_repeat: String::new(),
            show_password: false,
            encrypt_filenames: defaults.encrypt_filenames,
            solid: defaults.solid,
            split: String::new(),
            compress_shared: defaults.compress_shared,
            delete_after: defaults.delete_after,
            parameters: String::new(),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct ExtractDialog {
    pub open: bool,
    pub archive: String,
    pub paths: Vec<String>,
    pub items: Vec<String>,
    pub dest: String,
    pub password: Option<String>,
    pub show_password: bool,
    pub full_paths: bool,
    pub eliminate_dup: bool,
    pub overwrite: Option<OverwriteMode>,
}

impl fmt::Debug for ExtractDialog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExtractDialog")
            .field("open", &self.open)
            .field("archive", &self.archive)
            .field("paths", &self.paths)
            .field("items", &self.items)
            .field("dest", &self.dest)
            .field("password", &self.password.as_ref().map(|_| "<redacted>"))
            .field("show_password", &self.show_password)
            .field("full_paths", &self.full_paths)
            .field("eliminate_dup", &self.eliminate_dup)
            .field("overwrite", &self.overwrite)
            .finish()
    }
}

impl Default for ExtractDialog {
    fn default() -> Self {
        let defaults = ExtractOptions::default();
        Self {
            open: false,
            archive: String::new(),
            paths: Vec::new(),
            items: Vec::new(),
            dest: String::new(),
            password: None,
            show_password: false,
            full_paths: defaults.path_mode == PathMode::Full,
            eliminate_dup: true,
            overwrite: defaults.overwrite,
        }
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct BenchmarkDialog {
    pub open: bool,
    pub iterations: String,
    pub threads: String,
    pub dict_mb: String,
    pub time_ms: String,
}

impl fmt::Debug for BenchmarkDialog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BenchmarkDialog")
            .field("open", &self.open)
            .field("iterations", &self.iterations)
            .field("threads", &self.threads)
            .field("dict_mb", &self.dict_mb)
            .field("time_ms", &self.time_ms)
            .finish()
    }
}

impl BenchmarkDialog {
    pub(crate) fn options(&self) -> BenchmarkOptions {
        BenchmarkOptions {
            iterations: self.iterations.parse().ok(),
            threads: self.threads.parse().ok(),
            dict_mb: self.dict_mb.parse().ok(),
            time_ms: self.time_ms.parse().ok(),
        }
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct ArchiveEditDialog {
    pub open: bool,
    pub rename: bool,
    pub archive: String,
    pub paths: Vec<String>,
    pub entry: String,
    pub new_name: String,
}

impl fmt::Debug for ArchiveEditDialog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ArchiveEditDialog")
            .field("open", &self.open)
            .field("rename", &self.rename)
            .field("archive", &self.archive)
            .field("paths", &self.paths)
            .field("entry", &self.entry)
            .field("new_name", &self.new_name)
            .finish()
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct EngineOutput {
    pub open: bool,
    pub title: String,
    pub lines: Vec<String>,
    pub checksum: bool,
}

impl fmt::Debug for EngineOutput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EngineOutput")
            .field("open", &self.open)
            .field("title", &self.title)
            .field("lines", &self.lines)
            .field("checksum", &self.checksum)
            .finish()
    }
}

impl AddDialog {
    pub(crate) fn options(&self) -> AddOptions {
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
            compress_shared: self.compress_shared,
            delete_after: self.delete_after,
            parameters: (!self.parameters.is_empty()).then(|| self.parameters.clone()),
        }
    }

    pub(crate) fn summary(&self, locale: Locale) -> String {
        Str::OptionsSummary.fmt(
            locale,
            &[
                ("{format}", self.format.label().text(locale)),
                ("{level}", self.level.label().text(locale)),
                ("{update}", self.update.label().text(locale)),
            ],
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkFolder {
    pub mode: WorkFolderMode,
    pub path: String,
}

impl Default for WorkFolder {
    fn default() -> Self {
        Self {
            mode: WorkFolderMode::SystemTemp,
            path: String::new(),
        }
    }
}

impl WorkFolder {
    pub(crate) fn temp_base(&self, current: &str) -> Option<String> {
        match self.mode {
            WorkFolderMode::SystemTemp => None,
            WorkFolderMode::Current => Some(current.to_owned()),
            WorkFolderMode::Specified => Some(self.path.clone()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewOptions {
    pub show_dots: bool,
    pub show_tree: bool,
    pub show_hidden: bool,
    pub show_grid: bool,
    pub single_click: bool,
    pub show_archive_toolbar: bool,
    pub show_standard_toolbar: bool,
    pub large_buttons: bool,
    pub show_buttons_text: bool,
    pub time_display: TimeDisplay,
}

impl Default for ViewOptions {
    fn default() -> Self {
        Self {
            show_dots: false,
            show_tree: false,
            show_hidden: false,
            show_grid: false,
            single_click: false,
            show_archive_toolbar: true,
            show_standard_toolbar: true,
            large_buttons: false,
            show_buttons_text: true,
            time_display: TimeDisplay::Minute,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EditorSettings {
    pub viewer: String,
    pub editor: String,
    pub diff: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionsDialog {
    pub open: bool,
    pub page: OptionsPage,
    pub eliminate_dup: bool,
    pub editor: EditorSettings,
}

impl Default for OptionsDialog {
    fn default() -> Self {
        Self {
            open: false,
            page: OptionsPage::Folders,
            eliminate_dup: true,
            editor: EditorSettings::default(),
        }
    }
}
