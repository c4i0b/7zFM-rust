use std::collections::{BTreeMap, HashMap, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, UNIX_EPOCH};

use egui::Ui;
use fastframe_ui::{
    Button, ButtonGroup, Column, Input, Label, Look, Menu, MenuItem, Pick, Table,
    TableHeaderConfiguration, TableRowConfiguration, TableState, TableStyle, TextRole, Theme,
};
use iconflow::{IconRef, Pack, Size, Style};
use sevenz_fm_core::{
    AddOptions, ConflictInfo, CopyRequest, Entry, ExtractOptions, FileInfo, FileOpOutcome,
    FileOverwrite, Format, FsEntry, InfoValue, Level, Locale, Method, OverwriteMode, PARENT_NAME,
    PathMode, ProgressCounts, Selection as ModelSelection, SortState, Str, StreamItem, UpdateMode,
    add_archive_name, add_command, aggregated_info_rows, archive_entry_to_fs, archive_info_rows,
    archive_member_path, child_entries, child_path, copy_info, copy_info_text, copy_items,
    create_file, create_folder, delete_items, extract, extract_command, extract_destination_name,
    file_info, file_info_rows, format_modified, format_size, is_archive_candidate,
    is_overwrite_error, is_password_error, list_entries_with_password, localized_info_rows,
    mount_join, rename_item, select_by_mask, select_by_type, sevenz_stream, sorted_entries,
    strip_archive_prefix, test_command_with_paths, tree_node_name, validate_add_options,
    validate_folder_name,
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

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum LocaleText {
    Key(Str),
    With(Str, Vec<(&'static str, LocaleText)>),
    Plain(String),
}

impl LocaleText {
    pub fn key(key: Str) -> Self {
        Self::Key(key)
    }

    pub fn with(key: Str, args: &[(&'static str, LocaleText)]) -> Self {
        Self::With(key, args.to_vec())
    }

    pub fn plain(text: impl Into<String>) -> Self {
        Self::Plain(text.into())
    }

    pub fn text(&self, locale: Locale) -> String {
        match self {
            Self::Key(key) => key.text(locale).to_owned(),
            Self::Plain(text) => text.clone(),
            Self::With(key, args) => {
                let values: Vec<(String, String)> = args
                    .iter()
                    .map(|(placeholder, value)| ((*placeholder).to_owned(), value.text(locale)))
                    .collect();
                let references: Vec<(&str, &str)> = values
                    .iter()
                    .map(|(placeholder, value)| (placeholder.as_str(), value.as_str()))
                    .collect();
                key.fmt(locale, &references)
            }
        }
    }
}

impl From<Str> for LocaleText {
    fn from(key: Str) -> Self {
        Self::Key(key)
    }
}

impl From<String> for LocaleText {
    fn from(text: String) -> Self {
        Self::Plain(text)
    }
}

impl From<&str> for LocaleText {
    fn from(text: &str) -> Self {
        Self::Plain(text.to_owned())
    }
}

fn validation_text(error: &io::Error) -> LocaleText {
    let message = error.to_string();
    for key in [
        Str::NoFilesSelected,
        Str::PasswordEmpty,
        Str::EncryptNoPassword,
    ] {
        if message == key.text(Locale::En) {
            return LocaleText::key(key);
        }
    }
    LocaleText::plain(message)
}

fn language_name(locale: Locale) -> Str {
    match locale {
        Locale::En => Str::LocaleEnglish,
        Locale::PtBr => Str::LocalePtBr,
        Locale::Es => Str::LocaleEs,
        Locale::ZhCn => Str::LocaleZhCn,
        Locale::Ru => Str::LocaleRu,
        Locale::De => Str::LocaleDe,
        Locale::Fr => Str::LocaleFr,
    }
}

pub type Lister = Arc<dyn Fn(&Path) -> io::Result<Vec<FsEntry>> + Send + Sync>;

pub type ArchiveLister = Arc<dyn Fn(&Path, Option<&str>) -> io::Result<Vec<Entry>> + Send + Sync>;

pub type NestedExtractor =
    Arc<dyn Fn(&Path, &str, Option<&str>, &Path) -> io::Result<()> + Send + Sync>;

pub type DialogProvider = Arc<dyn Fn() -> io::Result<Option<PathBuf>> + Send + Sync>;

fn real_nested_extractor(
    archive: &Path,
    member: &str,
    password: Option<&str>,
    dest: &Path,
) -> io::Result<()> {
    extract(&ExtractOptions {
        archive: archive.to_path_buf(),
        paths: vec![member.to_owned()],
        dest: dest.to_path_buf(),
        password: password.map(str::to_owned),
        ..ExtractOptions::default()
    })
}

pub fn real_open_archive_dialog() -> io::Result<Option<PathBuf>> {
    Ok(rfd::FileDialog::new().pick_file())
}

#[derive(Clone, PartialEq, Eq)]
pub enum Command {
    Navigate(PathBuf),
    RequestOpenArchive,
    OpenArchive(PathBuf, Option<String>),
    Up,
    Refresh,
    Exit,
    SelectAll,
    DeselectAll,
    InvertSelection,
    SelectByType(bool),
    RequestSelectByMask(bool),
    SubmitSelectByMask,
    CancelSelectByMask,
    MoveFocus { delta: isize, shift: bool },
    ToggleFocusedRow,
    SetMode(egui::ThemePreference),
    About,
    Activate(usize),
    RequestAdd,
    SubmitAdd,
    CancelAdd,
    RequestExtract,
    SubmitExtract,
    CancelExtract,
    RequestTest,
    StartOperation(OperationRequest),
    StartOperationWithRetry(OperationSpec),
    RequestCancel,
    ConfirmCancel,
    DismissCancel,
    SetLocale(Locale),
    RequestCopy,
    RequestMove,
    SubmitCopy,
    CancelCopy,
    RequestDelete,
    ConfirmDelete,
    CancelDelete,
    RequestRename,
    RequestNewFolder,
    RequestCreateFile,
    SubmitName,
    CancelName,
    RequestInfo,
    CloseInfo,
    SubmitFileConflict(FileOverwrite),
    CancelFileConflict,
    NotImplemented(Str),
}

impl std::fmt::Debug for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Navigate(path) => f.debug_tuple("Navigate").field(path).finish(),
            Self::RequestOpenArchive => f.write_str("RequestOpenArchive"),
            Self::OpenArchive(path, password) => f
                .debug_tuple("OpenArchive")
                .field(path)
                .field(&password.as_ref().map(|_| "<redacted>"))
                .finish(),
            Self::Up => f.write_str("Up"),
            Self::Refresh => f.write_str("Refresh"),
            Self::Exit => f.write_str("Exit"),
            Self::SelectAll => f.write_str("SelectAll"),
            Self::DeselectAll => f.write_str("DeselectAll"),
            Self::InvertSelection => f.write_str("InvertSelection"),
            Self::SelectByType(select) => f.debug_tuple("SelectByType").field(select).finish(),
            Self::RequestSelectByMask(select) => {
                f.debug_tuple("RequestSelectByMask").field(select).finish()
            }
            Self::SubmitSelectByMask => f.write_str("SubmitSelectByMask"),
            Self::CancelSelectByMask => f.write_str("CancelSelectByMask"),
            Self::MoveFocus { delta, shift } => f
                .debug_struct("MoveFocus")
                .field("delta", delta)
                .field("shift", shift)
                .finish(),
            Self::ToggleFocusedRow => f.write_str("ToggleFocusedRow"),
            Self::SetMode(mode) => f.debug_tuple("SetMode").field(mode).finish(),
            Self::About => f.write_str("About"),
            Self::Activate(row) => f.debug_tuple("Activate").field(row).finish(),
            Self::RequestAdd => f.write_str("RequestAdd"),
            Self::SubmitAdd => f.write_str("SubmitAdd"),
            Self::CancelAdd => f.write_str("CancelAdd"),
            Self::RequestExtract => f.write_str("RequestExtract"),
            Self::SubmitExtract => f.write_str("SubmitExtract"),
            Self::CancelExtract => f.write_str("CancelExtract"),
            Self::RequestTest => f.write_str("RequestTest"),
            Self::StartOperation(request) => {
                f.debug_tuple("StartOperation").field(request).finish()
            }
            Self::StartOperationWithRetry(spec) => f
                .debug_tuple("StartOperationWithRetry")
                .field(spec)
                .finish(),
            Self::RequestCancel => f.write_str("RequestCancel"),
            Self::ConfirmCancel => f.write_str("ConfirmCancel"),
            Self::DismissCancel => f.write_str("DismissCancel"),
            Self::SetLocale(locale) => f.debug_tuple("SetLocale").field(locale).finish(),
            Self::RequestCopy => f.write_str("RequestCopy"),
            Self::RequestMove => f.write_str("RequestMove"),
            Self::SubmitCopy => f.write_str("SubmitCopy"),
            Self::CancelCopy => f.write_str("CancelCopy"),
            Self::RequestDelete => f.write_str("RequestDelete"),
            Self::ConfirmDelete => f.write_str("ConfirmDelete"),
            Self::CancelDelete => f.write_str("CancelDelete"),
            Self::RequestRename => f.write_str("RequestRename"),
            Self::RequestNewFolder => f.write_str("RequestNewFolder"),
            Self::RequestCreateFile => f.write_str("RequestCreateFile"),
            Self::SubmitName => f.write_str("SubmitName"),
            Self::CancelName => f.write_str("CancelName"),
            Self::RequestInfo => f.write_str("RequestInfo"),
            Self::CloseInfo => f.write_str("CloseInfo"),
            Self::SubmitFileConflict(choice) => {
                f.debug_tuple("SubmitFileConflict").field(choice).finish()
            }
            Self::CancelFileConflict => f.write_str("CancelFileConflict"),
            Self::NotImplemented(key) => f.debug_tuple("NotImplemented").field(key).finish(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum OperationKind {
    Add,
    Extract,
    Test,
    Copy,
    Move,
    Delete,
    Rename,
    CreateFolder,
    CreateFile,
}

impl OperationKind {
    pub const ALL: [Self; 9] = [
        Self::Add,
        Self::Extract,
        Self::Test,
        Self::Copy,
        Self::Move,
        Self::Delete,
        Self::Rename,
        Self::CreateFolder,
        Self::CreateFile,
    ];

    fn done(self) -> Str {
        match self {
            Self::Add => Str::Added,
            Self::Extract => Str::Extracted,
            Self::Test => Str::TestedOk,
            Self::Copy => Str::Copied,
            Self::Move => Str::Moved,
            Self::Delete => Str::Deleted,
            Self::Rename => Str::RenamedStatus,
            Self::CreateFolder => Str::CreatedFolderStatus,
            Self::CreateFile => Str::CreatedFileStatus,
        }
    }

    fn already(self) -> Str {
        match self {
            Self::Add => Str::AddAlready,
            Self::Extract => Str::ExtractAlready,
            Self::Test => Str::TestAlready,
            Self::Copy
            | Self::Move
            | Self::Delete
            | Self::Rename
            | Self::CreateFolder
            | Self::CreateFile => Str::FileOpAlready,
        }
    }

    fn is_file_op(self) -> bool {
        matches!(
            self,
            Self::Copy
                | Self::Move
                | Self::Delete
                | Self::Rename
                | Self::CreateFolder
                | Self::CreateFile
        )
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct OperationRequest {
    pub kind: OperationKind,
    pub description: LocaleText,
    pub args: Vec<String>,
}

impl std::fmt::Debug for OperationRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OperationRequest")
            .field("kind", &self.kind)
            .field("description", &self.description)
            .field("args", &"<redacted>")
            .finish()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperationOutcome {
    Completed,
    Cancelled,
}

#[derive(Clone, PartialEq, Eq)]
pub enum PromptAnswer {
    Password(String),
    Overwrite(OverwriteMode),
}

impl std::fmt::Debug for PromptAnswer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Password(_) => f.debug_tuple("Password").field(&"<redacted>").finish(),
            Self::Overwrite(mode) => f.debug_tuple("Overwrite").field(mode).finish(),
        }
    }
}

pub type OperationRebuild = Arc<dyn Fn(&PromptAnswer) -> OperationRequest + Send + Sync>;

#[derive(Clone)]
pub struct OperationRetry {
    pub archive: PathBuf,
    pub password: bool,
    pub overwrite: bool,
    rebuild: OperationRebuild,
}

impl OperationRetry {
    pub fn new(
        archive: PathBuf,
        password: bool,
        overwrite: bool,
        rebuild: impl Fn(&PromptAnswer) -> OperationRequest + Send + Sync + 'static,
    ) -> Self {
        Self {
            archive,
            password,
            overwrite,
            rebuild: Arc::new(rebuild),
        }
    }

    pub fn rebuild(&self, answer: &PromptAnswer) -> OperationRequest {
        (self.rebuild)(answer)
    }
}

impl PartialEq for OperationRetry {
    fn eq(&self, other: &Self) -> bool {
        self.archive == other.archive
            && self.password == other.password
            && self.overwrite == other.overwrite
            && Arc::ptr_eq(&self.rebuild, &other.rebuild)
    }
}

impl Eq for OperationRetry {}

impl std::fmt::Debug for OperationRetry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OperationRetry")
            .field("archive", &self.archive)
            .field("password", &self.password)
            .field("overwrite", &self.overwrite)
            .field("rebuild", &"<closure>")
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct OperationSpec {
    pub request: OperationRequest,
    pub retry: Option<OperationRetry>,
}

impl std::fmt::Debug for OperationSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OperationSpec")
            .field("request", &self.request)
            .field("retry", &self.retry)
            .finish()
    }
}

enum OperationEvent {
    Line(String),
    Conflict(ConflictInfo),
    Finished(io::Result<OperationOutcome>),
}

pub struct OperationControl {
    events: Sender<OperationEvent>,
    cancel: Receiver<()>,
    answers: Receiver<FileOverwrite>,
    ctx: Option<egui::Context>,
}

impl OperationControl {
    pub fn emit_line(&self, line: impl Into<String>) {
        let _ = self.events.send(OperationEvent::Line(line.into()));
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
    }

    pub fn ask(&self, info: &ConflictInfo) -> FileOverwrite {
        let _ = self.events.send(OperationEvent::Conflict(info.clone()));
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
        loop {
            if self.cancel.try_recv().is_ok() {
                return FileOverwrite::Cancel;
            }
            match self.answers.recv_timeout(Duration::from_millis(20)) {
                Ok(choice) => return choice,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return FileOverwrite::Cancel,
            }
        }
    }

    pub fn cancel_requested(&self) -> bool {
        self.cancel.try_recv().is_ok()
    }

    pub fn wait_for_cancel(&mut self) {
        let _ = self.cancel.recv();
    }
}

pub type OperationRunner =
    Arc<dyn Fn(Vec<String>, OperationControl) -> io::Result<OperationOutcome> + Send + Sync>;

fn production_operation_runner() -> OperationRunner {
    Arc::new(|args, control| {
        let mut stream = sevenz_stream(&args)?;
        loop {
            while let Some(item) = stream.try_recv() {
                match item {
                    StreamItem::Line(line) => control.emit_line(line),
                    StreamItem::Closed => {
                        return stream.finish().map(|()| OperationOutcome::Completed);
                    }
                }
            }
            if control.cancel_requested() {
                stream.cancel()?;
                return Ok(OperationOutcome::Cancelled);
            }
            thread::sleep(Duration::from_millis(20));
        }
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FsOperation {
    Copy {
        sources: Vec<PathBuf>,
        dest: PathBuf,
        move_mode: bool,
    },
    Delete {
        paths: Vec<PathBuf>,
    },
    Rename {
        path: PathBuf,
        new_name: String,
    },
    CreateFolder {
        path: PathBuf,
    },
    CreateFile {
        path: PathBuf,
    },
}

pub type FsOperationRunner =
    Arc<dyn Fn(FsOperation, OperationControl) -> io::Result<OperationOutcome> + Send + Sync>;

pub type FileInfoProvider = Arc<dyn Fn(&Path) -> io::Result<FileInfo> + Send + Sync>;

fn fs_outcome(outcome: FileOpOutcome) -> OperationOutcome {
    match outcome {
        FileOpOutcome::Completed => OperationOutcome::Completed,
        FileOpOutcome::Cancelled => OperationOutcome::Cancelled,
    }
}

fn production_fs_operation_runner() -> FsOperationRunner {
    Arc::new(|operation, control| match operation {
        FsOperation::Copy {
            sources,
            dest,
            move_mode,
        } => {
            let request = CopyRequest {
                sources,
                dest,
                move_mode,
            };
            let outcome = copy_items(
                &request,
                &mut |line| control.emit_line(line),
                &mut |info| control.ask(info),
                &mut || control.cancel_requested(),
            )?;
            Ok(fs_outcome(outcome))
        }
        FsOperation::Delete { paths } => {
            let outcome = delete_items(&paths, &mut |line| control.emit_line(line), &mut || {
                control.cancel_requested()
            })?;
            Ok(fs_outcome(outcome))
        }
        FsOperation::Rename { path, new_name } => {
            rename_item(&path, &new_name)?;
            Ok(OperationOutcome::Completed)
        }
        FsOperation::CreateFolder { path } => {
            create_folder(&path)?;
            Ok(OperationOutcome::Completed)
        }
        FsOperation::CreateFile { path } => {
            create_file(&path)?;
            Ok(OperationOutcome::Completed)
        }
    })
}

const PROGRESS_LINES: usize = 10;

enum OperationPump {
    Idle,
    Conflict(ConflictInfo),
    Finished(io::Result<OperationOutcome>),
}

struct RunningOperation {
    description: LocaleText,
    lines: Vec<String>,
    counts: ProgressCounts,
    rx: Receiver<OperationEvent>,
    cancel_tx: Sender<()>,
    answers: Sender<FileOverwrite>,
    worker: Str,
    retry: Option<OperationRetry>,
}

impl RunningOperation {
    fn request_cancel(&self) {
        let _ = self.cancel_tx.send(());
    }

    fn answer(&self, choice: FileOverwrite) {
        let _ = self.answers.send(choice);
    }

    fn pump(&mut self, locale: Locale) -> OperationPump {
        loop {
            match self.rx.try_recv() {
                Ok(OperationEvent::Line(line)) => {
                    self.counts.observe(&line);
                    self.lines.push(line);
                    let excess = self.lines.len().saturating_sub(PROGRESS_LINES);
                    self.lines.drain(..excess);
                }
                Ok(OperationEvent::Conflict(info)) => return OperationPump::Conflict(info),
                Ok(OperationEvent::Finished(result)) => return OperationPump::Finished(result),
                Err(TryRecvError::Empty) => return OperationPump::Idle,
                Err(TryRecvError::Disconnected) => {
                    return OperationPump::Finished(Err(io::Error::other(
                        self.worker.text(locale),
                    )));
                }
            }
        }
    }
}

enum Listing {
    Loaded {
        path: PathBuf,
        logical: PathBuf,
        entries: Vec<Entry>,
        password: Option<String>,
        temp: Option<TempDir>,
        nested: Option<NestedTarget>,
    },
    Failed {
        message: String,
        temp: Option<TempDir>,
        action: PasswordAction,
    },
}

#[derive(Clone, PartialEq, Eq)]
pub struct NestedTarget {
    pub archive: PathBuf,
    pub member: String,
    pub logical: PathBuf,
    pub password: Option<String>,
}

impl std::fmt::Debug for NestedTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NestedTarget")
            .field("archive", &self.archive)
            .field("member", &self.member)
            .field("logical", &self.logical)
            .field("password", &self.password.as_ref().map(|_| "<redacted>"))
            .finish()
    }
}

struct TempGuard(PathBuf);

impl Drop for TempGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Clone)]
struct TempDir(Arc<TempGuard>);

impl TempDir {
    fn new() -> Self {
        static SEQUENCE: AtomicU64 = AtomicU64::new(0);
        let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("7zfm-next-mount-{}-{sequence}", std::process::id()));
        Self(Arc::new(TempGuard(path)))
    }

    fn path(&self) -> &Path {
        &self.0.0
    }
}

struct Archive {
    path: PathBuf,
    logical: PathBuf,
    entries: Vec<Entry>,
    folder: String,
    password: Option<String>,
    temp: Option<TempDir>,
    nested: Option<NestedTarget>,
}

#[derive(Clone)]
enum PasswordAction {
    Open(PathBuf),
    Nested(NestedTarget),
    NestedList { target: NestedTarget, path: PathBuf },
    Operation(OperationRetry),
}

impl PasswordAction {
    fn archive(&self) -> &Path {
        match self {
            Self::Open(path) => path,
            Self::Nested(target) => &target.archive,
            Self::NestedList { path, .. } => path,
            Self::Operation(retry) => &retry.archive,
        }
    }
}

impl std::fmt::Debug for PasswordAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Open(path) => f.debug_tuple("Open").field(path).finish(),
            Self::Nested(target) => f.debug_tuple("Nested").field(target).finish(),
            Self::NestedList { target, path } => f
                .debug_struct("NestedList")
                .field("target", target)
                .field("path", path)
                .finish(),
            Self::Operation(retry) => f.debug_tuple("Operation").field(retry).finish(),
        }
    }
}

#[derive(Clone)]
pub struct PasswordPrompt {
    pub archive: PathBuf,
    pub message: LocaleText,
    pub value: String,
    pub show_password: bool,
    action: PasswordAction,
}

impl std::fmt::Debug for PasswordPrompt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PasswordPrompt")
            .field("archive", &self.archive)
            .field("message", &self.message)
            .field("value", &"<redacted>")
            .field("show_password", &self.show_password)
            .field("action", &self.action)
            .finish()
    }
}

#[derive(Clone)]
pub struct OverwritePrompt {
    pub message: LocaleText,
    retry: Option<OperationRetry>,
}

impl std::fmt::Debug for OverwritePrompt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OverwritePrompt")
            .field("message", &self.message)
            .field("retry", &self.retry)
            .finish()
    }
}

pub struct AddDialog {
    pub open: bool,
    pub archive: String,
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

impl Default for AddDialog {
    fn default() -> Self {
        let defaults = AddOptions::default();
        Self {
            open: false,
            archive: String::new(),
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

impl AddDialog {
    fn options(&self) -> AddOptions {
        AddOptions {
            archive: self.archive.clone(),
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
}

impl std::fmt::Debug for AddDialog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AddDialog")
            .field("open", &self.open)
            .field("archive", &self.archive)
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

pub struct ExtractDialog {
    pub open: bool,
    pub archive: PathBuf,
    pub paths: Vec<String>,
    pub items: Vec<String>,
    pub dest: String,
    pub password: String,
    pub show_password: bool,
    pub path_mode: PathMode,
    pub eliminate_dup: bool,
    pub overwrite: Option<OverwriteMode>,
}

impl Default for ExtractDialog {
    fn default() -> Self {
        Self {
            open: false,
            archive: PathBuf::new(),
            paths: Vec::new(),
            items: Vec::new(),
            dest: String::new(),
            password: String::new(),
            show_password: false,
            path_mode: PathMode::Full,
            eliminate_dup: true,
            overwrite: None,
        }
    }
}

impl std::fmt::Debug for ExtractDialog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExtractDialog")
            .field("open", &self.open)
            .field("archive", &self.archive)
            .field("paths", &self.paths)
            .field("items", &self.items)
            .field("dest", &self.dest)
            .field(
                "password",
                &(!self.password.is_empty()).then_some("<redacted>"),
            )
            .field("show_password", &self.show_password)
            .field("path_mode", &self.path_mode)
            .field("eliminate_dup", &self.eliminate_dup)
            .field("overwrite", &self.overwrite)
            .finish()
    }
}

pub struct SelectDialog {
    pub open: bool,
    pub select: bool,
    pub mask: String,
}

impl Default for SelectDialog {
    fn default() -> Self {
        Self {
            open: false,
            select: true,
            mask: "*".into(),
        }
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct FileCopyDialog {
    pub open: bool,
    pub move_mode: bool,
    pub dest: String,
    pub sources: Vec<PathBuf>,
    pub info: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct DeletePrompt {
    pub open: bool,
    pub paths: Vec<PathBuf>,
    pub title: LocaleText,
    pub message: LocaleText,
}

impl Default for DeletePrompt {
    fn default() -> Self {
        Self {
            open: false,
            paths: Vec::new(),
            title: LocaleText::key(Str::ConfirmFileDelete),
            message: LocaleText::plain(""),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameDialogKind {
    Rename,
    Folder,
    File,
}

#[derive(Clone, PartialEq, Eq)]
pub struct NameDialog {
    pub open: bool,
    pub kind: NameDialogKind,
    pub name: String,
    pub value: String,
}

impl Default for NameDialog {
    fn default() -> Self {
        Self {
            open: false,
            kind: NameDialogKind::Folder,
            name: String::new(),
            value: String::new(),
        }
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct InfoDialog {
    pub open: bool,
    pub rows: Vec<(String, String)>,
}

#[derive(Clone)]
struct TestOptions {
    archive: PathBuf,
    paths: Vec<String>,
    password: Option<String>,
}

#[derive(Clone)]
struct TestTarget {
    archive: PathBuf,
    paths: Vec<String>,
    password: Option<String>,
}

pub struct App {
    pub path: PathBuf,
    pub entries: Vec<FsEntry>,
    pub table: TableState,
    pub mode: egui::ThemePreference,
    pub about_open: bool,
    pub last_command: Option<Command>,
    pub password_prompt: Option<PasswordPrompt>,
    pub overwrite_prompt: Option<OverwritePrompt>,
    pub add_dialog: AddDialog,
    pub extract_dialog: ExtractDialog,
    pub select_dialog: SelectDialog,
    pub file_copy_dialog: FileCopyDialog,
    pub delete_prompt: DeletePrompt,
    pub name_dialog: NameDialog,
    pub info_dialog: InfoDialog,
    pub file_conflict: Option<ConflictInfo>,
    info_rx: Option<Receiver<io::Result<FileInfo>>>,
    archives: Vec<Archive>,
    locale: Locale,
    status: Option<LocaleText>,
    error: Option<LocaleText>,
    passwords: HashMap<PathBuf, String>,
    add_state: Arc<Mutex<AddOptions>>,
    extract_state: Arc<Mutex<ExtractOptions>>,
    pending: Option<Receiver<Listing>>,
    pending_temp: Option<TempDir>,
    pending_open: Option<PathBuf>,
    dialog_rx: Option<Receiver<io::Result<Option<PathBuf>>>>,
    dialog_provider: DialogProvider,
    ops: BTreeMap<OperationKind, RunningOperation>,
    test_queue: VecDeque<OperationSpec>,
    test_prompt_pending: bool,
    cancel_confirm: bool,
    ctx: Option<egui::Context>,
    lister: Lister,
    archive_lister: ArchiveLister,
    nested_extractor: NestedExtractor,
    operation_runner: OperationRunner,
    fs_operation_runner: FsOperationRunner,
    file_info_provider: FileInfoProvider,
    background: egui::Color32,
    exit: bool,
}

impl App {
    fn base(lister: Lister) -> Self {
        let path = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        Self {
            path,
            entries: Vec::new(),
            table: TableState::default(),
            mode: egui::ThemePreference::System,
            about_open: false,
            last_command: None,
            password_prompt: None,
            overwrite_prompt: None,
            add_dialog: AddDialog::default(),
            extract_dialog: ExtractDialog::default(),
            select_dialog: SelectDialog::default(),
            file_copy_dialog: FileCopyDialog::default(),
            delete_prompt: DeletePrompt::default(),
            name_dialog: NameDialog::default(),
            info_dialog: InfoDialog::default(),
            file_conflict: None,
            info_rx: None,
            archives: Vec::new(),
            locale: Locale::En,
            status: None,
            error: None,
            passwords: HashMap::new(),
            add_state: Arc::new(Mutex::new(AddOptions::default())),
            extract_state: Arc::new(Mutex::new(ExtractOptions::default())),
            pending: None,
            pending_temp: None,
            pending_open: None,
            dialog_rx: None,
            dialog_provider: Arc::new(real_open_archive_dialog),
            ops: BTreeMap::new(),
            test_queue: VecDeque::new(),
            test_prompt_pending: false,
            cancel_confirm: false,
            ctx: None,
            lister,
            archive_lister: Arc::new(list_entries_with_password),
            nested_extractor: Arc::new(real_nested_extractor),
            operation_runner: production_operation_runner(),
            fs_operation_runner: production_fs_operation_runner(),
            file_info_provider: Arc::new(file_info),
            background: egui::Color32::WHITE,
            exit: false,
        }
    }

    pub fn new(lister: Lister, argument: Option<PathBuf>) -> Self {
        let mut app = Self::base(lister);
        app.locale = Locale::from_env();
        let Some(path) = argument else {
            let start = app.path.clone();
            app.load_folder(start);
            return app;
        };
        let name = path.to_string_lossy();
        if path.is_dir() && !is_archive_candidate(&name) {
            app.load_folder(path);
        } else if path.is_file() {
            if is_archive_candidate(&name) {
                app.pending_open = Some(path);
            } else {
                app.error = Some(LocaleText::with(
                    Str::NotArchive,
                    &[("{path}", LocaleText::plain(path.display().to_string()))],
                ));
            }
        } else if path.exists() {
            app.pending_open = Some(path);
        } else {
            app.error = Some(LocaleText::with(
                Str::PathNotFound,
                &[("{path}", LocaleText::plain(path.display().to_string()))],
            ));
        }
        app
    }

    pub fn with_entries(path: PathBuf, entries: Vec<FsEntry>) -> Self {
        let mut app = Self::base(Arc::new(|_| Ok(Vec::new())));
        app.path = path;
        app.entries = entries;
        app
    }

    pub fn with_locale(mut self, locale: Locale) -> Self {
        self.locale = locale;
        self
    }

    pub fn with_locale_detection(
        mut self,
        lc_all: Option<&str>,
        lc_messages: Option<&str>,
        lang: Option<&str>,
    ) -> Self {
        self.locale = Locale::from_values(lc_all, lc_messages, lang);
        self
    }

    pub fn locale(&self) -> Locale {
        self.locale
    }

    pub fn set_locale(&mut self, locale: Locale) {
        self.locale = locale;
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
    }

    pub fn with_operation_runner(mut self, runner: OperationRunner) -> Self {
        self.operation_runner = runner;
        self
    }

    pub fn with_fs_operation_runner(mut self, runner: FsOperationRunner) -> Self {
        self.fs_operation_runner = runner;
        self
    }

    pub fn with_file_info_provider(mut self, provider: FileInfoProvider) -> Self {
        self.file_info_provider = provider;
        self
    }

    pub fn with_archive_lister(mut self, lister: ArchiveLister) -> Self {
        self.archive_lister = lister;
        self
    }

    pub fn with_nested_extractor(mut self, extractor: NestedExtractor) -> Self {
        self.nested_extractor = extractor;
        self
    }

    pub fn with_dialog_provider(mut self, provider: DialogProvider) -> Self {
        self.dialog_provider = provider;
        self
    }

    pub fn is_dialog_pending(&self) -> bool {
        self.dialog_rx.is_some()
    }

    pub fn remembered_password(&self, archive: &Path) -> Option<&str> {
        self.passwords.get(archive).map(String::as_str)
    }

    pub fn forget_password(&mut self, archive: &Path) {
        self.passwords.remove(archive);
    }

    pub fn add_options(&self) -> AddOptions {
        self.add_state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    pub fn extract_options(&self) -> ExtractOptions {
        self.extract_state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn remember_password(&mut self, archive: &Path, password: String) {
        self.passwords.insert(archive.to_path_buf(), password);
    }

    pub fn status(&self) -> Option<String> {
        self.status.as_ref().map(|text| text.text(self.locale))
    }

    pub fn error(&self) -> Option<String> {
        self.error.as_ref().map(|text| text.text(self.locale))
    }

    pub fn is_operation_running(&self, kind: OperationKind) -> bool {
        self.ops.contains_key(&kind)
    }

    pub fn dispatch(&mut self, command: Command) {
        self.last_command = Some(command.clone());
        match command {
            Command::Navigate(path) => {
                if path.is_dir() {
                    self.archives.clear();
                    self.load_folder(path);
                } else if path.is_file() {
                    if is_archive_candidate(&path.to_string_lossy()) {
                        self.open_archive(path, None, None);
                    } else {
                        self.error = Some(LocaleText::with(
                            Str::NotArchive,
                            &[("{path}", LocaleText::plain(path.display().to_string()))],
                        ));
                    }
                } else if !self.archives.is_empty() && self.navigate_logical(&path) {
                } else {
                    self.error = Some(LocaleText::with(
                        Str::PathNotFound,
                        &[("{path}", LocaleText::plain(path.display().to_string()))],
                    ));
                }
            }
            Command::RequestOpenArchive => self.request_open_archive(),
            Command::OpenArchive(path, password) => {
                let password =
                    password.or_else(|| self.remembered_password(&path).map(str::to_owned));
                let temp = self.pending_temp.take();
                self.open_archive(path, password, temp);
            }
            Command::Up => self.up(),
            Command::Refresh => self.refresh(),
            Command::Exit => self.exit = true,
            Command::SelectAll => {
                let first = usize::from(!self.archives.is_empty());
                let count = self.visible_entries().len();
                self.table.selection.set(first as u64..count as u64);
            }
            Command::DeselectAll => self.table.selection.clear(),
            Command::InvertSelection => {
                let rows = self.visible_entries();
                let mut model = self.selection_model(&rows);
                model.invert(&rows);
                model.selected.remove(PARENT_NAME);
                self.apply_selection_model(&rows, &model);
            }
            Command::SelectByType(select) => {
                let rows = self.visible_entries();
                let mut model = self.selection_model(&rows);
                let Some(focused) = model.focused_row.clone() else {
                    self.error = Some(LocaleText::key(Str::NothingSelected));
                    return;
                };
                select_by_type(&rows, &focused, select, &mut model);
                model.selected.remove(PARENT_NAME);
                self.apply_selection_model(&rows, &model);
                self.error = None;
            }
            Command::RequestSelectByMask(select) => {
                if self.pending.is_some() {
                    self.error = Some(LocaleText::key(Str::ListingAlready));
                    return;
                }
                self.select_dialog = SelectDialog {
                    open: true,
                    select,
                    mask: "*".into(),
                };
                self.error = None;
            }
            Command::SubmitSelectByMask => {
                let dialog = std::mem::take(&mut self.select_dialog);
                if !dialog.open {
                    return;
                }
                let rows = self.visible_entries();
                let mut model = self.selection_model(&rows);
                select_by_mask(&rows, &dialog.mask, dialog.select, &mut model);
                self.apply_selection_model(&rows, &model);
                self.error = None;
            }
            Command::CancelSelectByMask => {
                self.select_dialog = SelectDialog::default();
                self.error = None;
            }
            Command::MoveFocus { delta, shift } => {
                let count = self.visible_entries().len();
                if count == 0 {
                    return;
                }
                let current = self.table.selection.cursor().unwrap_or(0) as usize;
                let target = (current as isize)
                    .saturating_add(delta)
                    .clamp(0, count as isize - 1) as usize;
                if shift {
                    self.table
                        .selection
                        .pick(target, Pick::Range, count, |row| row as u64);
                } else {
                    self.table.selection.select(target as u64);
                }
            }
            Command::ToggleFocusedRow => {
                if let Some(cursor) = self.table.selection.cursor() {
                    self.table.selection.toggle(cursor);
                }
            }
            Command::SetMode(mode) => {
                self.mode = mode;
                if let Some(ctx) = &self.ctx {
                    ctx.set_theme(mode);
                }
            }
            Command::About => self.about_open = true,
            Command::Activate(row) => self.activate(row),
            Command::RequestAdd => self.request_add(),
            Command::SubmitAdd => self.submit_add(),
            Command::CancelAdd => self.cancel_add(),
            Command::RequestExtract => self.request_extract(),
            Command::SubmitExtract => self.submit_extract(),
            Command::CancelExtract => self.cancel_extract(),
            Command::RequestTest => self.request_test(),
            Command::StartOperation(request) => {
                self.start_operation(OperationSpec {
                    request,
                    retry: None,
                });
            }
            Command::StartOperationWithRetry(spec) => self.start_operation(spec),
            Command::RequestCancel => {
                if !self.ops.is_empty() {
                    self.cancel_confirm = true;
                }
            }
            Command::ConfirmCancel => {
                if !self.ops.is_empty() {
                    for op in self.ops.values() {
                        op.request_cancel();
                    }
                    self.cancel_confirm = false;
                }
            }
            Command::DismissCancel => self.cancel_confirm = false,
            Command::SetLocale(locale) => self.set_locale(locale),
            Command::RequestCopy => self.request_copy(false),
            Command::RequestMove => self.request_copy(true),
            Command::SubmitCopy => self.submit_copy(),
            Command::CancelCopy => self.cancel_copy(),
            Command::RequestDelete => self.request_delete(),
            Command::ConfirmDelete => self.confirm_delete(),
            Command::CancelDelete => self.cancel_delete(),
            Command::RequestRename => self.request_rename(),
            Command::RequestNewFolder => self.request_new_folder(),
            Command::RequestCreateFile => self.request_create_file(),
            Command::SubmitName => self.submit_name(),
            Command::CancelName => self.cancel_name(),
            Command::RequestInfo => self.request_info(),
            Command::CloseInfo => self.close_info(),
            Command::SubmitFileConflict(choice) => self.submit_file_conflict(choice),
            Command::CancelFileConflict => self.cancel_file_conflict(),
            Command::NotImplemented(label) => {
                self.error = Some(LocaleText::with(
                    Str::NotImplementedLabel,
                    &[("{label}", LocaleText::key(label))],
                ));
            }
        }
    }

    pub fn visible_entries(&self) -> Vec<FsEntry> {
        let Some(archive) = self.archives.last() else {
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
        let children: Vec<FsEntry> = child_entries(&archive.entries, &archive.folder)
            .iter()
            .map(archive_entry_to_fs)
            .collect();
        rows.extend(sorted_entries(&children, SortState::default()));
        rows
    }

    fn selection_model(&self, rows: &[FsEntry]) -> ModelSelection {
        let mut model = ModelSelection::default();
        for key in self.table.selection.keys() {
            if let Some(row) = rows.get(key as usize) {
                model.selected.insert(row.name.clone());
            }
        }
        if let Some(key) = self.table.selection.cursor()
            && let Some(row) = rows.get(key as usize)
        {
            model.focused_row = Some(row.name.clone());
        }
        model
    }

    fn apply_selection_model(&mut self, rows: &[FsEntry], model: &ModelSelection) {
        let keys: Vec<u64> = rows
            .iter()
            .enumerate()
            .filter(|(_, row)| model.selected.contains(&row.name))
            .map(|(index, _)| index as u64)
            .collect();
        let mut ordered = Vec::with_capacity(keys.len());
        if let Some(focused) = model.focused_row.as_deref()
            && let Some(index) = rows.iter().position(|row| row.name == focused)
        {
            let key = index as u64;
            if keys.contains(&key) {
                ordered.push(key);
            }
        }
        let rest: Vec<u64> = keys
            .into_iter()
            .filter(|key| !ordered.contains(key))
            .collect();
        ordered.extend(rest);
        self.table.selection.set(ordered);
    }

    pub fn display_path(&self) -> String {
        let Some(archive) = self.archives.last() else {
            return self.path.display().to_string();
        };
        if archive.folder.is_empty() {
            archive.logical.display().to_string()
        } else {
            format!("{}/{}", archive.logical.display(), archive.folder)
        }
    }

    pub fn archive_path(&self) -> Option<&Path> {
        self.archives.first().map(|archive| archive.path.as_path())
    }

    pub fn is_listing(&self) -> bool {
        self.pending.is_some()
    }

    fn start_operation(&mut self, spec: OperationSpec) {
        if self.ops.contains_key(&spec.request.kind) {
            self.error = Some(LocaleText::key(spec.request.kind.already()));
            return;
        }
        let (event_tx, event_rx) = mpsc::channel();
        let (cancel_tx, cancel_rx) = mpsc::channel();
        let (answer_tx, answer_rx) = mpsc::channel();
        let runner = self.operation_runner.clone();
        let ctx = self.ctx.clone();
        let args = spec.request.args.clone();
        thread::spawn(move || {
            let control = OperationControl {
                events: event_tx.clone(),
                cancel: cancel_rx,
                answers: answer_rx,
                ctx: ctx.clone(),
            };
            let result = runner(args, control);
            let _ = event_tx.send(OperationEvent::Finished(result));
            if let Some(ctx) = &ctx {
                ctx.request_repaint();
            }
        });
        self.ops.insert(
            spec.request.kind,
            RunningOperation {
                description: spec.request.description.clone(),
                lines: Vec::new(),
                counts: ProgressCounts::default(),
                rx: event_rx,
                cancel_tx,
                answers: answer_tx,
                worker: Str::EngineWorkerDied,
                retry: spec.retry,
            },
        );
        self.status = Some(spec.request.description);
        self.error = None;
        self.cancel_confirm = false;
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
    }

    fn fs_operation_running(&self) -> bool {
        OperationKind::ALL
            .iter()
            .any(|kind| kind.is_file_op() && self.ops.contains_key(kind))
    }

    fn operated_names(&self) -> Vec<String> {
        let rows = self.visible_entries();
        self.selection_model(&rows)
            .operated_names()
            .into_iter()
            .filter(|name| name != PARENT_NAME)
            .collect()
    }

    fn info_target(&self) -> Option<String> {
        let rows = self.visible_entries();
        self.selection_model(&rows).info_target()
    }

    fn start_fs_operation(&mut self, request: OperationRequest, fs: FsOperation) {
        if self.fs_operation_running() {
            self.error = Some(LocaleText::key(Str::FileOpAlready));
            return;
        }
        let (event_tx, event_rx) = mpsc::channel();
        let (cancel_tx, cancel_rx) = mpsc::channel();
        let (answer_tx, answer_rx) = mpsc::channel();
        let runner = self.fs_operation_runner.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let control = OperationControl {
                events: event_tx.clone(),
                cancel: cancel_rx,
                answers: answer_rx,
                ctx: ctx.clone(),
            };
            let result = runner(fs, control);
            let _ = event_tx.send(OperationEvent::Finished(result));
            if let Some(ctx) = &ctx {
                ctx.request_repaint();
            }
        });
        self.ops.insert(
            request.kind,
            RunningOperation {
                description: request.description.clone(),
                lines: Vec::new(),
                counts: ProgressCounts::default(),
                rx: event_rx,
                cancel_tx,
                answers: answer_tx,
                worker: Str::FileWorkerDied,
                retry: None,
            },
        );
        self.status = Some(request.description);
        self.error = None;
        self.file_conflict = None;
        self.cancel_confirm = false;
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
    }

    fn drain_operations(&mut self) {
        let mut finished = Vec::new();
        let mut conflict = None;
        for (kind, op) in self.ops.iter_mut() {
            match op.pump(self.locale) {
                OperationPump::Conflict(info) => conflict = Some(info),
                OperationPump::Finished(result) => {
                    finished.push((*kind, result, op.retry.take()));
                }
                OperationPump::Idle => {}
            }
        }
        if let Some(info) = conflict {
            self.file_conflict = Some(info);
        }
        for (kind, result, retry) in finished {
            self.ops.remove(&kind);
            let is_test = kind == OperationKind::Test;
            let mut prompted = false;
            match &result {
                Ok(OperationOutcome::Completed) => {
                    self.status = Some(LocaleText::key(kind.done()));
                    self.error = None;
                }
                Ok(OperationOutcome::Cancelled) => {
                    self.status = Some(LocaleText::key(Str::Cancelled));
                    self.error = None;
                }
                Err(error) => {
                    let message = error.to_string();
                    self.status = None;
                    if let Some(retry) = retry {
                        prompted = retry.password
                            && self.offer_password_prompt(
                                &message,
                                PasswordAction::Operation(retry.clone()),
                            )
                            || retry.overwrite && self.offer_overwrite_prompt(&message, retry);
                        if prompted && is_test && self.password_prompt.is_some() {
                            self.test_prompt_pending = true;
                        }
                    }
                    if !prompted {
                        self.error = Some(LocaleText::plain(message));
                    }
                }
            }
            if is_test {
                self.advance_test_queue(&result, prompted);
            }
            if let Some(ctx) = &self.ctx {
                ctx.request_repaint();
            }
        }
        if self.ops.is_empty() {
            self.cancel_confirm = false;
        }
        if !self.ops.is_empty()
            && let Some(ctx) = &self.ctx
        {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    fn load_folder(&mut self, path: PathBuf) {
        let Ok(mut entries) = (self.lister)(&path) else {
            self.error = Some(LocaleText::with(
                Str::CannotList,
                &[("{path}", LocaleText::plain(path.display().to_string()))],
            ));
            return;
        };
        entries = sorted_entries(&entries, SortState::default());
        self.path = path;
        self.entries = entries;
        self.table.selection.clear();
        self.error = None;
    }

    fn request_open_archive(&mut self) {
        if self.dialog_rx.is_some() {
            self.error = Some(LocaleText::key(Str::DialogAlready));
            return;
        }
        let (tx, rx) = mpsc::channel();
        let provider = self.dialog_provider.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let result = provider();
            let _ = tx.send(result);
            if let Some(ctx) = &ctx {
                ctx.request_repaint();
            }
        });
        self.dialog_rx = Some(rx);
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
    }

    fn drain_dialog(&mut self) {
        let Some(rx) = self.dialog_rx.take() else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(Some(path))) => {
                let password = self.remembered_password(&path).map(str::to_owned);
                self.dispatch(Command::OpenArchive(path, password));
            }
            Ok(Ok(None)) => {}
            Ok(Err(error)) => {
                self.status = None;
                self.error = Some(LocaleText::plain(error.to_string()));
            }
            Err(TryRecvError::Empty) => {
                self.dialog_rx = Some(rx);
                if let Some(ctx) = &self.ctx {
                    ctx.request_repaint_after(Duration::from_millis(50));
                }
            }
            Err(TryRecvError::Disconnected) => {
                self.status = None;
                self.error = Some(LocaleText::key(Str::DialogWorkerDied));
            }
        }
    }

    fn spawn_listing<F>(&mut self, work: F)
    where
        F: FnOnce() -> Listing + Send + 'static,
    {
        let (tx, rx) = mpsc::channel();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let listing = work();
            let _ = tx.send(listing);
            if let Some(ctx) = &ctx {
                ctx.request_repaint();
            }
        });
        self.pending = Some(rx);
        self.pending_temp = None;
        self.error = None;
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
    }

    fn open_archive(&mut self, path: PathBuf, password: Option<String>, temp: Option<TempDir>) {
        let logical = path.clone();
        let lister = self.archive_lister.clone();
        self.spawn_listing(move || match lister(&path, password.as_deref()) {
            Ok(entries) => Listing::Loaded {
                path,
                logical,
                entries,
                password,
                temp,
                nested: None,
            },
            Err(error) => Listing::Failed {
                message: error.to_string(),
                temp,
                action: PasswordAction::Open(path),
            },
        });
    }

    fn open_nested(&mut self, target: NestedTarget) {
        let extractor = self.nested_extractor.clone();
        let lister = self.archive_lister.clone();
        let logical = target.logical.clone();
        self.spawn_listing(move || {
            let temp = TempDir::new();
            let dir = temp.path().to_path_buf();
            let extracted = mount_join(&dir, &target.member);
            let failed = |error: io::Error, temp: TempDir, target: NestedTarget| Listing::Failed {
                message: error.to_string(),
                temp: Some(temp),
                action: PasswordAction::Nested(target),
            };
            if let Err(error) = std::fs::create_dir_all(&dir) {
                return failed(error, temp, target);
            }
            let parent = target.archive.clone();
            let parent_password = target.password.clone();
            if let Err(error) = extractor(&parent, &target.member, parent_password.as_deref(), &dir)
            {
                return failed(error, temp, target);
            }
            let password = target.password.clone();
            match lister(&extracted, password.as_deref()) {
                Ok(entries) => Listing::Loaded {
                    path: extracted.clone(),
                    logical,
                    entries,
                    password,
                    temp: Some(temp),
                    nested: Some(target),
                },
                Err(error) => Listing::Failed {
                    message: error.to_string(),
                    temp: Some(temp),
                    action: PasswordAction::NestedList {
                        target,
                        path: extracted,
                    },
                },
            }
        });
    }

    fn open_extracted(
        &mut self,
        path: PathBuf,
        target: NestedTarget,
        password: Option<String>,
        temp: Option<TempDir>,
    ) {
        let lister = self.archive_lister.clone();
        let logical = target.logical.clone();
        self.spawn_listing(move || match lister(&path, password.as_deref()) {
            Ok(entries) => Listing::Loaded {
                path,
                logical,
                entries,
                password,
                temp,
                nested: Some(target),
            },
            Err(error) => Listing::Failed {
                message: error.to_string(),
                temp,
                action: PasswordAction::NestedList { target, path },
            },
        });
    }

    fn navigate_logical(&mut self, path: &Path) -> bool {
        let text = path.to_string_lossy().replace('\\', "/");
        for depth in (0..self.archives.len()).rev() {
            let logical = self.archives[depth]
                .logical
                .to_string_lossy()
                .replace('\\', "/");
            let folder = if text == logical {
                Some(String::new())
            } else {
                strip_archive_prefix(&text, &logical)
                    .map(|inner| inner.trim_end_matches('/').to_owned())
            };
            if let Some(folder) = folder {
                self.archives.truncate(depth + 1);
                self.archives[depth].folder = folder;
                self.table.selection.clear();
                self.error = None;
                return true;
            }
        }
        false
    }

    fn up(&mut self) {
        let depth = self.archives.len();
        if depth > 0 {
            if !self.archives[depth - 1].folder.is_empty() {
                let folder = self.archives[depth - 1]
                    .folder
                    .rsplit_once('/')
                    .map_or_else(String::new, |(parent, _)| parent.to_owned());
                self.archives[depth - 1].folder = folder;
                self.table.selection.clear();
            } else if depth > 1 {
                self.archives.pop();
                self.table.selection.clear();
            } else {
                let parent = self.archives[0].path.parent().map(Path::to_path_buf);
                self.archives.clear();
                if let Some(parent) = parent {
                    self.load_folder(parent);
                }
            }
            return;
        }
        if let Some(parent) = self.path.parent() {
            self.load_folder(parent.to_path_buf());
        }
    }

    fn refresh(&mut self) {
        if let Some(archive) = self.archives.pop() {
            if let Some(target) = archive.nested {
                self.open_nested(target);
            } else {
                self.open_archive(archive.path, archive.password, archive.temp);
            }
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
            if let Some(archive) = self.archives.last_mut() {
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
            if let Some(current) = self.archives.last() {
                let target = NestedTarget {
                    archive: current.path.clone(),
                    member: archive_member_path(&current.folder, &entry.name),
                    logical: PathBuf::from(self.display_path()).join(&entry.name),
                    password: self
                        .remembered_password(&current.path)
                        .or(current.password.as_deref())
                        .map(str::to_owned),
                };
                self.open_nested(target);
            } else {
                let path = self.path.join(&entry.name);
                self.open_archive(path, None, None);
            }
        }
    }

    fn request_add(&mut self) {
        if !self.archives.is_empty() {
            self.error = Some(LocaleText::key(Str::AddInsideArchive));
            return;
        }
        if self.pending.is_some() {
            self.error = Some(LocaleText::key(Str::ListingAlready));
            return;
        }
        if self.is_operation_running(OperationKind::Add) {
            self.error = Some(LocaleText::key(Str::AddAlready));
            return;
        }
        let names: Vec<String> = self
            .table
            .selection
            .keys()
            .filter_map(|key| self.entries.get(key as usize))
            .map(|entry| entry.name.clone())
            .collect();
        if names.is_empty() {
            self.error = Some(LocaleText::key(Str::NothingSelected));
            return;
        }
        let base = self.path.display().to_string();
        let paths: Vec<String> = names.iter().map(|name| child_path(&base, name)).collect();
        let archive = child_path(&base, &add_archive_name(&paths, "7z"));
        self.add_dialog = AddDialog {
            open: true,
            archive,
            paths,
            ..AddDialog::default()
        };
        let mut guard = self
            .add_state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = self.add_dialog.options();
        self.error = None;
    }

    fn submit_add(&mut self) {
        if !self.add_dialog.open {
            return;
        }
        if self.add_dialog.archive.trim().is_empty() {
            self.error = Some(LocaleText::key(Str::ChooseArchivePath));
            return;
        }
        if self.add_dialog.password != self.add_dialog.password_repeat {
            self.error = Some(LocaleText::key(Str::PasswordsDoNotMatch));
            return;
        }
        if self.is_operation_running(OperationKind::Add) {
            self.error = Some(LocaleText::key(Str::AddAlready));
            return;
        }
        let options = self.add_dialog.options();
        if let Err(error) = validate_add_options(&options) {
            self.error = Some(validation_text(&error));
            return;
        }
        let archive = PathBuf::from(&options.archive);
        let state = self.add_state.clone();
        {
            let mut guard = state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *guard = options.clone();
        }
        let rebuild = {
            let state = state.clone();
            move |answer: &PromptAnswer| {
                let mut guard = state
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                if let PromptAnswer::Password(password) = answer {
                    guard.password = Some(password.clone());
                }
                OperationRequest {
                    kind: OperationKind::Add,
                    description: LocaleText::key(Str::ProgressAdding),
                    args: add_command(&guard),
                }
            }
        };
        let retry = OperationRetry::new(archive, true, false, rebuild);
        let request = OperationRequest {
            kind: OperationKind::Add,
            description: LocaleText::key(Str::ProgressAdding),
            args: add_command(&options),
        };
        self.add_dialog.open = false;
        self.add_dialog.password.clear();
        self.add_dialog.password_repeat.clear();
        self.error = None;
        self.start_operation(OperationSpec {
            request,
            retry: Some(retry),
        });
    }

    fn cancel_add(&mut self) {
        self.add_dialog.open = false;
        self.add_dialog.password.clear();
        self.add_dialog.password_repeat.clear();
        self.error = None;
    }

    fn request_extract(&mut self) {
        if self.pending.is_some() {
            self.error = Some(LocaleText::key(Str::ListingAlready));
            return;
        }
        if self.is_operation_running(OperationKind::Extract) {
            self.error = Some(LocaleText::key(Str::ExtractAlready));
            return;
        }
        let (archive, paths, items, base, password) = if let Some(archive) = self.archives.last() {
            let rows = self.visible_entries();
            let mut paths = Vec::new();
            let mut items = Vec::new();
            for key in self.table.selection.keys() {
                let Some(entry) = rows.get(key as usize) else {
                    continue;
                };
                if entry.name == ".." {
                    continue;
                }
                paths.push(archive_member_path(&archive.folder, &entry.name));
                items.push(entry.name.clone());
            }
            if items.is_empty() {
                self.error = Some(LocaleText::key(Str::SelectFiles));
                return;
            }
            let path = archive.path.clone();
            let password = self
                .remembered_password(&path)
                .or(archive.password.as_deref())
                .unwrap_or_default()
                .to_owned();
            let base = path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| self.path.clone());
            (path, paths, items, base, password)
        } else {
            let selected: Vec<&FsEntry> = self
                .table
                .selection
                .keys()
                .filter_map(|key| self.entries.get(key as usize))
                .collect();
            if selected.is_empty() {
                self.error = Some(LocaleText::key(Str::SelectFiles));
                return;
            }
            let archives: Vec<&FsEntry> = selected
                .into_iter()
                .filter(|entry| !entry.is_dir && is_archive_candidate(&entry.name))
                .collect();
            if archives.len() != 1 {
                self.error = Some(LocaleText::key(Str::SelectOneArchive));
                return;
            }
            let archive = self.path.join(&archives[0].name);
            let password = self
                .remembered_password(&archive)
                .unwrap_or_default()
                .to_owned();
            (
                archive.clone(),
                Vec::new(),
                vec![archives[0].name.clone()],
                self.path.clone(),
                password,
            )
        };
        let name = extract_destination_name(&tree_node_name(&archive.display().to_string()));
        self.extract_dialog = ExtractDialog {
            open: true,
            archive: archive.clone(),
            paths,
            items,
            dest: base.join(name).display().to_string(),
            password,
            ..ExtractDialog::default()
        };
        self.error = None;
    }

    fn submit_extract(&mut self) {
        if !self.extract_dialog.open {
            return;
        }
        let dest = self.extract_dialog.dest.trim();
        if dest.is_empty() {
            self.error = Some(LocaleText::key(Str::ChooseDest));
            return;
        }
        if self.is_operation_running(OperationKind::Extract) {
            self.error = Some(LocaleText::key(Str::ExtractAlready));
            return;
        }
        let options = ExtractOptions {
            archive: self.extract_dialog.archive.clone(),
            paths: self.extract_dialog.paths.clone(),
            dest: PathBuf::from(dest),
            password: (!self.extract_dialog.password.is_empty())
                .then(|| self.extract_dialog.password.clone()),
            overwrite: self.extract_dialog.overwrite,
            path_mode: self.extract_dialog.path_mode,
            eliminate_dup: self.extract_dialog.eliminate_dup,
        };
        let archive = options.archive.clone();
        let state = self.extract_state.clone();
        {
            let mut guard = state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *guard = options.clone();
        }
        let rebuild = {
            let state = state.clone();
            move |answer: &PromptAnswer| {
                let mut guard = state
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                match answer {
                    PromptAnswer::Password(password) => guard.password = Some(password.clone()),
                    PromptAnswer::Overwrite(mode) => guard.overwrite = Some(*mode),
                }
                OperationRequest {
                    kind: OperationKind::Extract,
                    description: LocaleText::key(Str::ProgressExtracting),
                    args: extract_command(&guard),
                }
            }
        };
        let retry = OperationRetry::new(archive, true, true, rebuild);
        let request = OperationRequest {
            kind: OperationKind::Extract,
            description: LocaleText::key(Str::ProgressExtracting),
            args: extract_command(&options),
        };
        self.extract_dialog.open = false;
        self.extract_dialog.password.clear();
        self.start_operation(OperationSpec {
            request,
            retry: Some(retry),
        });
    }

    fn cancel_extract(&mut self) {
        self.extract_dialog.open = false;
        self.extract_dialog.password.clear();
        self.error = None;
    }

    fn request_test(&mut self) {
        if self.is_operation_running(OperationKind::Test) || !self.test_queue.is_empty() {
            self.error = Some(LocaleText::key(Str::TestAlready));
            return;
        }
        let targets = self.test_targets();
        if targets.is_empty() {
            self.error = Some(LocaleText::key(Str::SelectFiles));
            return;
        }
        let mut queue: VecDeque<OperationSpec> = targets
            .iter()
            .map(|target| self.test_spec(target))
            .collect();
        let first = queue.pop_front().expect("at least one test target");
        self.test_queue = queue;
        self.error = None;
        self.start_operation(first);
    }

    fn test_targets(&self) -> Vec<TestTarget> {
        if let Some(archive) = self.archives.last() {
            let rows = self.visible_entries();
            let paths: Vec<String> = self
                .table
                .selection
                .keys()
                .filter_map(|key| rows.get(key as usize))
                .filter(|entry| entry.name != "..")
                .map(|entry| archive_member_path(&archive.folder, &entry.name))
                .collect();
            if paths.is_empty() {
                return Vec::new();
            }
            let password = self
                .remembered_password(&archive.path)
                .or(archive.password.as_deref())
                .unwrap_or_default()
                .to_owned();
            return vec![TestTarget {
                archive: archive.path.clone(),
                paths,
                password: (!password.is_empty()).then_some(password),
            }];
        }
        let keys: Vec<u64> = if self.table.selection.is_empty() {
            self.table.selection.cursor().into_iter().collect()
        } else {
            self.table.selection.keys().collect()
        };
        keys.into_iter()
            .filter_map(|key| self.entries.get(key as usize))
            .filter(|entry| !entry.is_dir && is_archive_candidate(&entry.name))
            .map(|entry| {
                let archive = self.path.join(&entry.name);
                let password = self
                    .remembered_password(&archive)
                    .unwrap_or_default()
                    .to_owned();
                TestTarget {
                    archive,
                    paths: Vec::new(),
                    password: (!password.is_empty()).then_some(password),
                }
            })
            .collect()
    }

    fn test_spec(&self, target: &TestTarget) -> OperationSpec {
        let state = Arc::new(Mutex::new(TestOptions {
            archive: target.archive.clone(),
            paths: target.paths.clone(),
            password: target.password.clone(),
        }));
        let rebuild_state = state.clone();
        let rebuild = move |answer: &PromptAnswer| {
            let mut guard = rebuild_state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let PromptAnswer::Password(password) = answer {
                guard.password = Some(password.clone());
            }
            OperationRequest {
                kind: OperationKind::Test,
                description: LocaleText::key(Str::ProgressTesting),
                args: test_command_with_paths(
                    &guard.archive,
                    &guard.paths,
                    guard.password.as_deref(),
                ),
            }
        };
        let request = OperationRequest {
            kind: OperationKind::Test,
            description: LocaleText::key(Str::ProgressTesting),
            args: test_command_with_paths(
                &target.archive,
                &target.paths,
                target.password.as_deref(),
            ),
        };
        OperationSpec {
            request,
            retry: Some(OperationRetry::new(
                target.archive.clone(),
                true,
                false,
                rebuild,
            )),
        }
    }

    fn start_next_test(&mut self) {
        if let Some(spec) = self.test_queue.pop_front() {
            self.start_operation(spec);
        }
    }

    fn advance_test_queue(&mut self, result: &io::Result<OperationOutcome>, prompted: bool) {
        match result {
            Ok(OperationOutcome::Completed) if !prompted => self.start_next_test(),
            Ok(OperationOutcome::Cancelled) => self.test_queue.clear(),
            Err(_) if prompted => {}
            _ => self.test_queue.clear(),
        }
    }

    fn drain_info(&mut self) {
        let Some(rx) = self.info_rx.take() else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(info)) => {
                self.info_dialog = InfoDialog {
                    open: true,
                    rows: localized_info_rows(self.locale, file_info_rows(&info)),
                };
                self.error = None;
            }
            Ok(Err(error)) => {
                self.error = Some(LocaleText::plain(error.to_string()));
            }
            Err(TryRecvError::Empty) => {
                self.info_rx = Some(rx);
                if let Some(ctx) = &self.ctx {
                    ctx.request_repaint_after(Duration::from_millis(50));
                }
            }
            Err(TryRecvError::Disconnected) => {
                self.error = Some(LocaleText::key(Str::PropertiesWorkerDied));
            }
        }
    }

    fn drain_pending(&mut self) {
        if let Some(path) = self.pending_open.take() {
            self.dispatch(Command::OpenArchive(path, None));
        }
        self.drain_operations();
        self.drain_dialog();
        self.drain_info();
        let Some(receiver) = self.pending.take() else {
            return;
        };
        let mut received = false;
        let mut connected = true;
        loop {
            match receiver.try_recv() {
                Ok(Listing::Loaded {
                    path,
                    logical,
                    entries,
                    password,
                    temp,
                    nested,
                }) => {
                    received = true;
                    if nested.is_none() {
                        self.archives.clear();
                    }
                    self.archives.push(Archive {
                        path,
                        logical,
                        entries,
                        folder: String::new(),
                        password,
                        temp,
                        nested,
                    });
                    self.entries.clear();
                    self.table.selection.clear();
                    self.error = None;
                    self.pending_temp = None;
                }
                Ok(Listing::Failed {
                    message,
                    temp,
                    action,
                }) => {
                    received = true;
                    if self.offer_password_prompt(&message, action) {
                        self.pending_temp = temp;
                    } else {
                        self.error = Some(LocaleText::plain(message));
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    connected = false;
                    break;
                }
            }
        }
        if connected {
            self.pending = Some(receiver);
        }
        if let Some(ctx) = &self.ctx {
            if received {
                ctx.request_repaint();
            } else if self.pending.is_some() {
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
        }
    }

    fn offer_password_prompt(&mut self, message: &str, action: PasswordAction) -> bool {
        self.test_prompt_pending = false;
        if !is_password_error(message) {
            return false;
        }
        let archive = action.archive().to_path_buf();
        self.forget_password(&archive);
        self.password_prompt = Some(PasswordPrompt {
            archive,
            message: LocaleText::plain(message.to_owned()),
            value: String::new(),
            show_password: false,
            action,
        });
        self.error = None;
        true
    }

    fn submit_password(&mut self) {
        let Some(mut prompt) = self.password_prompt.take() else {
            return;
        };
        let value = std::mem::take(&mut prompt.value);
        self.test_prompt_pending = false;
        if value.is_empty() {
            prompt.message = LocaleText::key(Str::EnterPasswordError);
            self.password_prompt = Some(prompt);
            return;
        }
        match prompt.action {
            PasswordAction::Open(path) => {
                self.remember_password(&path, value.clone());
                self.dispatch(Command::OpenArchive(path, Some(value)));
            }
            PasswordAction::Nested(target) => {
                self.remember_password(&target.archive, value.clone());
                self.open_nested(NestedTarget {
                    password: Some(value),
                    ..target
                });
            }
            PasswordAction::NestedList { target, path } => {
                self.remember_password(&path, value.clone());
                let temp = self.pending_temp.take();
                self.open_extracted(path, target, Some(value), temp);
            }
            PasswordAction::Operation(retry) => {
                self.remember_password(&retry.archive, value.clone());
                let request = retry.rebuild(&PromptAnswer::Password(value));
                self.dispatch(Command::StartOperationWithRetry(OperationSpec {
                    request,
                    retry: Some(retry),
                }));
            }
        }
        self.error = None;
    }

    fn cancel_password(&mut self) {
        self.password_prompt = None;
        self.pending_temp = None;
        self.error = None;
        if self.test_prompt_pending {
            self.test_queue.clear();
            self.test_prompt_pending = false;
        }
        if self.ops.is_empty() {
            self.status = None;
        }
    }

    fn offer_overwrite_prompt(&mut self, message: &str, retry: OperationRetry) -> bool {
        if !is_overwrite_error(message) {
            return false;
        }
        self.overwrite_prompt = Some(OverwritePrompt {
            message: LocaleText::plain(message.to_owned()),
            retry: Some(retry),
        });
        self.error = None;
        true
    }

    fn submit_overwrite(&mut self, mode: OverwriteMode) {
        let Some(prompt) = self.overwrite_prompt.take() else {
            return;
        };
        let Some(retry) = prompt.retry else {
            return;
        };
        let request = retry.rebuild(&PromptAnswer::Overwrite(mode));
        self.dispatch(Command::StartOperationWithRetry(OperationSpec {
            request,
            retry: Some(retry),
        }));
    }

    fn cancel_overwrite(&mut self) {
        self.overwrite_prompt = None;
        self.error = None;
        if self.ops.is_empty() {
            self.status = None;
        }
    }

    fn request_copy(&mut self, move_mode: bool) {
        if !self.archives.is_empty() {
            self.error = Some(LocaleText::key(Str::CopyInsideArchive));
            return;
        }
        if self.pending.is_some() {
            self.error = Some(LocaleText::key(Str::ListingAlready));
            return;
        }
        if self.fs_operation_running() {
            self.error = Some(LocaleText::key(Str::FileOpAlready));
            return;
        }
        let names = self.operated_names();
        if names.is_empty() {
            self.error = Some(LocaleText::key(Str::NothingSelected));
            return;
        }
        let dest = self.path.display().to_string();
        let info = copy_info_text(self.locale, &copy_info(&self.entries, &dest, &names));
        let sources = names.iter().map(|name| self.path.join(name)).collect();
        self.file_copy_dialog = FileCopyDialog {
            open: true,
            move_mode,
            dest,
            sources,
            info,
        };
        self.error = None;
    }

    fn submit_copy(&mut self) {
        if !self.file_copy_dialog.open {
            return;
        }
        let dest = self.file_copy_dialog.dest.trim().to_owned();
        if dest.is_empty() {
            self.error = Some(LocaleText::key(Str::ChooseDest));
            return;
        }
        if self.fs_operation_running() {
            self.error = Some(LocaleText::key(Str::FileOpAlready));
            return;
        }
        let dialog = self.file_copy_dialog.clone();
        if dialog.sources.is_empty() {
            self.error = Some(LocaleText::key(Str::NothingSelected));
            return;
        }
        let (kind, progress) = if dialog.move_mode {
            (OperationKind::Move, Str::MovingN)
        } else {
            (OperationKind::Copy, Str::CopyingN)
        };
        let description = LocaleText::with(
            progress,
            &[("{n}", LocaleText::plain(dialog.sources.len().to_string()))],
        );
        self.file_copy_dialog.open = false;
        self.file_copy_dialog.sources.clear();
        self.file_copy_dialog.info.clear();
        self.start_fs_operation(
            OperationRequest {
                kind,
                description,
                args: Vec::new(),
            },
            FsOperation::Copy {
                sources: dialog.sources,
                dest: PathBuf::from(dest),
                move_mode: dialog.move_mode,
            },
        );
    }

    fn cancel_copy(&mut self) {
        self.file_copy_dialog = FileCopyDialog::default();
        self.error = None;
    }

    fn request_delete(&mut self) {
        if !self.archives.is_empty() {
            self.error = Some(LocaleText::key(Str::DeleteInsideArchive));
            return;
        }
        if self.pending.is_some() {
            self.error = Some(LocaleText::key(Str::ListingAlready));
            return;
        }
        if self.fs_operation_running() {
            self.error = Some(LocaleText::key(Str::FileOpAlready));
            return;
        }
        let names = self.operated_names();
        if names.is_empty() {
            self.error = Some(LocaleText::key(Str::NothingSelected));
            return;
        }
        let paths = names.iter().map(|name| self.path.join(name)).collect();
        let (title, message) = if names.len() == 1 {
            let name = &names[0];
            let is_dir = self
                .entries
                .iter()
                .any(|entry| entry.name == *name && entry.is_dir);
            if is_dir {
                (
                    Str::ConfirmFolderDelete,
                    LocaleText::with(
                        Str::DeleteFolderQuestion,
                        &[("{name}", LocaleText::plain(name.clone()))],
                    ),
                )
            } else {
                (
                    Str::ConfirmFileDelete,
                    LocaleText::with(
                        Str::DeleteFileQuestion,
                        &[("{name}", LocaleText::plain(name.clone()))],
                    ),
                )
            }
        } else {
            (
                Str::ConfirmMultipleDelete,
                LocaleText::with(
                    Str::DeleteMultipleQuestion,
                    &[("{n}", LocaleText::plain(names.len().to_string()))],
                ),
            )
        };
        self.delete_prompt = DeletePrompt {
            open: true,
            paths,
            title: LocaleText::key(title),
            message,
        };
        self.error = None;
    }

    fn confirm_delete(&mut self) {
        if !self.delete_prompt.open {
            return;
        }
        let prompt = self.delete_prompt.clone();
        if self.fs_operation_running() {
            self.error = Some(LocaleText::key(Str::FileOpAlready));
            return;
        }
        self.delete_prompt.open = false;
        self.delete_prompt.paths.clear();
        let description = LocaleText::with(
            Str::DeletingN,
            &[("{n}", LocaleText::plain(prompt.paths.len().to_string()))],
        );
        self.start_fs_operation(
            OperationRequest {
                kind: OperationKind::Delete,
                description,
                args: Vec::new(),
            },
            FsOperation::Delete {
                paths: prompt.paths,
            },
        );
    }

    fn cancel_delete(&mut self) {
        self.delete_prompt = DeletePrompt::default();
        self.error = None;
    }

    fn request_rename(&mut self) {
        if !self.archives.is_empty() {
            self.error = Some(LocaleText::key(Str::RenameInsideArchive));
            return;
        }
        let Some(name) = self.info_target() else {
            self.error = Some(LocaleText::key(Str::SelectOneItem));
            return;
        };
        self.name_dialog = NameDialog {
            open: true,
            kind: NameDialogKind::Rename,
            name: name.clone(),
            value: name,
        };
        self.error = None;
    }

    fn request_new_folder(&mut self) {
        if !self.archives.is_empty() {
            self.error = Some(LocaleText::key(Str::CreateFolderInsideArchive));
            return;
        }
        if self.pending.is_some() {
            self.error = Some(LocaleText::key(Str::ListingAlready));
            return;
        }
        if self.fs_operation_running() {
            self.error = Some(LocaleText::key(Str::FileOpAlready));
            return;
        }
        self.name_dialog = NameDialog {
            open: true,
            kind: NameDialogKind::Folder,
            name: String::new(),
            value: Str::NewFolder.text(self.locale).to_owned(),
        };
        self.error = None;
    }

    fn request_create_file(&mut self) {
        if !self.archives.is_empty() {
            self.error = Some(LocaleText::key(Str::CreateFileInsideArchive));
            return;
        }
        if self.pending.is_some() {
            self.error = Some(LocaleText::key(Str::ListingAlready));
            return;
        }
        if self.fs_operation_running() {
            self.error = Some(LocaleText::key(Str::FileOpAlready));
            return;
        }
        self.name_dialog = NameDialog {
            open: true,
            kind: NameDialogKind::File,
            name: String::new(),
            value: Str::NewFile.text(self.locale).to_owned(),
        };
        self.error = None;
    }

    fn submit_name(&mut self) {
        if !self.name_dialog.open {
            return;
        }
        let dialog = self.name_dialog.clone();
        let name = dialog.value.trim().to_owned();
        if dialog.kind == NameDialogKind::Rename {
            if name.is_empty() {
                self.error = Some(LocaleText::key(Str::RenameEmptyName));
                return;
            }
            if let Err(key) = validate_folder_name(&name) {
                let key = if key == Str::EnterFolderName {
                    Str::RenameEmptyName
                } else {
                    Str::RenameInvalidName
                };
                self.error = Some(LocaleText::key(key));
                return;
            }
            let Some(before) = self.info_target() else {
                self.error = Some(LocaleText::key(Str::SelectOneItem));
                return;
            };
            if name != before && self.path.join(&name).exists() {
                self.error = Some(LocaleText::key(Str::RenameTargetExists));
                return;
            }
            if self.fs_operation_running() {
                self.error = Some(LocaleText::key(Str::FileOpAlready));
                return;
            }
            self.name_dialog.open = false;
            self.start_fs_operation(
                OperationRequest {
                    kind: OperationKind::Rename,
                    description: LocaleText::key(Str::RenamedStatus),
                    args: Vec::new(),
                },
                FsOperation::Rename {
                    path: self.path.join(&before),
                    new_name: name,
                },
            );
            return;
        }
        if let Err(key) = validate_folder_name(&name) {
            self.error = Some(LocaleText::key(key));
            return;
        }
        if self.fs_operation_running() {
            self.error = Some(LocaleText::key(Str::FileOpAlready));
            return;
        }
        let path = self.path.join(&name);
        let (kind, operation, description) = if dialog.kind == NameDialogKind::Folder {
            (
                OperationKind::CreateFolder,
                FsOperation::CreateFolder { path },
                Str::CreatingFolder,
            )
        } else {
            (
                OperationKind::CreateFile,
                FsOperation::CreateFile { path },
                Str::CreatingFile,
            )
        };
        self.name_dialog.open = false;
        self.start_fs_operation(
            OperationRequest {
                kind,
                description: LocaleText::key(description),
                args: Vec::new(),
            },
            operation,
        );
    }

    fn cancel_name(&mut self) {
        self.name_dialog = NameDialog::default();
        self.error = None;
    }

    fn request_info(&mut self) {
        let rows = self.visible_entries();
        let names: Vec<String> = self
            .table
            .selection
            .keys()
            .filter_map(|key| rows.get(key as usize))
            .map(|entry| entry.name.clone())
            .filter(|name| name != PARENT_NAME)
            .collect();
        if names.len() > 1 {
            let info = copy_info(&rows, &self.display_path(), &names);
            self.info_dialog = InfoDialog {
                open: true,
                rows: aggregated_info_rows(self.locale, &info),
            };
            self.error = None;
            return;
        }
        let Some(name) = self.info_target() else {
            self.error = Some(LocaleText::key(Str::SelectOneItem));
            return;
        };
        if let Some(archive) = self.archives.last() {
            let member = archive_member_path(&archive.folder, &name);
            let entry = archive
                .entries
                .iter()
                .find(|entry| entry.path == member)
                .cloned();
            let full = PathBuf::from(self.display_path()).join(&name);
            let raw = match &entry {
                Some(entry) => archive_info_rows(&full.display().to_string(), &name, entry),
                None => vec![
                    (Str::RowName, InfoValue::Text(name.clone())),
                    (Str::RowPath, InfoValue::Text(full.display().to_string())),
                ],
            };
            self.info_dialog = InfoDialog {
                open: true,
                rows: localized_info_rows(self.locale, raw),
            };
            self.error = None;
            return;
        }
        if self.pending.is_some() {
            self.error = Some(LocaleText::key(Str::ListingAlready));
            return;
        }
        if self.info_rx.is_some() {
            self.error = Some(LocaleText::key(Str::PropertiesAlready));
            return;
        }
        let path = self.path.join(&name);
        let provider = self.file_info_provider.clone();
        let ctx = self.ctx.clone();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let result = provider(&path);
            let _ = tx.send(result);
            if let Some(ctx) = &ctx {
                ctx.request_repaint();
            }
        });
        self.info_rx = Some(rx);
        self.error = None;
    }

    fn close_info(&mut self) {
        self.info_dialog.open = false;
        self.error = None;
    }

    fn submit_file_conflict(&mut self, choice: FileOverwrite) {
        if self.file_conflict.take().is_none() {
            return;
        }
        if let Some(op) = self.ops.values().next() {
            op.answer(choice);
        }
        self.error = None;
    }

    fn cancel_file_conflict(&mut self) {
        self.submit_file_conflict(FileOverwrite::Cancel);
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

pub const CJK_FONT: &[u8] = include_bytes!("assets/droid-sans-fallback-cjk-subset.ttf");

pub fn install_cjk_font(ctx: &egui::Context) {
    ctx.add_font(egui::FontInsert::new(
        "cjk-fallback",
        egui::FontData::from_static(CJK_FONT),
        vec![
            egui::InsertFontFamily {
                family: egui::FontFamily::Proportional,
                priority: egui::FontPriority::Lowest,
            },
            egui::InsertFontFamily {
                family: egui::FontFamily::Monospace,
                priority: egui::FontPriority::Lowest,
            },
        ],
    ));
}

fn install_icon_font(ctx: &egui::Context) {
    for font in iconflow::fonts() {
        ctx.add_font(egui::FontInsert::new(
            font.family,
            egui::FontData::from_static(font.bytes),
            vec![egui::InsertFontFamily {
                family: egui::FontFamily::Name(font.family.into()),
                priority: egui::FontPriority::Highest,
            }],
        ));
    }
}

pub fn setup(ctx: &egui::Context) {
    egui_extras::install_image_loaders(ctx);
    fastframe_icons::install::<Icon>(ctx);

    let mut fonts = fastframe_fonts::FontSetup::default().definitions();
    let rendering = fastframe_text::detect();
    rendering.apply_to(&mut fonts);
    ctx.set_fonts(fonts);
    install_icon_font(ctx);
    install_cjk_font(ctx);
    ctx.all_styles_mut(|style| rendering.apply_to_visuals(&mut style.visuals));
    fastframe_ui::set_look(ctx, Look::studio().with_theme(Theme::studio()));
    ctx.set_theme(egui::ThemePreference::System);
    ctx.set_zoom_factor(1.15);
}

pub fn setup_test(ctx: &egui::Context) {
    egui_extras::install_image_loaders(ctx);
    fastframe_icons::install::<Icon>(ctx);
    install_icon_font(ctx);
    install_cjk_font(ctx);
    fastframe_ui::set_look(ctx, Look::studio().with_theme(Theme::studio()));
    ctx.set_theme(egui::ThemePreference::System);
    ctx.set_zoom_factor(1.15);
}

fn menu_button(ui: &mut Ui, label: &str) -> egui::Response {
    ui.add(Button::new(label).small())
}

fn menu_bar(ui: &mut Ui, commands: &mut Vec<Command>, mode: egui::ThemePreference, locale: Locale) {
    ui.horizontal(|ui| {
        let file = menu_button(ui, Str::MenuFile.text(locale));
        Menu::new().show(&file, |menu| {
            if menu.item(Str::MenuOpenArchive.text(locale)).clicked() {
                commands.push(Command::RequestOpenArchive);
            }
            if menu.item(Str::MenuExit.text(locale)).clicked() {
                commands.push(Command::Exit);
            }
        });

        let edit = menu_button(ui, Str::MenuEdit.text(locale));
        Menu::new().show(&edit, |menu| {
            if menu.item(Str::MenuSelectAll.text(locale)).clicked() {
                commands.push(Command::SelectAll);
            }
            if menu.item(Str::DeselectAll.text(locale)).clicked() {
                commands.push(Command::DeselectAll);
            }
            if menu.item(Str::MenuInvertSelection.text(locale)).clicked() {
                commands.push(Command::InvertSelection);
            }
            if menu.item(Str::MenuSelect.text(locale)).clicked() {
                commands.push(Command::RequestSelectByMask(true));
            }
            if menu.item(Str::MenuDeselect.text(locale)).clicked() {
                commands.push(Command::RequestSelectByMask(false));
            }
            if menu.item(Str::MenuSelectByType.text(locale)).clicked() {
                commands.push(Command::SelectByType(true));
            }
            if menu.item(Str::MenuDeselectByType.text(locale)).clicked() {
                commands.push(Command::SelectByType(false));
            }
        });

        let view = menu_button(ui, Str::MenuView.text(locale));
        Menu::new().show(&view, |menu| {
            if menu.item(Str::MenuRefresh.text(locale)).clicked() {
                commands.push(Command::Refresh);
            }
            menu.submenu(Str::MenuAppearance.text(locale), |menu| {
                for (key, value) in [
                    (Str::ThemeAutomatic, egui::ThemePreference::System),
                    (Str::ThemeLight, egui::ThemePreference::Light),
                    (Str::ThemeDark, egui::ThemePreference::Dark),
                ] {
                    if menu
                        .add(MenuItem::new(key.text(locale)).checked(mode == value))
                        .clicked()
                    {
                        commands.push(Command::SetMode(value));
                    }
                }
            });
            menu.submenu(Str::LanguageLabel.text(locale), |menu| {
                for available in Locale::ALL {
                    if menu
                        .add(
                            MenuItem::new(language_name(available).text(locale))
                                .checked(available == locale),
                        )
                        .clicked()
                    {
                        commands.push(Command::SetLocale(available));
                    }
                }
            });
        });

        let favorites = menu_button(ui, Str::MenuFavorites.text(locale));
        Menu::new().show(&favorites, |menu| {
            if menu.item(Str::MenuAddCurrentFolder.text(locale)).clicked() {
                commands.push(Command::NotImplemented(Str::MenuFavorites));
            }
        });

        let tools = menu_button(ui, Str::MenuTools.text(locale));
        Menu::new().show(&tools, |menu| {
            if menu.item(Str::Options.text(locale)).clicked() {
                commands.push(Command::NotImplemented(Str::Options));
            }
        });

        let help = menu_button(ui, Str::MenuHelp.text(locale));
        Menu::new().show(&help, |menu| {
            if menu.item(Str::MenuAboutShort.text(locale)).clicked() {
                commands.push(Command::About);
            }
        });
    });
}

fn toolbar(ui: &mut Ui, commands: &mut Vec<Command>, locale: Locale) {
    let color = fastframe_ui::tokens(ui.ctx()).foreground;
    let archive = [
        (Icon::Add, Str::AddButton),
        (Icon::Extract, Str::ToolExtract),
        (Icon::Test, Str::ToolTest),
    ];
    let standard = [
        (Icon::Copy, Str::ToolCopy),
        (Icon::Move, Str::ToolMove),
        (Icon::Delete, Str::MenuDelete),
        (Icon::Info, Str::ToolInfo),
    ];
    ui.horizontal(|ui| {
        let group = ButtonGroup::new()
            .buttons(archive.iter().map(|(icon, key)| {
                Button::new(key.text(locale))
                    .small()
                    .icon(icon.image(color, 16.0))
            }))
            .show(ui);
        if let Some(index) = group.clicked {
            match archive[index].1 {
                Str::AddButton => commands.push(Command::RequestAdd),
                Str::ToolExtract => commands.push(Command::RequestExtract),
                Str::ToolTest => commands.push(Command::RequestTest),
                key => commands.push(Command::NotImplemented(key)),
            }
        }
        ui.add(egui::Separator::default().vertical());
        let group = ButtonGroup::new()
            .buttons(standard.iter().map(|(icon, key)| {
                Button::new(key.text(locale))
                    .small()
                    .icon(icon.image(color, 16.0))
            }))
            .show(ui);
        if let Some(index) = group.clicked {
            match standard[index].1 {
                Str::ToolCopy => commands.push(Command::RequestCopy),
                Str::ToolMove => commands.push(Command::RequestMove),
                Str::MenuDelete => commands.push(Command::RequestDelete),
                Str::ToolInfo => commands.push(Command::RequestInfo),
                key => commands.push(Command::NotImplemented(key)),
            }
        }
    });
}

fn address(ui: &mut Ui, path: &mut String, commands: &mut Vec<Command>, locale: Locale) {
    let color = fastframe_ui::tokens(ui.ctx()).foreground;
    ui.horizontal(|ui| {
        if ui
            .add(
                Button::icon_only(Icon::Up.image(color, 14.0))
                    .small()
                    .tooltip(Str::AddressUp.text(locale)),
            )
            .clicked()
        {
            commands.push(Command::Up);
        }
        let response = Input::new(path)
            .small()
            .accessibility_label(Str::AddressLabel.text(locale))
            .show(ui);
        if response.submitted {
            commands.push(Command::Navigate(PathBuf::from(path.clone())));
        }
    });
}

fn remix_style(dark: bool) -> Style {
    if dark { Style::Filled } else { Style::Outline }
}

fn remix_icon(name: &str, dark: bool) -> Option<IconRef> {
    iconflow::try_icon(Pack::Remixicon, name, remix_style(dark), Size::Regular).ok()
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

fn entry_icon(entry: &FsEntry) -> (&'static str, &'static str) {
    if entry.is_dir {
        return ("Folder", "folder");
    }
    if is_archive_candidate(&entry.name) {
        return ("Archive", "file-zip");
    }
    let extension = Path::new(&entry.name)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "c" | "cpp" | "h" | "js" | "json" | "py" | "rs" | "sh" | "toml" | "ts" => {
            ("Code", "file-code")
        }
        "bmp" | "gif" | "ico" | "jpeg" | "jpg" | "png" | "svg" | "webp" => ("Image", "image"),
        "log" | "md" | "rst" | "txt" => ("Text", "file-text"),
        _ => ("File", "file"),
    }
}

fn row_icon(ui: &mut Ui, entry: &FsEntry) {
    let (_, name) = entry_icon(entry);
    let Some(icon) = remix_icon(name, ui.visuals().dark_mode) else {
        return;
    };
    let Some(glyph) = char::from_u32(icon.codepoint) else {
        return;
    };
    let font = egui::FontId::new(16.0, egui::FontFamily::Name(icon.family.into()));
    let color = fastframe_ui::tokens(ui.ctx()).foreground;
    ui.add(egui::Label::new(
        egui::RichText::new(glyph.to_string())
            .font(font)
            .color(color),
    ));
}

fn file_table(
    ui: &mut Ui,
    table: &mut TableState,
    entries: &[FsEntry],
    locale: Locale,
) -> (Option<usize>, bool) {
    let columns = [
        Column::new("name", Str::ColumnName.text(locale))
            .width(260.0)
            .fill()
            .sortable()
            .text_center(true),
        Column::new("size", Str::ColumnSize.text(locale))
            .width(100.0)
            .text_center(true)
            .sortable(),
        Column::new("modified", Str::ColumnModified.text(locale))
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
        .multi_select(true)
        .app_selection(true)
        .show_cells(ui, entries.len(), |ui, cell| {
            let entry = &entries[cell.row];
            match cell.column {
                0 => {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        row_icon(ui, entry);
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

fn status_bar(
    ui: &mut Ui,
    entries: &[FsEntry],
    table: &TableState,
    path: &str,
    status: Option<String>,
    error: Option<String>,
    locale: Locale,
) {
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
        Str::ObjectsSelected.fmt(
            locale,
            &[("{n}", &format!("{selected} / {}", entries.len()))],
        ),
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
        ui.add(Label::new(path).font(TextRole::Caption));
        ui.add(egui::Separator::default().vertical());
        if let Some(status) = status {
            ui.add(Label::new(status).font(TextRole::Caption));
            ui.add(egui::Separator::default().vertical());
        }
        if let Some(error) = error {
            ui.colored_label(egui::Color32::RED, error);
        }
    });
}

fn key_commands(
    ctx: &egui::Context,
    table: &TableState,
    rows: usize,
    commands: &mut Vec<Command>,
    blocked: bool,
) {
    if blocked {
        return;
    }
    ctx.input(|input| {
        let ctrl = input.modifiers.ctrl || input.modifiers.command;
        let plain = |key: egui::Key| {
            input.key_pressed(key) && !ctrl && !input.modifiers.alt && !input.modifiers.shift
        };
        let shifted = |key: egui::Key| {
            input.key_pressed(key) && input.modifiers.shift && !ctrl && !input.modifiers.alt
        };
        if plain(egui::Key::Enter) {
            if let Some(key) = table.selection.cursor() {
                commands.push(Command::Activate(key as usize));
            }
            return;
        }
        if plain(egui::Key::Backspace) {
            commands.push(Command::Up);
            return;
        }
        if input.key_pressed(egui::Key::A) && ctrl && !input.modifiers.alt && !input.modifiers.shift
        {
            commands.push(Command::SelectAll);
            return;
        }
        if plain(egui::Key::Insert) {
            commands.push(Command::ToggleFocusedRow);
            return;
        }
        let mask = if input.key_pressed(egui::Key::Plus) {
            Some(true)
        } else if input.key_pressed(egui::Key::Minus) {
            Some(false)
        } else {
            None
        };
        if let Some(select) = mask {
            if input.modifiers.alt && !ctrl && !input.modifiers.shift {
                commands.push(Command::SelectByType(select));
            } else if input.modifiers.shift && !ctrl && !input.modifiers.alt {
                commands.push(if select {
                    Command::SelectAll
                } else {
                    Command::DeselectAll
                });
            } else if !ctrl && !input.modifiers.alt {
                commands.push(Command::RequestSelectByMask(select));
            }
            return;
        }
        let step = [
            (egui::Key::ArrowUp, -1),
            (egui::Key::ArrowDown, 1),
            (egui::Key::Home, -(rows as isize)),
            (egui::Key::End, rows as isize),
            (egui::Key::PageUp, -10),
            (egui::Key::PageDown, 10),
        ]
        .into_iter()
        .find(|(key, _)| plain(*key) || shifted(*key));
        if let Some((_, delta)) = step {
            commands.push(Command::MoveFocus {
                delta,
                shift: input.modifiers.shift,
            });
        }
    });
}

fn select_dialog(ui: &mut Ui, app: &mut App, locale: Locale) {
    if !app.select_dialog.open {
        return;
    }
    let title = if app.select_dialog.select {
        Str::MenuSelect
    } else {
        Str::MenuDeselect
    }
    .text(locale);
    let mut submit = false;
    let mut cancel = false;
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .show(ui.ctx(), |ui| {
            let dialog = &mut app.select_dialog;
            ui.horizontal(|ui| {
                ui.label(Str::SelectMaskLabel.text(locale));
                Input::new(&mut dialog.mask)
                    .small()
                    .accessibility_label(Str::SelectMaskLabel.text(locale))
                    .show(ui);
            });
            ui.horizontal(|ui| {
                submit = ui.button(Str::Ok.text(locale)).clicked();
                cancel = ui.button(Str::Cancel.text(locale)).clicked();
            });
        });
    if submit {
        app.dispatch(Command::SubmitSelectByMask);
    } else if cancel {
        app.dispatch(Command::CancelSelectByMask);
    }
}

fn password_dialog(ui: &mut Ui, app: &mut App, locale: Locale) {
    let Some(prompt) = app.password_prompt.as_mut() else {
        return;
    };
    let mut submit = false;
    let mut cancel = false;
    let message = prompt.message.text(locale);
    let mut show = prompt.show_password;
    egui::Window::new(Str::EnterPasswordWindow.text(locale))
        .collapsible(false)
        .resizable(false)
        .show(ui.ctx(), |ui| {
            ui.label(message.as_str());
            ui.horizontal(|ui| {
                ui.label(Str::EnterPasswordLabel.text(locale));
                let field = ui.add(
                    egui::TextEdit::singleline(&mut prompt.value)
                        .password(!show)
                        .hint_text(Str::PasswordHint.text(locale)),
                );
                ui.ctx().accesskit_node_builder(field.id, |node| {
                    node.set_label(Str::PasswordField.text(locale))
                });
            });
            ui.checkbox(&mut show, Str::ShowPassword.text(locale));
            ui.horizontal(|ui| {
                submit = ui.button(Str::Ok.text(locale)).clicked();
                cancel = ui.button(Str::Cancel.text(locale)).clicked();
            });
        });
    prompt.show_password = show;
    if submit {
        app.submit_password();
    } else if cancel {
        app.cancel_password();
    }
}

fn overwrite_dialog(ui: &mut Ui, app: &mut App, locale: Locale) {
    let Some(prompt) = app.overwrite_prompt.as_ref() else {
        return;
    };
    let message = prompt.message.text(locale);
    let mut choice = None;
    let mut cancel = false;
    egui::Window::new(Str::ConfirmFileReplace.text(locale))
        .collapsible(false)
        .resizable(false)
        .show(ui.ctx(), |ui| {
            ui.label(Str::DestinationContains.text(locale));
            ui.label(Str::ReplaceQuestionWithThis.text(locale));
            ui.label(message.as_str());
            ui.label(Str::ExtractionScope.text(locale));
            ui.horizontal(|ui| {
                if ui.button(Str::Yes.text(locale)).clicked() {
                    choice = Some(OverwriteMode::Overwrite);
                }
                if ui.button(Str::YesToAll.text(locale)).clicked() {
                    choice = Some(OverwriteMode::Overwrite);
                }
                if ui.button(Str::AutoRename.text(locale)).clicked() {
                    choice = Some(OverwriteMode::RenameNew);
                }
            });
            ui.horizontal(|ui| {
                if ui.button(Str::No.text(locale)).clicked() {
                    choice = Some(OverwriteMode::Skip);
                }
                if ui.button(Str::NoToAll.text(locale)).clicked() {
                    choice = Some(OverwriteMode::Skip);
                }
                cancel = ui.button(Str::Cancel.text(locale)).clicked();
            });
        });
    if let Some(mode) = choice {
        app.submit_overwrite(mode);
    } else if cancel {
        app.cancel_overwrite();
    }
}

fn add_dialog(ui: &mut Ui, app: &mut App, locale: Locale) {
    if !app.add_dialog.open {
        return;
    }
    let mut submit = false;
    let mut cancel = false;
    let paths = app.add_dialog.paths.clone();
    egui::Window::new(Str::AddDialogTitle.text(locale))
        .collapsible(false)
        .resizable(false)
        .show(ui.ctx(), |ui| {
            let dialog = &mut app.add_dialog;
            ui.horizontal(|ui| {
                ui.label(Str::ArchiveLabel.text(locale));
                Input::new(&mut dialog.archive)
                    .small()
                    .accessibility_label(Str::ArchiveField.text(locale))
                    .show(ui);
            });
            ui.horizontal(|ui| {
                ui.label(Str::ArchiveFormatLabel.text(locale));
                ui.radio_value(
                    &mut dialog.format,
                    Format::SevenZ,
                    Str::FormatSevenZ.text(locale),
                );
                ui.radio_value(&mut dialog.format, Format::Zip, Str::FormatZip.text(locale));
            });
            ui.horizontal(|ui| {
                ui.label(Str::CompressionLevelLabel.text(locale));
                for (level, key) in [
                    (Level::Store, Str::LevelStore),
                    (Level::Fastest, Str::LevelFastest),
                    (Level::Fast, Str::LevelFast),
                    (Level::Normal, Str::LevelNormal),
                    (Level::Maximum, Str::LevelMaximum),
                    (Level::Ultra, Str::LevelUltra),
                ] {
                    ui.radio_value(&mut dialog.level, level, key.text(locale));
                }
            });
            if dialog.format == Format::SevenZ {
                ui.horizontal(|ui| {
                    ui.label(Str::CompressionMethodLabel.text(locale));
                    ui.radio_value(&mut dialog.method, None, Str::MethodDefault.text(locale));
                    ui.radio_value(
                        &mut dialog.method,
                        Some(Method::Lzma2),
                        Str::MethodLzma2.text(locale),
                    );
                    ui.radio_value(
                        &mut dialog.method,
                        Some(Method::Lzma),
                        Str::MethodLzma.text(locale),
                    );
                    ui.checkbox(&mut dialog.solid, Str::SolidBlockLabel.text(locale));
                });
            }
            ui.horizontal(|ui| {
                ui.label(Str::Dictionary.text(locale));
                Input::new(&mut dialog.dict_mb)
                    .small()
                    .accessibility_label(Str::DictionaryField.text(locale))
                    .show(ui);
                ui.label(Str::Threads.text(locale));
                Input::new(&mut dialog.threads)
                    .small()
                    .accessibility_label(Str::ThreadsField.text(locale))
                    .show(ui);
                ui.label(Str::Split.text(locale));
                Input::new(&mut dialog.split)
                    .small()
                    .accessibility_label(Str::SplitField.text(locale))
                    .show(ui);
            });
            ui.horizontal(|ui| {
                ui.label(Str::ParametersLabel.text(locale));
                Input::new(&mut dialog.parameters)
                    .small()
                    .accessibility_label(Str::ParametersField.text(locale))
                    .show(ui);
            });
            ui.horizontal(|ui| {
                ui.label(Str::UpdateModeLabel.text(locale));
                for (mode, key) in [
                    (UpdateMode::AddAndReplace, Str::UpdateAddReplace),
                    (UpdateMode::UpdateAndAdd, Str::UpdateUpdateAdd),
                    (UpdateMode::FreshenExisting, Str::UpdateFreshen),
                    (UpdateMode::Synchronize, Str::UpdateSynchronize),
                ] {
                    ui.radio_value(&mut dialog.update, mode, key.text(locale));
                }
            });
            ui.strong(Str::Options.text(locale));
            ui.horizontal(|ui| {
                ui.checkbox(
                    &mut dialog.compress_shared,
                    Str::CompressShared.text(locale),
                );
                ui.checkbox(
                    &mut dialog.delete_after,
                    Str::DeleteAfterCompress.text(locale),
                );
            });
            ui.strong(Str::EncryptionGroup.text(locale));
            ui.horizontal(|ui| {
                ui.label(Str::EnterPasswordLabel.text(locale));
                let field = ui.add(
                    egui::TextEdit::singleline(&mut dialog.password)
                        .password(!dialog.show_password)
                        .hint_text(Str::PasswordHint.text(locale)),
                );
                ui.ctx().accesskit_node_builder(field.id, |node| {
                    node.set_label(Str::AddPasswordField.text(locale))
                });
                ui.label(Str::ReenterPasswordLabel.text(locale));
                let field = ui.add(
                    egui::TextEdit::singleline(&mut dialog.password_repeat)
                        .password(!dialog.show_password)
                        .hint_text(Str::PasswordHint.text(locale)),
                );
                ui.ctx().accesskit_node_builder(field.id, |node| {
                    node.set_label(Str::RepeatPasswordField.text(locale))
                });
            });
            ui.horizontal(|ui| {
                ui.checkbox(
                    &mut dialog.show_password,
                    Str::ShowPasswordLabel.text(locale),
                );
                ui.checkbox(
                    &mut dialog.encrypt_filenames,
                    Str::EncryptFilenamesLabel.text(locale),
                );
            });
            ui.strong(Str::FilesLabel.text(locale));
            for path in &paths {
                ui.monospace(path);
            }
            ui.horizontal(|ui| {
                submit = ui.button(Str::Ok.text(locale)).clicked();
                cancel = ui.button(Str::Cancel.text(locale)).clicked();
            });
        });
    if submit {
        app.dispatch(Command::SubmitAdd);
    } else if cancel {
        app.dispatch(Command::CancelAdd);
    }
}

fn extract_dialog(ui: &mut Ui, app: &mut App, locale: Locale) {
    if !app.extract_dialog.open {
        return;
    }
    let mut submit = false;
    let mut cancel = false;
    let title = Str::ExtractTitle.fmt(
        locale,
        &[(
            "{archive}",
            &app.extract_dialog.archive.display().to_string(),
        )],
    );
    let items = app.extract_dialog.items.clone();
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .show(ui.ctx(), |ui| {
            let dialog = &mut app.extract_dialog;
            ui.horizontal(|ui| {
                ui.label(Str::ExtractTo.text(locale));
                Input::new(&mut dialog.dest)
                    .small()
                    .accessibility_label(Str::DestinationField.text(locale))
                    .show(ui);
            });
            ui.horizontal(|ui| {
                ui.strong(Str::SelectedItems.text(locale));
                for item in &items {
                    ui.monospace(item);
                }
            });
            ui.strong(Str::PathModeLabel.text(locale));
            ui.horizontal(|ui| {
                ui.radio_value(
                    &mut dialog.path_mode,
                    PathMode::Full,
                    Str::FullPathnames.text(locale),
                );
                ui.radio_value(
                    &mut dialog.path_mode,
                    PathMode::NoPaths,
                    Str::NoPathnames.text(locale),
                );
            });
            ui.checkbox(&mut dialog.eliminate_dup, Str::EliminateDup.text(locale));
            ui.strong(Str::OverwriteModeLabel.text(locale));
            ui.horizontal(|ui| {
                ui.radio_value(&mut dialog.overwrite, None, Str::OverwriteAsk.text(locale));
                ui.radio_value(
                    &mut dialog.overwrite,
                    Some(OverwriteMode::Overwrite),
                    Str::OverwriteWithoutPrompt.text(locale),
                );
                ui.radio_value(
                    &mut dialog.overwrite,
                    Some(OverwriteMode::Skip),
                    Str::OverwriteSkip.text(locale),
                );
                ui.radio_value(
                    &mut dialog.overwrite,
                    Some(OverwriteMode::RenameNew),
                    Str::OverwriteAutoRename.text(locale),
                );
                ui.radio_value(
                    &mut dialog.overwrite,
                    Some(OverwriteMode::RenameExisting),
                    Str::OverwriteRenameExisting.text(locale),
                );
            });
            ui.strong(Str::PasswordGroup.text(locale));
            ui.horizontal(|ui| {
                let field = ui.add(
                    egui::TextEdit::singleline(&mut dialog.password)
                        .password(!dialog.show_password)
                        .hint_text(Str::PasswordHint.text(locale)),
                );
                ui.ctx().accesskit_node_builder(field.id, |node| {
                    node.set_label(Str::ExtractPasswordField.text(locale))
                });
            });
            ui.checkbox(
                &mut dialog.show_password,
                Str::ShowPasswordLabel.text(locale),
            );
            ui.horizontal(|ui| {
                submit = ui.button(Str::Ok.text(locale)).clicked();
                cancel = ui.button(Str::Cancel.text(locale)).clicked();
            });
        });
    if submit {
        app.dispatch(Command::SubmitExtract);
    } else if cancel {
        app.dispatch(Command::CancelExtract);
    }
}

fn file_copy_dialog(ui: &mut Ui, app: &mut App, locale: Locale) {
    if !app.file_copy_dialog.open {
        return;
    }
    let dialog = app.file_copy_dialog.clone();
    let title = if dialog.move_mode {
        Str::MoveTitle
    } else {
        Str::CopyTitle
    }
    .text(locale);
    let prompt = if dialog.move_mode {
        Str::MoveTo
    } else {
        Str::CopyTo
    }
    .text(locale);
    let mut submit = false;
    let mut cancel = false;
    egui::Window::new(title)
        .id(egui::Id::unique("file-copy"))
        .collapsible(false)
        .resizable(true)
        .show(ui.ctx(), |ui| {
            ui.horizontal(|ui| {
                ui.label(prompt);
                Input::new(&mut app.file_copy_dialog.dest)
                    .small()
                    .accessibility_label(Str::DestinationField.text(locale))
                    .show(ui);
            });
            ui.monospace(&dialog.info);
            ui.horizontal(|ui| {
                submit = ui.button(Str::Ok.text(locale)).clicked();
                cancel = ui.button(Str::Cancel.text(locale)).clicked();
            });
        });
    if submit {
        app.dispatch(Command::SubmitCopy);
    } else if cancel {
        app.dispatch(Command::CancelCopy);
    }
}

fn delete_prompt(ui: &mut Ui, app: &mut App, locale: Locale) {
    if !app.delete_prompt.open {
        return;
    }
    let title = app.delete_prompt.title.text(locale);
    let message = app.delete_prompt.message.text(locale);
    let mut confirm = false;
    let mut cancel = false;
    egui::Window::new(title)
        .id(egui::Id::unique("file-delete"))
        .collapsible(false)
        .resizable(false)
        .show(ui.ctx(), |ui| {
            ui.label(message.as_str());
            ui.horizontal(|ui| {
                confirm = ui.button(Str::Yes.text(locale)).clicked();
                cancel = ui.button(Str::No.text(locale)).clicked();
            });
        });
    if confirm {
        app.dispatch(Command::ConfirmDelete);
    } else if cancel {
        app.dispatch(Command::CancelDelete);
    }
}

fn name_dialog(ui: &mut Ui, app: &mut App, locale: Locale) {
    if !app.name_dialog.open {
        return;
    }
    let kind = app.name_dialog.kind;
    let title = match kind {
        NameDialogKind::Rename => Str::RenameTitle,
        NameDialogKind::Folder => Str::CreateFolder,
        NameDialogKind::File => Str::MenuCreateFile,
    }
    .text(locale);
    let label = match kind {
        NameDialogKind::Rename => Str::RenameLabel,
        NameDialogKind::Folder => Str::FolderName,
        NameDialogKind::File => Str::FileName,
    }
    .text(locale);
    let mut submit = false;
    let mut cancel = false;
    egui::Window::new(title)
        .id(egui::Id::unique("file-name"))
        .collapsible(false)
        .resizable(false)
        .show(ui.ctx(), |ui| {
            ui.horizontal(|ui| {
                ui.label(label);
                Input::new(&mut app.name_dialog.value)
                    .small()
                    .accessibility_label(label)
                    .show(ui);
            });
            ui.horizontal(|ui| {
                submit = ui.button(Str::Ok.text(locale)).clicked();
                cancel = ui.button(Str::Cancel.text(locale)).clicked();
            });
        });
    if submit {
        app.dispatch(Command::SubmitName);
    } else if cancel {
        app.dispatch(Command::CancelName);
    }
}

fn file_conflict_dialog(ui: &mut Ui, app: &mut App, locale: Locale) {
    let Some(info) = app.file_conflict.clone() else {
        return;
    };
    let mut choice = None;
    egui::Window::new(Str::ConfirmFileReplace.text(locale))
        .id(egui::Id::unique("file-conflict"))
        .collapsible(false)
        .resizable(false)
        .show(ui.ctx(), |ui| {
            ui.strong(Str::DestinationContains.text(locale));
            ui.label(Str::ReplaceQuestion.text(locale));
            ui.monospace(info.destination.as_str());
            let mut existing = String::new();
            if let Some(size) = info.existing_size {
                existing.push_str(&Str::Bytes.fmt(locale, &[("{n}", &size.to_string())]));
            }
            if let Some(modified) = info.existing_modified {
                if !existing.is_empty() {
                    existing.push_str(", ");
                }
                existing.push_str(&format_modified(modified));
            }
            if !existing.is_empty() {
                ui.weak(existing);
            }
            ui.label(Str::WithThisOne.text(locale));
            ui.monospace(info.source.as_str());
            if let Some(size) = info.new_size {
                ui.weak(Str::Bytes.fmt(locale, &[("{n}", &size.to_string())]));
            }
            ui.horizontal(|ui| {
                if ui.button(Str::Yes.text(locale)).clicked() {
                    choice = Some(FileOverwrite::Yes);
                }
                if ui.button(Str::YesToAll.text(locale)).clicked() {
                    choice = Some(FileOverwrite::YesToAll);
                }
                if ui.button(Str::AutoRename.text(locale)).clicked() {
                    choice = Some(FileOverwrite::AutoRename);
                }
            });
            ui.horizontal(|ui| {
                if ui.button(Str::No.text(locale)).clicked() {
                    choice = Some(FileOverwrite::No);
                }
                if ui.button(Str::NoToAll.text(locale)).clicked() {
                    choice = Some(FileOverwrite::NoToAll);
                }
                if ui.button(Str::Cancel.text(locale)).clicked() {
                    choice = Some(FileOverwrite::Cancel);
                }
            });
        });
    if let Some(choice) = choice {
        app.dispatch(Command::SubmitFileConflict(choice));
    }
}

fn info_dialog(ui: &mut Ui, app: &mut App, locale: Locale) {
    if !app.info_dialog.open {
        return;
    }
    let rows = app.info_dialog.rows.clone();
    let mut close = false;
    egui::Window::new(Str::Properties.text(locale))
        .id(egui::Id::unique("file-info"))
        .collapsible(false)
        .resizable(true)
        .show(ui.ctx(), |ui| {
            for (key, value) in rows {
                ui.horizontal(|ui| {
                    ui.strong(key);
                    ui.label(value);
                });
            }
            if ui.button(Str::Close.text(locale)).clicked() {
                close = true;
            }
        });
    if close {
        app.dispatch(Command::CloseInfo);
    }
}

fn progress_window(ui: &mut Ui, app: &mut App, locale: Locale) {
    let mut cancel = false;
    let operations: Vec<(OperationKind, LocaleText, Vec<String>, ProgressCounts)> = app
        .ops
        .iter()
        .map(|(kind, op)| (*kind, op.description.clone(), op.lines.clone(), op.counts))
        .collect();
    for (kind, description, lines, counts) in operations {
        egui::Window::new(description.text(locale))
            .id(egui::Id::unique(format!("progress-{kind:?}")))
            .collapsible(false)
            .resizable(true)
            .show(ui.ctx(), |ui| {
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
                if let Some(last) = lines.last() {
                    ui.monospace(last);
                }
                for line in &lines[..lines.len().saturating_sub(1)] {
                    ui.label(line);
                }
                if ui.button(Str::Cancel.text(locale)).clicked() {
                    cancel = true;
                }
            });
    }
    if cancel {
        app.dispatch(Command::RequestCancel);
    }
    if app.cancel_confirm && !app.ops.is_empty() {
        let mut confirm = false;
        let mut dismiss = false;
        egui::Window::new(Str::CancelOperationTitle.text(locale))
            .collapsible(false)
            .resizable(false)
            .show(ui.ctx(), |ui| {
                ui.label(Str::ProgressAskCancel.text(locale));
                ui.horizontal(|ui| {
                    confirm = ui.button(Str::Yes.text(locale)).clicked();
                    dismiss = ui.button(Str::No.text(locale)).clicked();
                });
            });
        if confirm {
            app.dispatch(Command::ConfirmCancel);
        } else if dismiss {
            app.dispatch(Command::DismissCancel);
        }
    }
}

pub fn render(ui: &mut Ui, app: &mut App) {
    app.ctx = Some(ui.ctx().clone());
    app.background = fastframe_ui::tokens(ui.ctx()).background;
    app.drain_pending();
    let locale = app.locale;

    let shown_path = app.display_path();
    let mut path = shown_path.clone();
    let entries = app.visible_entries();
    let mut commands = Vec::new();
    let mut table = std::mem::take(&mut app.table);
    egui::Panel::top("menu").show(ui, |ui| menu_bar(ui, &mut commands, app.mode, locale));
    egui::Panel::top("toolbar").show(ui, |ui| toolbar(ui, &mut commands, locale));
    egui::Panel::top("address").show(ui, |ui| {
        address(ui, &mut path, &mut commands, locale);
    });
    egui::Panel::bottom("status")
        .frame(egui::Frame::NONE)
        .show(ui, |ui| {
            status_bar(
                ui,
                &entries,
                &table,
                &shown_path,
                app.status(),
                app.error(),
                locale,
            );
        });
    let central =
        egui::CentralPanel::default().show(ui, |ui| file_table(ui, &mut table, &entries, locale));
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
    let blocked = app.password_prompt.is_some()
        || app.overwrite_prompt.is_some()
        || app.file_conflict.is_some()
        || app.file_copy_dialog.open
        || app.delete_prompt.open
        || app.name_dialog.open
        || app.info_dialog.open
        || app.add_dialog.open
        || app.extract_dialog.open
        || app.select_dialog.open
        || app.about_open
        || app.cancel_confirm;
    key_commands(ui.ctx(), &table, entries.len(), &mut commands, blocked);

    app.table = table;
    if let Some(row) = activated {
        commands.push(Command::Activate(row));
    }
    for command in commands {
        app.dispatch(command);
    }
    select_dialog(ui, app, locale);
    password_dialog(ui, app, locale);
    overwrite_dialog(ui, app, locale);
    file_conflict_dialog(ui, app, locale);
    file_copy_dialog(ui, app, locale);
    delete_prompt(ui, app, locale);
    name_dialog(ui, app, locale);
    info_dialog(ui, app, locale);
    add_dialog(ui, app, locale);
    extract_dialog(ui, app, locale);
    progress_window(ui, app, locale);
    if app.about_open {
        let mut open = true;
        let mut close_requested = false;
        egui::Window::new(Str::AboutTitle.text(locale))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ui.ctx(), |ui| {
                ui.label(Str::AppTitle.text(locale));
                ui.label(Str::AboutDescription.text(locale));
                if ui.button(Str::Ok.text(locale)).clicked() {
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
        let path = PathBuf::from("/tmp/a.7z");
        app.archives.push(Archive {
            logical: path.clone(),
            path,
            entries,
            folder: folder.into(),
            password: None,
            temp: None,
            nested: None,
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
            app.error()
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
            app.archives.last().map(|archive| archive.folder.as_str()),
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
    fn prompt_debug_never_leaks_a_password() {
        let prompt = PasswordPrompt {
            archive: PathBuf::from("/tmp/a.7z"),
            message: "password required".into(),
            value: "secret".into(),
            show_password: true,
            action: PasswordAction::Open(PathBuf::from("/tmp/a.7z")),
        };
        let answer = PromptAnswer::Password("secret".into());
        let retry = OperationRetry::new(
            PathBuf::from("/tmp/a.7z"),
            true,
            false,
            |answer: &PromptAnswer| OperationRequest {
                kind: OperationKind::Extract,
                description: format!("{answer:?}").into(),
                args: vec!["secret".to_owned()],
            },
        );
        let spec = OperationSpec {
            request: OperationRequest {
                kind: OperationKind::Extract,
                description: "Extracting".into(),
                args: vec!["-psecret".to_owned()],
            },
            retry: Some(retry),
        };
        let command = Command::StartOperationWithRetry(spec);
        let open = Command::OpenArchive(PathBuf::from("/tmp/a.7z"), Some("secret".into()));
        for debug in [
            format!("{prompt:?}"),
            format!("{answer:?}"),
            format!("{command:?}"),
            format!("{open:?}"),
        ] {
            assert!(!debug.contains("secret"), "{debug}");
            assert!(debug.contains("<redacted>"), "{debug}");
        }
    }

    #[test]
    fn remix_icons_resolve_in_both_modes() {
        for name in [
            "folder",
            "file-zip",
            "file-code",
            "image",
            "file-text",
            "file",
        ] {
            let light = remix_icon(name, false).unwrap_or_else(|| panic!("no light {name}"));
            let dark = remix_icon(name, true).unwrap_or_else(|| panic!("no dark {name}"));
            assert_eq!(light.family, dark.family);
            assert_ne!(light.codepoint, dark.codepoint, "{name} did not change");
        }
        assert!(remix_icon("not-an-icon", false).is_none());
    }

    #[test]
    fn file_types_map_to_remix_names() {
        let cases = [
            ("dir", true, ("Folder", "folder")),
            ("a.7z", false, ("Archive", "file-zip")),
            ("a.rs", false, ("Code", "file-code")),
            ("a.png", false, ("Image", "image")),
            ("a.txt", false, ("Text", "file-text")),
            ("a.bin", false, ("File", "file")),
        ];
        for (name, is_dir, expected) in cases {
            let entry = FsEntry {
                name: name.into(),
                is_dir,
                ..FsEntry::default()
            };
            assert_eq!(entry_icon(&entry), expected);
        }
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
