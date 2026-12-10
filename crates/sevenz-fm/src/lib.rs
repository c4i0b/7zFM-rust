use eframe::egui;
use sevenz_fm_core::{
    AddOptions, BackendDecision, CopyInfo, Entry, Format, InfoValue, Level, Method, OverwriteMode,
    PathMode, ProgressCounts, UpdateMode, archive_child_counts, archive_entry_to_fs,
    archive_folder_size, child_path, format_size, is_archive_candidate,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

mod chrome;
mod command;
mod panel;
pub mod theme;
mod ui_kit;

pub use theme::{ThemeId, ThemeMode};

pub use command::{
    Command, DialogKind, ExternalTool, OptionsPage, ViewMode, ViewOption, WorkFolderMode,
};
pub use panel::{FlatListerProvider, FsListerProvider, Panel};
pub use sevenz_fm_core::{
    BenchmarkOptions, Column, ColumnVisibility, ConflictInfo, FileInfo, FileOverwrite, FsEntry,
    HashAlgorithm, HashOptions, Locale, SortKey, SortState, Str, TimeDisplay, column_value,
    format_time,
};

pub const APP_ICON: &[u8] = include_bytes!("assets/fm48.rgba");
pub const CJK_FONT: &[u8] = include_bytes!("assets/droid-sans-fallback-cjk-subset.ttf");
pub const HELP_URL: &str = "https://github.com/c4i0b/7zFM-rust#readme";

pub use ui_kit::{
    ICON_ADD, ICON_COPY, ICON_DELETE, ICON_EXTRACT, ICON_INFO, ICON_MOVE, ICON_TEST, Icons,
    ToolbarSlot,
};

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

fn overwrite_mode_label(mode: Option<OverwriteMode>, locale: Locale) -> &'static str {
    match mode {
        None => Str::OverwriteAsk.text(locale),
        Some(OverwriteMode::Overwrite) => Str::OverwriteWithoutPrompt.text(locale),
        Some(OverwriteMode::Skip) => Str::OverwriteSkip.text(locale),
        Some(OverwriteMode::RenameNew) => Str::OverwriteAutoRename.text(locale),
        Some(OverwriteMode::RenameExisting) => Str::OverwriteRenameExisting.text(locale),
    }
}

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

fn real_clock() -> ClockProvider {
    Arc::new(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs())
            .unwrap_or_default()
    })
}

fn real_help() -> HelpProvider {
    Arc::new(|| {
        #[cfg(windows)]
        {
            std::process::Command::new("cmd")
                .args(["/C", "start", "", HELP_URL])
                .spawn()
                .map(|_| ())
        }
        #[cfg(not(windows))]
        {
            std::process::Command::new("xdg-open")
                .arg(HELP_URL)
                .spawn()
                .map(|_| ())
        }
    })
}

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
    events: mpsc::Sender<FsOpEvent>,
    answers: mpsc::Receiver<FileOverwrite>,
    cancel: mpsc::Receiver<()>,
    ctx: Option<egui::Context>,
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
    events: mpsc::Sender<OpEvent>,
    cancel: mpsc::Receiver<()>,
    ctx: Option<egui::Context>,
    path_mode: PathMode,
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

fn real_dialogs() -> DialogsProvider {
    Arc::new(|kind: DialogKind| match kind {
        DialogKind::OpenArchive => rfd::FileDialog::new().pick_file().map(|p| vec![p]),
        DialogKind::PanelExtractDestination
        | DialogKind::AddFolder
        | DialogKind::CopyDestination
        | DialogKind::SplitDestination
        | DialogKind::CombineDestination
        | DialogKind::OptionsWorkFolder => rfd::FileDialog::new().pick_folder().map(|p| vec![p]),
        DialogKind::AddArchivePath => rfd::FileDialog::new()
            .set_file_name("archive.7z")
            .save_file()
            .map(|p| vec![p]),
        DialogKind::AddFiles => rfd::FileDialog::new().pick_files(),
        DialogKind::EditorViewer | DialogKind::EditorEditor | DialogKind::EditorDiff => {
            rfd::FileDialog::new().pick_file().map(|p| vec![p])
        }
    })
}

fn real_lister() -> ListerProvider {
    Arc::new(|path: String, password: Option<String>| {
        sevenz_fm_core::list_entries_with_password(Path::new(&path), password.as_deref())
    })
}

fn real_external_tool() -> ExternalToolProvider {
    Arc::new(|program, paths| {
        if program.trim().is_empty() {
            return Err(io::Error::other("no external tool configured"));
        }
        std::process::Command::new(program)
            .args(paths)
            .spawn()
            .map(|_| ())
    })
}

static MOUNT_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn unique_mount_dir() -> PathBuf {
    let sequence = MOUNT_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("7zfm-rust-mount-{}-{sequence}", std::process::id()))
}

fn real_mount() -> MountProvider {
    Arc::new(|request: MountRequest| {
        let (source, temp_dir) = match &request.nested {
            None => (PathBuf::from(&request.source), None),
            Some(nested) => {
                let dir = request
                    .temp_base
                    .as_deref()
                    .map_or_else(unique_mount_dir, |base| {
                        PathBuf::from(base).join(format!(
                            "7zfm-rust-mount-{}-{sequence}",
                            std::process::id(),
                            sequence = MOUNT_SEQUENCE.fetch_add(1, Ordering::Relaxed)
                        ))
                    });
                std::fs::create_dir_all(&dir)?;
                let extracted = sevenz_fm_core::mount_join(&dir, &nested.entry);
                if let Err(error) = sevenz_fm_core::extract(&sevenz_fm_core::ExtractOptions {
                    archive: PathBuf::from(&nested.parent_source),
                    paths: vec![nested.entry.clone()],
                    dest: dir.clone(),
                    password: nested.parent_password.clone(),
                    ..sevenz_fm_core::ExtractOptions::default()
                }) {
                    let _ = std::fs::remove_dir_all(&dir);
                    return Err(error);
                }
                (extracted, Some(dir))
            }
        };
        let entries = match sevenz_fm_core::list_entries_with_password(
            &source,
            request.password.as_deref(),
        ) {
            Ok(entries) => entries,
            Err(error) => {
                if let Some(dir) = &temp_dir {
                    let _ = std::fs::remove_dir_all(dir);
                }
                return Err(error);
            }
        };
        Ok(MountOutcome {
            source: source.display().to_string(),
            entries,
            temp_dir,
        })
    })
}

fn real_op_runner() -> OpRunnerProvider {
    Arc::new(|op: Op, mut control: OpControl| {
        let arg_sets: Vec<Vec<String>> = match &op {
            Op::Extract {
                archive,
                paths,
                dest,
                password,
                overwrite,
                eliminate_dup,
            } => vec![sevenz_fm_core::extract_command(
                &sevenz_fm_core::ExtractOptions {
                    archive: PathBuf::from(archive),
                    paths: paths.clone(),
                    dest: PathBuf::from(dest),
                    password: password.clone(),
                    overwrite: *overwrite,
                    path_mode: control.path_mode(),
                    eliminate_dup: *eliminate_dup,
                },
            )],
            Op::Add(options) => {
                sevenz_fm_core::validate_add_options(options)?;
                vec![sevenz_fm_core::add_command(options)]
            }
            Op::Test { targets, password } => targets
                .iter()
                .map(|target| {
                    sevenz_fm_core::test_command_with_paths(
                        Path::new(&target.archive),
                        &target.paths,
                        password.as_deref(),
                    )
                })
                .collect(),
            Op::Benchmark(options) => {
                if control.cancel_requested() {
                    return Ok(OpOutcome::Cancelled);
                }
                let output = sevenz_fm_core::benchmark(options)?;
                if control.cancel_requested() {
                    return Ok(OpOutcome::Cancelled);
                }
                control.emit_result(output.lines().map(ToOwned::to_owned).collect());
                return Ok(OpOutcome::Completed);
            }
            Op::Hash(options) => {
                if control.cancel_requested() {
                    return Ok(OpOutcome::Cancelled);
                }
                let output = sevenz_fm_core::hash(options)?;
                if control.cancel_requested() {
                    return Ok(OpOutcome::Cancelled);
                }
                control.emit_result(output.lines().map(ToOwned::to_owned).collect());
                return Ok(OpOutcome::Completed);
            }
            Op::FormatInfo => {
                if control.cancel_requested() {
                    return Ok(OpOutcome::Cancelled);
                }
                let output = sevenz_fm_core::format_info()?;
                if control.cancel_requested() {
                    return Ok(OpOutcome::Cancelled);
                }
                control.emit_result(output.lines().map(ToOwned::to_owned).collect());
                return Ok(OpOutcome::Completed);
            }
            Op::DeleteFromArchive { archive, paths } => {
                if control.cancel_requested() {
                    return Ok(OpOutcome::Cancelled);
                }
                sevenz_fm_core::delete_from_archive(Path::new(archive), paths)?;
                return Ok(OpOutcome::Completed);
            }
            Op::RenameInArchive { archive, pairs } => {
                if control.cancel_requested() {
                    return Ok(OpOutcome::Cancelled);
                }
                sevenz_fm_core::rename_in_archive(Path::new(archive), pairs)?;
                return Ok(OpOutcome::Completed);
            }
        };
        for args in &arg_sets {
            if control.cancel_requested() {
                return Ok(OpOutcome::Cancelled);
            }
            let mut stream = sevenz_fm_core::sevenz_stream(args)?;
            loop {
                if control.cancel_requested() {
                    stream.cancel()?;
                    return Ok(OpOutcome::Cancelled);
                }
                match stream.try_recv() {
                    Some(sevenz_fm_core::StreamItem::Line(line)) => control.emit_line(line),
                    Some(sevenz_fm_core::StreamItem::Closed) => {
                        stream.finish()?;
                        break;
                    }
                    None => std::thread::sleep(Duration::from_millis(10)),
                }
            }
        }
        Ok(OpOutcome::Completed)
    })
}

fn fs_outcome(outcome: sevenz_fm_core::FileOpOutcome) -> OpOutcome {
    match outcome {
        sevenz_fm_core::FileOpOutcome::Completed => OpOutcome::Completed,
        sevenz_fm_core::FileOpOutcome::Cancelled => OpOutcome::Cancelled,
    }
}

fn real_fs_ops() -> FsOpsProvider {
    Arc::new(|op: FsOp, control: FsOpControl| match op {
        FsOp::Copy {
            sources,
            dest,
            move_mode,
        } => {
            let request = sevenz_fm_core::CopyRequest {
                sources: sources.iter().map(PathBuf::from).collect(),
                dest: PathBuf::from(dest),
                move_mode,
            };
            let outcome = sevenz_fm_core::copy_items(
                &request,
                &mut |line| control.progress(line),
                &mut |info| control.ask(info),
                &mut || control.cancel_requested(),
            )?;
            Ok(fs_outcome(outcome))
        }
        FsOp::Delete { paths } => {
            let paths: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
            let outcome = sevenz_fm_core::delete_items(
                &paths,
                &mut |line| control.progress(line),
                &mut || control.cancel_requested(),
            )?;
            Ok(fs_outcome(outcome))
        }
        FsOp::CreateFolder { path } => {
            sevenz_fm_core::create_folder(Path::new(&path))?;
            Ok(OpOutcome::Completed)
        }
        FsOp::CreateFile { path } => {
            sevenz_fm_core::create_file(Path::new(&path))?;
            Ok(OpOutcome::Completed)
        }
        FsOp::Rename { path, new_name } => {
            sevenz_fm_core::rename_item(Path::new(&path), &new_name)?;
            Ok(OpOutcome::Completed)
        }
        FsOp::Split {
            path,
            dest,
            volumes,
        } => {
            let outcome = sevenz_fm_core::split_file(
                Path::new(&path),
                Path::new(&dest),
                &volumes,
                &mut |line| control.progress(line),
                &mut || control.cancel_requested(),
            )?;
            Ok(fs_outcome(outcome))
        }
        FsOp::Combine { parts, dest } => {
            let parts: Vec<PathBuf> = parts.iter().map(PathBuf::from).collect();
            let outcome = sevenz_fm_core::combine_files(
                &parts,
                Path::new(&dest),
                &mut |line| control.progress(line),
                &mut || control.cancel_requested(),
            )?;
            Ok(fs_outcome(outcome))
        }
    })
}

fn notify(ctx: &Option<egui::Context>) {
    if let Some(ctx) = ctx {
        ctx.request_repaint();
    }
}

fn render_progress_body(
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
    egui::ScrollArea::vertical()
        .max_height(120.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for line in lines.iter().take(lines.len().saturating_sub(1)) {
                ui.monospace(line);
            }
        });
    if ui.button(Str::Cancel.text(locale)).clicked() {
        *cancel = true;
    }
}

fn localized_info_rows(locale: Locale, rows: Vec<(Str, InfoValue)>) -> Vec<(String, String)> {
    rows.into_iter()
        .map(|(key, value)| {
            let value = match value {
                InfoValue::Key(key) => key.text(locale).to_owned(),
                InfoValue::Text(text) => text,
            };
            (key.text(locale).to_owned(), value)
        })
        .collect()
}

fn aggregated_info_rows(locale: Locale, info: &CopyInfo) -> Vec<(String, String)> {
    let count = info.names.len().to_string();
    let mut rows = vec![
        (
            String::new(),
            Str::ObjectsSelected.fmt(locale, &[("{n}", &count)]),
        ),
        (
            Str::RowFolders.text(locale).to_owned(),
            info.folders.to_string(),
        ),
        (
            Str::RowFiles.text(locale).to_owned(),
            info.files.to_string(),
        ),
    ];
    if let Some(size) = info.size {
        rows.push((Str::RowSize.text(locale).to_owned(), size.to_string()));
    }
    rows.push((Str::RowPath.text(locale).to_owned(), info.path.clone()));
    rows
}

fn localized_error(locale: Locale, message: &str) -> String {
    let key = if message.starts_with("no files selected") {
        Some(Str::NoFilesSelected)
    } else if message.starts_with("password must not be empty") {
        Some(Str::PasswordEmpty)
    } else if message.starts_with("encrypting filenames requires a password") {
        Some(Str::EncryptNoPassword)
    } else {
        None
    };
    key.map(|key| key.text(locale).to_owned())
        .unwrap_or_else(|| message.to_owned())
}

fn copy_info_text(locale: Locale, info: &CopyInfo) -> String {
    let size_line = info
        .size
        .map(|size| {
            let value = size.to_string();
            format!("\n{}", Str::SizeWithValue.fmt(locale, &[("{n}", &value)]))
        })
        .unwrap_or_default();
    let names = info
        .names
        .iter()
        .map(|name| Str::CopyInfoItem.fmt(locale, &[("{name}", name)]))
        .collect::<Vec<_>>()
        .join("");
    let folders = Str::FoldersN.fmt(locale, &[("{n}", &info.folders.to_string())]);
    let files = Str::FilesN.fmt(locale, &[("{n}", &info.files.to_string())]);
    Str::CopyInfoLayout.fmt(
        locale,
        &[
            ("{folders}", &folders),
            ("{files}", &files),
            ("{size_line}", &size_line),
            ("{path}", &info.path),
            ("{names}", &names),
        ],
    )
}

const PROGRESS_LINES: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum OpKind {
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
    fn messages(self) -> (Str, Str) {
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

    fn done_status(self) -> Str {
        self.messages().0
    }

    fn reject_message(self) -> Str {
        self.messages().1
    }
}

#[derive(Clone, PartialEq, Eq)]
struct ExtractJob {
    archive: String,
    paths: Vec<String>,
    dest: String,
    password: Option<String>,
    path_mode: PathMode,
    eliminate_dup: bool,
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
enum PasswordRetry {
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
    fn archive(&self) -> &str {
        match self {
            Self::Open { path } => path,
            Self::Extract(job) => &job.archive,
            Self::Test { targets } => &targets[0].archive,
            Self::Mount { request, .. } => &request.logical,
        }
    }
}

enum Retry {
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
    retry: Option<PasswordRetry>,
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
    retry: Option<ExtractJob>,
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

fn offer_retry<T>(
    (open, message, retry): (&mut bool, &mut Option<String>, &mut Option<T>),
    text: &str,
    payload: T,
) {
    *open = true;
    *message = Some(text.to_owned());
    *retry = Some(payload);
}

fn take_retry<T>(
    (open, message, retry): (&mut bool, &mut Option<String>, &mut Option<T>),
) -> Option<T> {
    let payload = retry.take();
    *open = false;
    *message = None;
    payload
}

fn clear_retry<T>((open, message, retry): (&mut bool, &mut Option<String>, &mut Option<T>)) {
    *open = false;
    *message = None;
    *retry = None;
}

struct OpExtras {
    retry: Option<Retry>,
    remember: Option<(String, String)>,
    path_mode: PathMode,
}

struct RunningOp {
    kind: OpKind,
    description: String,
    lines: Vec<String>,
    result: Vec<String>,
    counts: ProgressCounts,
    worker: &'static str,
    rx: mpsc::Receiver<OpEvent>,
    cancel_tx: mpsc::Sender<()>,
    retry: Option<Retry>,
    remember: Option<(String, String)>,
}

impl RunningOp {
    fn request_cancel(&self) {
        let _ = self.cancel_tx.send(());
    }

    fn pump(&mut self) -> Option<io::Result<OpOutcome>> {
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

struct RunningFsOp {
    description: String,
    lines: Vec<String>,
    worker: &'static str,
    rx: mpsc::Receiver<FsOpEvent>,
    cancel_tx: mpsc::Sender<()>,
    answer_tx: mpsc::Sender<FileOverwrite>,
    done_status: String,
    create_path: Option<String>,
    error_caption: Option<Str>,
}

enum FsPump {
    Idle,
    Conflict(ConflictInfo),
    Finished(io::Result<OpOutcome>),
}

impl RunningFsOp {
    fn request_cancel(&self) {
        let _ = self.cancel_tx.send(());
    }

    fn answer(&self, choice: FileOverwrite) {
        let _ = self.answer_tx.send(choice);
    }

    fn pump(&mut self) -> FsPump {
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
            show_password: false,
            encrypt_filenames: false,
            solid: false,
            split: String::new(),
            compress_shared: false,
            delete_after: false,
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
        Self {
            open: false,
            archive: String::new(),
            paths: Vec::new(),
            items: Vec::new(),
            dest: String::new(),
            password: None,
            show_password: false,
            full_paths: true,
            eliminate_dup: true,
            overwrite: None,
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
    fn options(&self) -> BenchmarkOptions {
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
            compress_shared: self.compress_shared,
            delete_after: self.delete_after,
            parameters: (!self.parameters.is_empty()).then(|| self.parameters.clone()),
        }
    }

    fn summary(&self, locale: Locale) -> String {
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
    fn temp_base(&self, current: &str) -> Option<String> {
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
            show_dots: true,
            show_hidden: false,
            show_grid: true,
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

pub struct App {
    archive: Option<String>,
    pub entries: Vec<Entry>,
    pub error: Option<String>,
    pub selected: BTreeSet<String>,
    pub status: Option<String>,
    pub add: AddDialog,
    pub extract: ExtractDialog,
    pub password_prompt: PasswordPrompt,
    pub overwrite_prompt: OverwritePrompt,
    pub copy_prompt: CopyPrompt,
    pub split: SplitDialog,
    pub combine: CombineDialog,
    pub file_overwrite_prompt: FileOverwritePrompt,
    pub delete_prompt: DeletePrompt,
    pub info_dialog: InfoDialog,
    pub new_folder: NewFolderDialog,
    pub create_file: CreateFileDialog,
    pub rename: RenameDialog,
    pub selection_dialog: SelectionDialog,
    pub folder_history: Vec<String>,
    pub history_open: bool,
    pub favorites: Vec<String>,
    pub bookmarks: Vec<Option<String>>,
    pub address_focus: Option<usize>,
    pub about_open: bool,
    pub options: OptionsDialog,
    pub work_folder: WorkFolder,
    pub view_options: ViewOptions,
    pub messages: Vec<String>,
    pub messages_open: bool,
    pub benchmark: BenchmarkDialog,
    pub archive_edit: ArchiveEditDialog,
    pub engine_output: EngineOutput,
    pub dialog_pending: Option<DialogKind>,
    pub dialogs: DialogsProvider,
    pub lister: ListerProvider,
    pub fs_lister: FsListerProvider,
    pub flat_lister: FlatListerProvider,
    pub fs_ops: FsOpsProvider,
    pub help: HelpProvider,
    pub external_tool: ExternalToolProvider,
    pub clock: ClockProvider,
    pub mount: MountProvider,
    pub op_runner: OpRunnerProvider,
    dialog_rx: Option<mpsc::Receiver<(DialogKind, Option<Vec<PathBuf>>)>>,
    list_rx: Option<mpsc::Receiver<io::Result<Vec<Entry>>>>,
    info_rx: Option<mpsc::Receiver<io::Result<FileInfo>>>,
    ops: Option<BTreeMap<OpKind, RunningOp>>,
    fs_op: Option<RunningFsOp>,
    cancel_confirm: bool,
    dispatched: Option<Command>,
    ctx: Option<egui::Context>,
    pending_open: Option<String>,
    remembered_passwords: BTreeMap<String, String>,
    list_attempt: Option<(String, String)>,
    pub native_wayland_notice: bool,
    pub panels: [panel::Panel; 2],
    pub panel_count: usize,
    pub focused_panel: usize,
    pub icons: Icons,
    pub icons_rendered: Vec<&'static str>,
    pub theme: theme::ThemeId,
    pub theme_mode: theme::ThemeMode,
    theme_rendered: Option<(theme::ThemeId, theme::ThemeMode)>,
    locale: Locale,
    cjk_font_ready: bool,
    last_render_locale: Locale,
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
            status: None,
            add: AddDialog::default(),
            extract: ExtractDialog::default(),
            password_prompt: PasswordPrompt::default(),
            overwrite_prompt: OverwritePrompt::default(),
            copy_prompt: CopyPrompt::default(),
            split: SplitDialog::default(),
            combine: CombineDialog::default(),
            file_overwrite_prompt: FileOverwritePrompt::default(),
            delete_prompt: DeletePrompt::default(),
            info_dialog: InfoDialog::default(),
            new_folder: NewFolderDialog::default(),
            create_file: CreateFileDialog::default(),
            rename: RenameDialog::default(),
            selection_dialog: SelectionDialog::default(),
            folder_history: Vec::new(),
            history_open: false,
            favorites: Vec::new(),
            bookmarks: vec![None; 10],
            address_focus: None,
            about_open: false,
            options: OptionsDialog::default(),
            work_folder: WorkFolder::default(),
            view_options: ViewOptions::default(),
            messages: Vec::new(),
            messages_open: false,
            benchmark: BenchmarkDialog::default(),
            archive_edit: ArchiveEditDialog::default(),
            engine_output: EngineOutput::default(),
            dialog_pending: None,
            dialogs: real_dialogs(),
            lister: real_lister(),
            fs_lister: panel::real_fs_lister(),
            flat_lister: panel::real_flat_fs_lister(),
            fs_ops: real_fs_ops(),
            help: real_help(),
            external_tool: real_external_tool(),
            clock: real_clock(),
            mount: real_mount(),
            op_runner: real_op_runner(),
            dialog_rx: None,
            list_rx: None,
            info_rx: None,
            ops: None,
            fs_op: None,
            cancel_confirm: false,
            dispatched: None,
            ctx: None,
            pending_open: None,
            remembered_passwords: BTreeMap::new(),
            list_attempt: None,
            native_wayland_notice: false,
            panels: [panel::Panel::new(start.clone()), panel::Panel::new(start)],
            panel_count: 1,
            focused_panel: 0,
            icons: Icons::default(),
            icons_rendered: Vec::new(),
            locale: Locale::En,
            cjk_font_ready: false,
            theme: theme::ThemeId::default(),
            theme_mode: theme::ThemeMode::default(),
            theme_rendered: None,
            last_render_locale: Locale::En,
        }
    }

    pub fn new(archive: Option<String>) -> Self {
        let mut app = Self::empty();
        app.locale = Locale::from_env();
        app.native_wayland_notice = BackendDecision::from_env().native_wayland_notice;
        app.pending_open = archive;
        app
    }

    pub fn with_locale(archive: Option<String>, locale: Locale) -> Self {
        let mut app = Self::empty();
        app.locale = locale;
        app.pending_open = archive;
        app
    }

    pub fn with_locale_detection(
        lc_all: Option<&str>,
        lc_messages: Option<&str>,
        lang: Option<&str>,
    ) -> Self {
        let mut app = Self::empty();
        app.locale = Locale::from_values(lc_all, lc_messages, lang);
        app
    }

    pub fn from_entries(archive: Option<String>, entries: Vec<Entry>) -> Self {
        let mut app = Self::empty();
        app.archive = archive;
        app.entries = entries;
        app
    }

    pub fn locale(&self) -> Locale {
        self.locale
    }

    pub fn set_locale(&mut self, locale: Locale) {
        self.locale = locale;
    }

    pub fn set_backend_decision(&mut self, decision: BackendDecision) {
        self.native_wayland_notice = decision.native_wayland_notice;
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
            Command::RequestExtractFromPanel { panel } => self.request_extract_from_panel(panel),
            Command::SetPanelExtractDestination { path } => self.extract.dest = path,
            Command::SubmitPanelExtract => self.submit_panel_extract(),
            Command::CancelPanelExtract => {
                self.extract.open = false;
                self.error = None;
            }
            Command::RequestAdd => self.request_add(),
            Command::CancelAdd => {
                self.add.open = false;
                self.error = None;
            }
            Command::OpenAddDialog => self.add.open = true,
            Command::OpenAddDialogForPanel { panel } => self.open_add_dialog_for_panel(panel),
            Command::AddPanelToArchive { panel, format } => {
                self.add_panel_to_archive(panel, format)
            }
            Command::OpenAddDialogForDropped { paths } => self.open_add_dialog_for_dropped(paths),
            Command::RemoveFileFromAddDialog { index } => {
                if index < self.add.paths.len() {
                    self.add.paths.remove(index);
                }
            }
            Command::RequestDialog { kind } => self.request_dialog(kind),
            Command::SetAddArchivePath { path } => self.add.archive_path = path,
            Command::AddFilesToAddDialog { paths } => self.add.paths.extend(paths),
            Command::AddFolderToAddDialog { path } => self.add.paths.push(path),
            Command::RequestCancel => self.ask_cancel(),
            Command::ConfirmCancel => {
                self.cancel_confirm = false;
                self.cancel_running_ops();
            }
            Command::DismissCancel => self.cancel_confirm = false,
            Command::RequestTest => self.request_test(),
            Command::SubmitPassword => self.submit_password(),
            Command::CancelPassword => self.cancel_password(),
            Command::SubmitOverwrite { mode } => self.submit_overwrite(mode),
            Command::CancelOverwrite => self.cancel_overwrite(),
            Command::TogglePanels => {
                self.panel_count = if self.panel_count == 2 { 1 } else { 2 };
            }
            Command::FocusPanel { panel } => self.focused_panel = panel,
            Command::NavigatePanel { panel, path } => {
                self.focused_panel = panel;
                self.navigate_panel(panel, &path);
            }
            Command::OpenPanelEntry { panel, name } => {
                self.focused_panel = panel;
                self.open_panel_entry(panel, &name);
            }
            Command::SelectPanelRow {
                panel,
                name,
                ctrl,
                shift,
            } => {
                self.focused_panel = panel;
                self.panels[panel].select_row(&name, ctrl, shift, self.view_options.show_hidden);
            }
            Command::SelectAllPanel { panel } => {
                self.focused_panel = panel;
                self.panels[panel].select_all(self.view_options.show_hidden);
            }
            Command::InvertPanelSelection { panel } => {
                self.focused_panel = panel;
                self.panels[panel].invert_selection(self.view_options.show_hidden);
            }
            Command::DeselectAllPanel { panel } => {
                self.focused_panel = panel;
                let entries = self.panels[panel].entries.clone();
                sevenz_fm_core::select_by_mask(
                    &entries,
                    "*",
                    false,
                    &mut self.panels[panel].selection,
                );
            }
            Command::SortPanel { panel, key } => {
                self.focused_panel = panel;
                self.panels[panel].apply_sort(key);
            }
            Command::ToggleTreeFolder { panel, path } => {
                self.focused_panel = panel;
                if self.panels[panel].tree.toggle(&path) {
                    self.request_tree_children(panel, &path);
                }
            }
            Command::RequestCopy { panel } => self.request_copy(panel, false),
            Command::RequestMove { panel } => self.request_copy(panel, true),
            Command::SetCopyDestination { path } => self.copy_prompt.dest = path,
            Command::SubmitCopy => self.submit_copy(),
            Command::CancelCopy => {
                self.copy_prompt.open = false;
                self.error = None;
            }
            Command::SubmitFileOverwrite { choice } => self.submit_file_overwrite(choice),
            Command::RequestDelete { panel } => self.request_delete(panel),
            Command::ConfirmDelete => self.confirm_delete(),
            Command::CancelDelete => {
                self.delete_prompt = DeletePrompt::default();
                self.error = None;
                self.idle_status();
            }
            Command::ShowInfo { panel } => self.show_info(panel),
            Command::CloseInfo => self.info_dialog = InfoDialog::default(),
            Command::RequestSplit { panel } => self.request_split(panel),
            Command::SetSplitDestination { path } => self.split.destination = path,
            Command::SubmitSplit => self.submit_split(),
            Command::CancelSplit => {
                self.split.open = false;
                self.error = None;
            }
            Command::RequestCombine { panel } => self.request_combine(panel),
            Command::SetCombineDestination { path } => self.combine.destination = path,
            Command::SubmitCombine => self.submit_combine(),
            Command::CancelCombine => {
                self.combine.open = false;
                self.error = None;
            }
            Command::OpenNewFolder { panel } => self.request_new_folder(panel),
            Command::SubmitNewFolder => self.submit_new_folder(),
            Command::CancelNewFolder => {
                self.new_folder.open = false;
                self.error = None;
            }
            Command::OpenCreateFile { panel } => self.request_create_file(panel),
            Command::SubmitCreateFile => self.submit_create_file(),
            Command::CancelCreateFile => {
                self.create_file = CreateFileDialog::default();
                self.error = None;
            }
            Command::ShowHelp => {
                if let Err(error) = (self.help)() {
                    let message = error.to_string();
                    self.error =
                        Some(Str::ErrorPrefix.fmt(self.locale, &[("{error}", message.as_str())]));
                }
            }
            Command::SetLocale { locale } => self.set_locale(locale),
            Command::SetTheme { theme, mode } => {
                self.theme = theme;
                self.theme_mode = mode;
            }
            Command::RefreshPanels => self.refresh_panels(),
            Command::FocusAddressBar { panel } => {
                self.focused_panel = panel;
                self.address_focus = Some(panel);
                self.panels[panel].focus_address = true;
            }
            Command::SetBookmark { panel, index } => self.set_bookmark(panel, index),
            Command::OpenBookmark { panel, index } => self.open_bookmark(panel, index),
            Command::RemoveFolderHistory { path } => {
                self.folder_history.retain(|old| old != &path);
            }
            Command::ToggleFlatView { panel } => self.toggle_flat_view(panel),
            Command::SetViewMode { panel, mode } => {
                self.focused_panel = panel;
                self.panels[panel].view_mode = mode;
            }
            Command::ToggleColumn { panel, column } => {
                self.focused_panel = panel;
                self.panels[panel].columns.toggle(column);
            }
            Command::OpenFoldersHistory => self.history_open = true,
            Command::CloseFoldersHistory => self.history_open = false,
            Command::AddFavorite { panel } => self.add_favorite(panel),
            Command::ShowAbout => self.about_open = true,
            Command::CloseAbout => self.about_open = false,
            Command::OpenRename { panel } => self.request_rename(panel),
            Command::SubmitRename => self.submit_rename(),
            Command::CancelRename => self.rename = RenameDialog::default(),
            Command::OpenSelectionDialog { panel, select } => {
                self.request_selection_dialog(panel, select)
            }
            Command::SubmitSelection => self.submit_selection(),
            Command::CancelSelection => self.selection_dialog = SelectionDialog::default(),
            Command::SelectByType { panel, select } => self.select_by_type_panel(panel, select),
            Command::OpenOptions => self.options.open = true,
            Command::CloseOptions => self.options.open = false,
            Command::SelectOptionsPage { page } => self.options.page = page,
            Command::SetWorkFolderMode { mode } => {
                self.work_folder.mode = mode;
                if mode == WorkFolderMode::Specified && self.work_folder.path.is_empty() {
                    self.work_folder.path = self.panels[self.focused_panel].path.clone();
                }
            }
            Command::SetWorkFolderPath { path } => {
                self.work_folder.path = path;
                self.work_folder.mode = WorkFolderMode::Specified;
            }
            Command::SetEliminateDup { enabled } => self.options.eliminate_dup = enabled,
            Command::SetEditorViewer { path } => self.options.editor.viewer = path,
            Command::SetEditorEditor { path } => self.options.editor.editor = path,
            Command::SetEditorDiff { path } => self.options.editor.diff = path,
            Command::LaunchTool { kind, panel } => self.launch_tool(kind, panel),
            Command::SetViewOption { option, enabled } => match option {
                ViewOption::ShowDots => self.view_options.show_dots = enabled,
                ViewOption::ShowHidden => self.view_options.show_hidden = enabled,
                ViewOption::ShowGrid => self.view_options.show_grid = enabled,
                ViewOption::SingleClick => self.view_options.single_click = enabled,
                ViewOption::ShowArchiveToolbar => {
                    self.view_options.show_archive_toolbar = enabled;
                }
                ViewOption::ShowStandardToolbar => {
                    self.view_options.show_standard_toolbar = enabled;
                }
                ViewOption::LargeButtons => self.view_options.large_buttons = enabled,
                ViewOption::ShowButtonsText => self.view_options.show_buttons_text = enabled,
            },
            Command::SetTimeDisplay { level } => {
                self.view_options.time_display = level;
                self.error = None;
            }
            Command::ShowMessages => self.messages_open = true,
            Command::CloseMessages => self.messages_open = false,
            Command::MovePanelFocus {
                panel,
                delta,
                shift,
            } => {
                self.focused_panel = panel;
                let mut rows = self.panels[panel].rows(self.view_options.show_hidden);
                rows.insert(
                    0,
                    FsEntry {
                        name: sevenz_fm_core::PARENT_NAME.to_owned(),
                        is_dir: true,
                        size: None,
                        modified: None,
                        created: None,
                        folders: None,
                        files: None,
                        archive: None,
                    },
                );
                sevenz_fm_core::move_focus(&rows, delta, shift, &mut self.panels[panel].selection);
            }
            Command::ToggleFocusedPanelRow { panel } => {
                self.focused_panel = panel;
                let rows = self.panels[panel].rows(self.view_options.show_hidden);
                if let Some(name) = self.panels[panel].selection.focused_row.clone() {
                    self.panels[panel]
                        .selection
                        .select_row(&rows, &name, true, false);
                }
                sevenz_fm_core::move_focus(&rows, 1, false, &mut self.panels[panel].selection);
            }
            Command::NavigateOtherPanel { panel, path } => {
                self.navigate_panel(panel, &path);
            }
            Command::OpenBenchmark => {
                self.error = None;
                self.benchmark.open = true;
            }
            Command::SubmitBenchmark => self.submit_benchmark(),
            Command::CancelBenchmark => {
                self.benchmark.open = false;
                self.error = None;
            }
            Command::RequestHash { algorithm } => self.request_hash(algorithm),
            Command::RequestFormatInfo => self.request_format_info(),
            Command::RequestDeleteFromArchive { panel } => self.request_archive_edit(panel, false),
            Command::RequestRenameInArchive { panel } => self.request_archive_edit(panel, true),
            Command::SetArchiveEditEntry { value } => self.archive_edit.entry = value,
            Command::SetArchiveEditNewName { value } => self.archive_edit.new_name = value,
            Command::SubmitArchiveEdit => self.submit_archive_edit(),
            Command::CancelArchiveEdit => {
                self.archive_edit = ArchiveEditDialog::default();
                self.error = None;
            }
            Command::CloseEngineOutput => {
                self.engine_output.open = false;
                self.engine_output.lines.clear();
            }
        }
    }

    pub fn last_command(&self) -> Option<&Command> {
        self.dispatched.as_ref()
    }

    fn request_dialog(&mut self, kind: DialogKind) {
        if self.dialog_rx.is_some() {
            self.error = Some(Str::DialogAlready.text(self.locale).to_owned());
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
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        if self.navigate_within_archive(index, path) {
            self.error = None;
            return;
        }
        let current = self.panels[index].path.clone();
        if self.panels[index].archives.is_empty() && current != path {
            self.remember_folder(&current);
        }
        self.remember_folder(path);
        if let Some((archive, inner)) = sevenz_fm_core::split_archive_target(path) {
            self.mount_panel_archive(
                index,
                MountRequest {
                    source: archive.clone(),
                    logical: archive,
                    inner,
                    password: None,
                    nested: None,
                    temp_base: None,
                },
            );
            return;
        }
        self.error = None;
        self.begin_panel_listing(index, path);
    }

    fn navigate_within_archive(&mut self, index: usize, path: &str) -> bool {
        let mut matched = None;
        {
            let panel = &self.panels[index];
            for (depth, frame) in panel.archives.iter().enumerate().rev() {
                if path == frame.logical {
                    matched = Some((depth, String::new()));
                    break;
                }
                if let Some(rest) =
                    sevenz_fm_core::strip_archive_prefix(path, frame.logical.as_str())
                {
                    matched = Some((depth, rest.to_owned()));
                    break;
                }
            }
        }
        let Some((depth, inner)) = matched else {
            return false;
        };
        let panel = &mut self.panels[index];
        panel.archives.truncate(depth + 1);
        panel.set_archive_inner(inner);
        panel.listed_once = true;
        true
    }

    fn open_panel_entry(&mut self, index: usize, name: &str) {
        if !sevenz_fm_core::is_archive_candidate(name) {
            return;
        }
        let current = self.panels[index].archives.last().map(|frame| {
            (
                frame.source.clone(),
                frame.inner.clone(),
                frame.password.clone(),
            )
        });
        let request = if let Some((source, inner, password)) = current {
            let entry = if inner.is_empty() {
                name.to_owned()
            } else {
                format!("{inner}/{name}")
            };
            MountRequest {
                source: String::new(),
                logical: format!("{}/{name}", self.panels[index].path),
                inner: String::new(),
                password: None,
                nested: Some(NestedSource {
                    parent_source: source,
                    entry,
                    parent_password: password,
                }),
                temp_base: None,
            }
        } else {
            let path = sevenz_fm_core::child_path(&self.panels[index].path, name);
            MountRequest {
                source: path.clone(),
                logical: path,
                inner: String::new(),
                password: None,
                nested: None,
                temp_base: None,
            }
        };
        self.mount_panel_archive(index, request);
    }

    fn mount_panel_archive(&mut self, index: usize, mut request: MountRequest) {
        request.temp_base = self.work_folder.temp_base(&self.panels[index].path);
        if self.panels[index].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        self.error = None;
        let pending = sevenz_fm_core::virtual_display(&request.logical, &request.inner);
        {
            let panel = &mut self.panels[index];
            panel.pending_path = Some(pending);
            panel.selection.clear();
        }
        let (tx, rx) = mpsc::channel();
        self.panels[index].list_rx = Some(rx);
        let mount = self.mount.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let result = mount(request.clone());
            let _ = tx.send(panel::PanelListing::Mount {
                request: Box::new(request),
                result,
            });
            notify(&ctx);
        });
    }

    fn begin_panel_listing(&mut self, index: usize, path: &str) {
        let (tx, rx) = mpsc::channel();
        {
            let panel = &mut self.panels[index];
            panel.leave_archive();
            panel.path = path.to_owned();
            panel.address_input = path.to_owned();
            panel.selection.clear();
            panel.entries.clear();
            panel.list_rx = Some(rx);
        }
        let requests = self.panels[index].tree.reveal(path);
        let lister = if self.panels[index].flat {
            self.flat_lister.clone()
        } else {
            self.fs_lister.clone()
        };
        let ctx = self.ctx.clone();
        let listed = path.to_owned();
        std::thread::spawn(move || {
            let result = lister(listed);
            let _ = tx.send(panel::PanelListing::Real(result));
            notify(&ctx);
        });
        for path in requests {
            self.request_tree_children(index, &path);
        }
    }

    fn request_tree_children(&mut self, index: usize, path: &str) {
        let panel = &mut self.panels[index];
        if panel.tree.loaded.contains_key(path) || panel.tree.pending.contains(path) {
            return;
        }
        panel.tree.pending.insert(path.to_owned());
        let (tx, rx) = mpsc::channel();
        panel.tree_rx.push((path.to_owned(), rx));
        let lister = self.fs_lister.clone();
        let ctx = self.ctx.clone();
        let requested = path.to_owned();
        std::thread::spawn(move || {
            let result = lister(requested);
            let _ = tx.send(result);
            notify(&ctx);
        });
    }

    fn open_archive(&mut self, path: &str) {
        let password = self.password_for(path);
        self.open_archive_with_password(path, password);
    }

    fn open_archive_with_password(&mut self, path: &str, password: Option<String>) {
        if self.list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        self.selected.clear();
        self.entries.clear();
        self.archive = Some(path.to_owned());
        self.status = Some(Str::Listing.fmt(self.locale, &[("{path}", path)]));
        let (tx, rx) = mpsc::channel();
        self.list_rx = Some(rx);
        let lister = self.lister.clone();
        let ctx = self.ctx.clone();
        let path = path.to_owned();
        std::thread::spawn(move || {
            let result = lister(path, password);
            let _ = tx.send(result);
            notify(&ctx);
        });
    }

    fn reject_running(&mut self, kind: OpKind) -> bool {
        if self.ops.as_ref().is_some_and(|ops| ops.contains_key(&kind)) {
            self.error = Some(kind.reject_message().text(self.locale).to_owned());
            return true;
        }
        false
    }

    fn put_op(&mut self, running: RunningOp) {
        self.ops
            .get_or_insert_with(BTreeMap::new)
            .insert(running.kind, running);
    }

    fn ask_cancel(&mut self) {
        if self.ops.is_some() || self.fs_op.is_some() {
            self.cancel_confirm = true;
        }
    }

    fn cancel_running_ops(&mut self) {
        if let Some(ops) = &self.ops {
            for op in ops.values() {
                op.request_cancel();
            }
        }
        if let Some(op) = &self.fs_op {
            op.request_cancel();
        }
    }

    fn spawn_op(
        &mut self,
        kind: OpKind,
        op: Op,
        description: String,
        worker: &'static str,
        extras: OpExtras,
    ) -> RunningOp {
        let OpExtras {
            retry,
            remember,
            path_mode,
        } = extras;
        let (event_tx, event_rx) = mpsc::channel();
        let (cancel_tx, cancel_rx) = mpsc::channel();
        let runner = self.op_runner.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let control = OpControl {
                events: event_tx.clone(),
                cancel: cancel_rx,
                ctx: ctx.clone(),
                path_mode,
            };
            let result = runner(op, control);
            let _ = event_tx.send(OpEvent::Finished(result));
            notify(&ctx);
        });
        RunningOp {
            kind,
            description,
            lines: Vec::new(),
            result: Vec::new(),
            counts: ProgressCounts::default(),
            worker,
            rx: event_rx,
            cancel_tx,
            retry,
            remember,
        }
    }

    fn request_extract(&mut self, paths: Vec<String>) {
        if paths.is_empty() {
            self.error = Some(Str::NothingSelected.text(self.locale).to_owned());
            return;
        }
        if let Some(archive) = self.archive.clone() {
            let base = sevenz_fm_core::parent_path(&archive)
                .unwrap_or_else(|| self.panels[self.focused_panel].path.clone());
            let password = self.password_for(&archive);
            self.open_extract_dialog(archive, paths.clone(), paths, base, password);
            return;
        }
        self.open_extract_dialog_for_names(self.focused_panel, paths);
    }

    fn open_extract_dialog(
        &mut self,
        archive: String,
        paths: Vec<String>,
        items: Vec<String>,
        base: String,
        password: Option<String>,
    ) {
        let archive_name = Path::new(&archive)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| archive.clone());
        let dest = sevenz_fm_core::child_path(
            &base,
            &sevenz_fm_core::extract_destination_name(&archive_name),
        );
        self.error = None;
        self.extract = ExtractDialog {
            open: true,
            archive,
            paths,
            items,
            dest,
            password,
            eliminate_dup: self.options.eliminate_dup,
            ..ExtractDialog::default()
        };
    }

    fn start_extract_job(
        &mut self,
        job: ExtractJob,
        overwrite: Option<OverwriteMode>,
        remember_password: bool,
    ) {
        let count = job.paths.len().max(1);
        let status = Str::ExtractingN.fmt(self.locale, &[("{n}", &count.to_string())]);
        self.status = Some(status.clone());
        self.error = None;
        let retry = Retry::Extract(job.clone());
        let remember = if remember_password {
            job.password
                .clone()
                .map(|password| (job.archive.clone(), password))
        } else {
            None
        };
        let op = Op::Extract {
            archive: job.archive.clone(),
            paths: job.paths.clone(),
            dest: job.dest.clone(),
            password: job.password.clone(),
            overwrite,
            eliminate_dup: job.eliminate_dup,
        };
        let running = self.spawn_op(
            OpKind::Extract,
            op,
            status,
            Str::ExtractWorkerDied.text(self.locale),
            OpExtras {
                retry: Some(retry),
                remember,
                path_mode: job.path_mode,
            },
        );
        self.put_op(running);
    }

    fn request_add(&mut self) {
        if self.add.archive_path.is_empty() {
            self.error = Some(Str::ChooseArchivePath.text(self.locale).to_owned());
            return;
        }
        if self.add.password != self.add.password_repeat {
            self.error = Some(Str::PasswordsDoNotMatch.text(self.locale).to_owned());
            return;
        }
        let options = self.add.options();
        if let Err(error) = sevenz_fm_core::validate_add_options(&options) {
            self.error = Some(localized_error(self.locale, &error.to_string()));
            return;
        }
        if self.reject_running(OpKind::Add) {
            return;
        }
        self.add.password.clear();
        self.add.password_repeat.clear();
        let count = options.paths.len();
        let status = Str::AddingN.fmt(self.locale, &[("{n}", &count.to_string())]);
        self.status = Some(status.clone());
        self.error = None;
        self.add.open = false;
        let op = Op::Add(options);
        let running = self.spawn_op(
            OpKind::Add,
            op,
            status,
            Str::AddWorkerDied.text(self.locale),
            OpExtras {
                retry: None,
                remember: None,
                path_mode: PathMode::Full,
            },
        );
        self.put_op(running);
    }

    fn open_add_dialog_for_panel(&mut self, panel: usize) {
        self.focused_panel = panel;
        if !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::AddInsideArchive.text(self.locale).to_owned());
            return;
        }
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        let names = self.operated_names(panel);
        if names.is_empty() {
            self.error = Some(Str::NothingSelected.text(self.locale).to_owned());
            return;
        }
        let paths: Vec<String> = names
            .iter()
            .map(|name| sevenz_fm_core::child_path(&self.panels[panel].path, name))
            .collect();
        let archive_path = sevenz_fm_core::child_path(
            &self.panels[panel].path,
            &sevenz_fm_core::add_archive_name(&paths, "7z"),
        );
        self.prefill_add_dialog(paths, archive_path);
    }

    fn open_add_dialog_for_dropped(&mut self, paths: Vec<String>) {
        let Some(first) = paths.first() else {
            return;
        };
        let base = sevenz_fm_core::parent_path(first).unwrap_or_else(start_folder);
        let archive = sevenz_fm_core::add_archive_name(&paths, "7z");
        self.prefill_add_dialog(paths, sevenz_fm_core::child_path(&base, &archive));
    }

    fn prefill_add_dialog(&mut self, paths: Vec<String>, archive_path: String) {
        self.error = None;
        self.add.paths = paths;
        self.add.archive_path = archive_path;
        self.add.password.clear();
        self.add.password_repeat.clear();
        self.add.open = true;
    }

    fn add_panel_to_archive(&mut self, panel: usize, format: Format) {
        self.focused_panel = panel;
        if !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::AddInsideArchive.text(self.locale).to_owned());
            return;
        }
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        let names = self.operated_names(panel);
        if names.is_empty() {
            self.error = Some(Str::NothingSelected.text(self.locale).to_owned());
            return;
        }
        let paths: Vec<String> = names
            .iter()
            .map(|name| sevenz_fm_core::child_path(&self.panels[panel].path, name))
            .collect();
        let extension = match format {
            Format::SevenZ => "7z",
            Format::Zip => "zip",
        };
        let archive_path = sevenz_fm_core::child_path(
            &self.panels[panel].path,
            &sevenz_fm_core::add_archive_name(&paths, extension),
        );
        self.add = AddDialog {
            archive_path,
            paths,
            format,
            ..AddDialog::default()
        };
        self.request_add();
    }

    fn split_default_destination(&self, panel: usize) -> String {
        if self.panel_count > 1 {
            let other = 1 - panel;
            if self.panels[other].archives.is_empty() {
                return self.panels[other].path.clone();
            }
        }
        self.panels[panel].path.clone()
    }

    fn request_split(&mut self, panel: usize) {
        self.focused_panel = panel;
        if !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::SplitInsideArchive.text(self.locale).to_owned());
            return;
        }
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        let names = self.operated_names(panel);
        if names.len() != 1 {
            self.error = Some(Str::SelectOneFile.text(self.locale).to_owned());
            return;
        }
        let is_dir = self.panels[panel]
            .entries
            .iter()
            .any(|entry| entry.name == names[0] && entry.is_dir);
        if is_dir {
            self.error = Some(Str::SelectOneFile.text(self.locale).to_owned());
            return;
        }
        let source = sevenz_fm_core::child_path(&self.panels[panel].path, &names[0]);
        let destination = self.split_default_destination(panel);
        self.error = None;
        self.split = SplitDialog {
            open: true,
            panel,
            source,
            destination,
            volume: SplitDialog::default().volume,
        };
    }

    fn submit_split(&mut self) {
        let dialog = self.split.clone();
        if !dialog.open {
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        let Some(volumes) = sevenz_fm_core::parse_volume_sizes(&dialog.volume) else {
            self.error = Some(Str::IncorrectVolumeSize.text(self.locale).to_owned());
            return;
        };
        if volumes.is_empty() {
            self.error = Some(Str::IncorrectVolumeSize.text(self.locale).to_owned());
            return;
        }
        if dialog.destination.trim().is_empty() {
            self.error = Some(Str::ChooseDest.text(self.locale).to_owned());
            return;
        }
        if let Ok(metadata) = std::fs::metadata(&dialog.source)
            && sevenz_fm_core::split_volume_count(metadata.len(), &volumes).unwrap_or(0) <= 1
        {
            self.error = Some(Str::SplitVolumeTooBig.text(self.locale).to_owned());
            return;
        }
        self.error = None;
        self.split.open = false;
        let description = Str::Splitting.text(self.locale).to_owned();
        self.status = Some(description.clone());
        let op = FsOp::Split {
            path: dialog.source,
            dest: dialog.destination,
            volumes,
        };
        self.fs_op = Some(self.spawn_fs_op(
            op,
            description,
            Str::SplitDone.text(self.locale).to_owned(),
            Str::FileWorkerDied.text(self.locale),
        ));
    }

    fn combine_default_destination(&self, panel: usize, first: &str) -> String {
        if self.panel_count > 1 {
            let other = 1 - panel;
            if self.panels[other].archives.is_empty() {
                return self.panels[other].path.clone();
            }
        }
        sevenz_fm_core::parent_path(first).unwrap_or_else(|| self.panels[panel].path.clone())
    }

    fn request_combine(&mut self, panel: usize) {
        self.focused_panel = panel;
        if !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::CombineInsideArchive.text(self.locale).to_owned());
            return;
        }
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        let names = self.operated_names(panel);
        if names.is_empty() {
            self.error = Some(Str::NothingSelected.text(self.locale).to_owned());
            return;
        }
        let mut parts: Vec<String> = if names.len() == 1 {
            let selected = sevenz_fm_core::child_path(&self.panels[panel].path, &names[0]);
            match sevenz_fm_core::discover_split_volumes(Path::new(&selected)) {
                Ok(found) if found.len() > 1 => found
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect(),
                Ok(_) => {
                    self.error = Some(Str::CombineCantFindMoreThanOne.text(self.locale).to_owned());
                    return;
                }
                Err(_) => {
                    self.error = Some(Str::CombineCantDetect.text(self.locale).to_owned());
                    return;
                }
            }
        } else {
            names
                .iter()
                .map(|name| sevenz_fm_core::child_path(&self.panels[panel].path, name))
                .collect()
        };
        parts.sort();
        if parts.len() < 2 {
            self.error = Some(Str::CombineCantFindMoreThanOne.text(self.locale).to_owned());
            return;
        }
        let total: u64 = parts
            .iter()
            .filter_map(|part| std::fs::metadata(part).ok())
            .map(|metadata| metadata.len())
            .sum();
        let info = format!(
            "{}\n{}\n\n{}",
            Str::FilesN.fmt(self.locale, &[("{n}", &parts.len().to_string())]),
            Str::SizeWithValue.fmt(self.locale, &[("{n}", &format_size(total))]),
            sevenz_fm_core::parent_path(&parts[0]).unwrap_or_default()
        );
        let destination = self.combine_default_destination(panel, &parts[0]);
        self.error = None;
        self.combine = CombineDialog {
            open: true,
            panel,
            parts,
            destination,
            info,
        };
    }

    fn submit_combine(&mut self) {
        let dialog = self.combine.clone();
        if !dialog.open {
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        if dialog.destination.trim().is_empty() {
            self.error = Some(Str::ChooseDest.text(self.locale).to_owned());
            return;
        }
        if dialog.parts.len() < 2 {
            self.error = Some(Str::CombineCantFindMoreThanOne.text(self.locale).to_owned());
            return;
        }
        self.error = None;
        self.combine.open = false;
        let description = Str::Combining.text(self.locale).to_owned();
        self.status = Some(description.clone());
        let op = FsOp::Combine {
            parts: dialog.parts,
            dest: dialog.destination,
        };
        self.fs_op = Some(self.spawn_fs_op(
            op,
            description,
            Str::CombineDone.text(self.locale).to_owned(),
            Str::FileWorkerDied.text(self.locale),
        ));
    }

    fn request_extract_from_panel(&mut self, panel: usize) {
        let names = self.operated_names(panel);
        self.open_extract_dialog_for_names(panel, names);
    }

    fn open_extract_dialog_for_names(&mut self, panel: usize, names: Vec<String>) {
        self.focused_panel = panel;
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        if names.is_empty() {
            self.error = Some(Str::NothingSelected.text(self.locale).to_owned());
            return;
        }
        let target = if let Some(frame) = self.panels[panel].archives.last() {
            let inner = frame.inner.clone();
            let paths = names
                .iter()
                .map(|name| {
                    if inner.is_empty() {
                        name.clone()
                    } else {
                        format!("{inner}/{name}")
                    }
                })
                .collect();
            let source = frame.source.clone();
            let password = frame.password.clone();
            let base = sevenz_fm_core::parent_path(&source)
                .unwrap_or_else(|| self.panels[panel].path.clone());
            (source, paths, base, password)
        } else {
            let selected: Vec<&String> = names
                .iter()
                .filter(|name| sevenz_fm_core::is_archive_candidate(name))
                .collect();
            if selected.len() != 1 {
                self.error = Some(Str::SelectOneArchive.text(self.locale).to_owned());
                return;
            }
            let archive = sevenz_fm_core::child_path(&self.panels[panel].path, selected[0]);
            let base = self.panels[panel].path.clone();
            let password = self.password_for(&archive);
            (archive, Vec::new(), base, password)
        };
        let (archive, paths, base, password) = target;
        self.open_extract_dialog(archive, paths, names, base, password);
    }

    fn submit_panel_extract(&mut self) {
        let dialog = self.extract.clone();
        if dialog.archive.is_empty() {
            self.error = Some(Str::NoArchiveSelected.text(self.locale).to_owned());
            return;
        }
        if dialog.dest.trim().is_empty() {
            self.error = Some(Str::ChooseDest.text(self.locale).to_owned());
            return;
        }
        if self.reject_running(OpKind::Extract) {
            return;
        }
        self.error = None;
        self.extract.open = false;
        self.extract.password = None;
        self.start_extract_job(
            ExtractJob {
                archive: dialog.archive,
                paths: dialog.paths,
                dest: dialog.dest,
                password: dialog.password,
                path_mode: if dialog.full_paths {
                    PathMode::Full
                } else {
                    PathMode::NoPaths
                },
                eliminate_dup: dialog.eliminate_dup,
            },
            dialog.overwrite,
            false,
        );
    }

    fn launch_tool(&mut self, kind: ExternalTool, panel: usize) {
        let program = match kind {
            ExternalTool::Viewer => self.options.editor.viewer.clone(),
            ExternalTool::Editor => self.options.editor.editor.clone(),
            ExternalTool::Diff => self.options.editor.diff.clone(),
            ExternalTool::OpenOutside => sevenz_fm_core::open_outside_program().to_owned(),
        };
        if kind != ExternalTool::OpenOutside && program.trim().is_empty() {
            self.error = Some(Str::ExternalToolNotSet.text(self.locale).to_owned());
            return;
        }
        let names = self.operated_names(panel);
        if names.is_empty() {
            self.error = Some(Str::SelectFiles.text(self.locale).to_owned());
            return;
        }
        if !self.panels[panel].archives.is_empty() {
            return;
        }
        let paths: Vec<String> = names
            .iter()
            .map(|name| sevenz_fm_core::child_path(&self.panels[panel].path, name))
            .collect();
        let tool = self.external_tool.clone();
        if let Err(error) = tool(program, paths) {
            self.error = Some(localized_error(self.locale, &error.to_string()));
        }
    }

    fn test_targets(&self, panel: usize) -> Vec<TestTarget> {
        let panel = &self.panels[panel];
        if let Some(frame) = panel.archives.last() {
            let paths = panel
                .selection
                .operated_names()
                .into_iter()
                .map(|name| sevenz_fm_core::archive_member_path(&frame.inner, &name))
                .collect();
            return vec![TestTarget {
                archive: frame.source.clone(),
                paths,
            }];
        }
        panel
            .selection
            .operated_names()
            .into_iter()
            .filter(|name| is_archive_candidate(name))
            .map(|name| TestTarget {
                archive: child_path(&panel.path, &name),
                paths: Vec::new(),
            })
            .collect()
    }

    fn request_test(&mut self) {
        if self.reject_running(OpKind::Test) {
            return;
        }
        let mut targets = self.test_targets(self.focused_panel);
        if targets.is_empty()
            && let Some(archive) = self.archive.clone()
        {
            targets.push(TestTarget {
                archive,
                paths: Vec::new(),
            });
        }
        if targets.is_empty() {
            self.error = Some(Str::SelectFiles.text(self.locale).to_owned());
            self.idle_status();
            return;
        }
        let password = self.password_for(&targets[0].archive);
        self.start_test(targets, password, false);
    }

    fn start_test(
        &mut self,
        targets: Vec<TestTarget>,
        password: Option<String>,
        remember_password: bool,
    ) {
        let status = if targets.len() == 1 {
            Str::Testing.fmt(self.locale, &[("{archive}", &targets[0].archive)])
        } else {
            Str::TestingArchives.fmt(self.locale, &[("{n}", &targets.len().to_string())])
        };
        self.status = Some(status.clone());
        self.error = None;
        let retry = Retry::Password(PasswordRetry::Test {
            targets: targets.clone(),
        });
        let remember = if remember_password {
            password
                .clone()
                .map(|password| (targets[0].archive.clone(), password))
        } else {
            None
        };
        let op = Op::Test { targets, password };
        let running = self.spawn_op(
            OpKind::Test,
            op,
            status,
            Str::TestWorkerDied.text(self.locale),
            OpExtras {
                retry: Some(retry),
                remember,
                path_mode: PathMode::Full,
            },
        );
        self.put_op(running);
    }

    fn operated_names(&self, panel: usize) -> Vec<String> {
        self.panels[panel].selection.operated_names()
    }

    fn submit_benchmark(&mut self) {
        if self.reject_running(OpKind::Benchmark) {
            return;
        }
        let options = self.benchmark.options();
        let status = Str::Benchmarking.text(self.locale).to_owned();
        self.status = Some(status.clone());
        self.error = None;
        self.benchmark.open = false;
        let running = self.spawn_op(
            OpKind::Benchmark,
            Op::Benchmark(options),
            status,
            Str::EngineWorkerDied.text(self.locale),
            OpExtras {
                retry: None,
                remember: None,
                path_mode: PathMode::Full,
            },
        );
        self.put_op(running);
    }

    fn request_hash(&mut self, algorithm: HashAlgorithm) {
        if self.reject_running(OpKind::Hash) {
            return;
        }
        let Some(paths) = self.hash_paths(self.focused_panel) else {
            return;
        };
        let count = paths.len();
        let status = Str::Hashing.fmt(self.locale, &[("{n}", &count.to_string())]);
        self.status = Some(status.clone());
        self.error = None;
        let op = Op::Hash(HashOptions { algorithm, paths });
        let running = self.spawn_op(
            OpKind::Hash,
            op,
            status.clone(),
            Str::EngineWorkerDied.text(self.locale),
            OpExtras {
                retry: None,
                remember: None,
                path_mode: PathMode::Full,
            },
        );
        self.put_op(running);
    }

    fn hash_paths(&mut self, panel: usize) -> Option<Vec<String>> {
        if !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::HashInsideArchive.text(self.locale).to_owned());
            self.idle_status();
            return None;
        }
        let names = self.operated_names(panel);
        if !names.is_empty() {
            let base = self.panels[panel].path.clone();
            return Some(names.iter().map(|name| child_path(&base, name)).collect());
        }
        if let Some(archive) = self.archive.clone() {
            return Some(vec![archive]);
        }
        self.error = Some(Str::SelectFiles.text(self.locale).to_owned());
        self.idle_status();
        None
    }

    fn request_format_info(&mut self) {
        if self.reject_running(OpKind::FormatInfo) {
            return;
        }
        let status = Str::ReadingFormats.text(self.locale).to_owned();
        self.status = Some(status.clone());
        self.error = None;
        let running = self.spawn_op(
            OpKind::FormatInfo,
            Op::FormatInfo,
            status,
            Str::EngineWorkerDied.text(self.locale),
            OpExtras {
                retry: None,
                remember: None,
                path_mode: PathMode::Full,
            },
        );
        self.put_op(running);
    }

    fn request_archive_edit(&mut self, panel: usize, rename: bool) {
        self.focused_panel = panel;
        let kind = if rename {
            OpKind::RenameInArchive
        } else {
            OpKind::DeleteFromArchive
        };
        if self.reject_running(kind) {
            return;
        }
        let target = if let Some(frame) = self.panels[panel].archives.last() {
            let inner = frame.inner.clone();
            let paths = self
                .operated_names(panel)
                .into_iter()
                .map(|name| sevenz_fm_core::archive_member_path(&inner, &name))
                .collect();
            (frame.source.clone(), paths)
        } else if let Some(archive) = self.archive.clone() {
            (archive, self.selected.iter().cloned().collect())
        } else {
            let names = self.operated_names(panel);
            if names.len() != 1 {
                self.error = Some(if names.is_empty() {
                    Str::SelectFiles.text(self.locale).to_owned()
                } else {
                    Str::SelectOneArchive.text(self.locale).to_owned()
                });
                return;
            }
            (child_path(&self.panels[panel].path, &names[0]), Vec::new())
        };
        if target.1.is_empty() && !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::SelectFiles.text(self.locale).to_owned());
            return;
        }
        self.error = None;
        self.archive_edit = ArchiveEditDialog {
            open: true,
            rename,
            archive: target.0,
            paths: target.1,
            entry: self.archive_edit.entry.clone(),
            new_name: String::new(),
        };
        self.archive_edit.entry = self.archive_edit.paths.join(", ");
    }

    fn submit_archive_edit(&mut self) {
        let dialog = self.archive_edit.clone();
        if dialog.archive.is_empty() {
            self.error = Some(Str::NoArchiveSelected.text(self.locale).to_owned());
            return;
        }
        let paths: Vec<String> = dialog
            .entry
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect();
        if paths.is_empty() {
            self.error = Some(Str::EnterEntryName.text(self.locale).to_owned());
            return;
        }
        let kind = if dialog.rename {
            OpKind::RenameInArchive
        } else {
            OpKind::DeleteFromArchive
        };
        if self.reject_running(kind) {
            return;
        }
        let op = if dialog.rename {
            if paths.len() != 1 || dialog.new_name.trim().is_empty() {
                self.error = Some(Str::RenameEmptyName.text(self.locale).to_owned());
                return;
            }
            Op::RenameInArchive {
                archive: dialog.archive,
                pairs: vec![(paths[0].clone(), dialog.new_name.trim().to_owned())],
            }
        } else {
            Op::DeleteFromArchive {
                archive: dialog.archive,
                paths,
            }
        };
        let count = dialog.paths.len().max(1);
        let status = if dialog.rename {
            Str::RenamingInArchive.fmt(self.locale, &[("{n}", &count.to_string())])
        } else {
            Str::DeletingFromArchive.fmt(self.locale, &[("{n}", &count.to_string())])
        };
        self.status = Some(status.clone());
        self.error = None;
        self.archive_edit.open = false;
        let running = self.spawn_op(
            kind,
            op,
            status,
            Str::EngineWorkerDied.text(self.locale),
            OpExtras {
                retry: None,
                remember: None,
                path_mode: PathMode::Full,
            },
        );
        self.put_op(running);
    }

    fn request_copy(&mut self, panel: usize, move_mode: bool) {
        self.focused_panel = panel;
        if !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::CopyInsideArchive.text(self.locale).to_owned());
            return;
        }
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        let sources = self.operated_names(panel);
        if sources.is_empty() {
            self.error = Some(Str::NothingSelected.text(self.locale).to_owned());
            return;
        }
        let dest_panel = if self.panel_count == 1 {
            panel
        } else {
            1 - panel
        };
        if !self.panels[dest_panel].archives.is_empty() {
            self.error = Some(Str::CopyIntoArchive.text(self.locale).to_owned());
            return;
        }
        let dest = self.panels[dest_panel].path.clone();
        let info = copy_info_text(self.locale, &self.copy_info(panel, &sources));
        self.error = None;
        self.copy_prompt = CopyPrompt {
            open: true,
            move_mode,
            panel,
            sources,
            dest,
            info,
        };
    }

    fn copy_info(&self, panel: usize, sources: &[String]) -> CopyInfo {
        let panel = &self.panels[panel];
        sevenz_fm_core::copy_info(&panel.entries, &panel.path, sources)
    }

    fn submit_copy(&mut self) {
        let prompt = self.copy_prompt.clone();
        if prompt.dest.trim().is_empty() {
            self.error = Some(Str::ChooseDest.text(self.locale).to_owned());
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        let panel = &self.panels[prompt.panel];
        let sources: Vec<String> = prompt
            .sources
            .iter()
            .filter(|name| *name != sevenz_fm_core::PARENT_NAME)
            .map(|name| sevenz_fm_core::child_path(&panel.path, name))
            .collect();
        if sources.is_empty() {
            self.error = Some(Str::NothingSelected.text(self.locale).to_owned());
            return;
        }
        self.error = None;
        self.copy_prompt.open = false;
        let count = sources.len();
        let description = if prompt.move_mode {
            Str::MovingN.fmt(self.locale, &[("{n}", &count.to_string())])
        } else {
            Str::CopyingN.fmt(self.locale, &[("{n}", &count.to_string())])
        };
        let done_status = if prompt.move_mode {
            Str::Moved
        } else {
            Str::Copied
        };
        self.status = Some(description.clone());
        let op = FsOp::Copy {
            sources,
            dest: prompt.dest,
            move_mode: prompt.move_mode,
        };
        self.fs_op = Some(self.spawn_fs_op(
            op,
            description,
            done_status.text(self.locale).to_owned(),
            Str::FileWorkerDied.text(self.locale),
        ));
    }

    fn submit_file_overwrite(&mut self, choice: FileOverwrite) {
        if let Some(op) = &self.fs_op {
            op.answer(choice);
        }
        self.file_overwrite_prompt = FileOverwritePrompt::default();
    }

    fn request_delete(&mut self, panel: usize) {
        self.focused_panel = panel;
        if !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::DeleteInsideArchive.text(self.locale).to_owned());
            return;
        }
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        let names = self.operated_names(panel);
        if names.is_empty() {
            self.error = Some(Str::NothingSelected.text(self.locale).to_owned());
            return;
        }
        let paths: Vec<String> = names
            .iter()
            .map(|name| sevenz_fm_core::child_path(&self.panels[panel].path, name))
            .collect();
        let entries = &self.panels[panel].entries;
        let is_dir = |name: &String| {
            entries
                .iter()
                .any(|entry| &entry.name == name && entry.is_dir)
        };
        let (title, message) = if names.len() == 1 {
            let name = &names[0];
            if is_dir(name) {
                (
                    Str::ConfirmFolderDelete,
                    Str::DeleteFolderQuestion.fmt(self.locale, &[("{name}", name)]),
                )
            } else {
                (
                    Str::ConfirmFileDelete,
                    Str::DeleteFileQuestion.fmt(self.locale, &[("{name}", name)]),
                )
            }
        } else {
            (
                Str::ConfirmMultipleDelete,
                Str::DeleteMultipleQuestion.fmt(self.locale, &[("{n}", &names.len().to_string())]),
            )
        };
        self.error = None;
        self.delete_prompt = DeletePrompt {
            open: true,
            panel,
            paths,
            title: title.text(self.locale).to_owned(),
            message,
        };
    }

    fn confirm_delete(&mut self) {
        let prompt = std::mem::take(&mut self.delete_prompt);
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        self.error = None;
        let count = prompt.paths.len();
        let description = Str::DeletingN.fmt(self.locale, &[("{n}", &count.to_string())]);
        self.status = Some(description.clone());
        let op = FsOp::Delete {
            paths: prompt.paths,
        };
        self.fs_op = Some(self.spawn_fs_op(
            op,
            description,
            Str::Deleted.text(self.locale).to_owned(),
            Str::FileWorkerDied.text(self.locale),
        ));
    }

    fn info_target(&self, panel: usize) -> Option<String> {
        self.panels[panel].selection.info_target()
    }

    fn show_info(&mut self, panel: usize) {
        self.focused_panel = panel;
        if self.panels[panel].selection.selected.len() > 1 {
            let names: Vec<String> = self.panels[panel]
                .selection
                .selected
                .iter()
                .cloned()
                .collect();
            let info = if let Some(frame) = self.panels[panel].archives.last() {
                let entries: Vec<_> = names
                    .iter()
                    .filter_map(|name| {
                        frame
                            .entries
                            .iter()
                            .find(|entry| &entry.path == name)
                            .map(sevenz_fm_core::archive_entry_to_fs)
                    })
                    .collect();
                sevenz_fm_core::copy_info(&entries, &self.panels[panel].path, &names)
            } else {
                sevenz_fm_core::copy_info(
                    &self.panels[panel].entries,
                    &self.panels[panel].path,
                    &names,
                )
            };
            self.info_dialog = InfoDialog {
                open: true,
                title: Str::Properties.text(self.locale).to_owned(),
                rows: aggregated_info_rows(self.locale, &info),
            };
            return;
        }
        let Some(name) = self.info_target(panel) else {
            self.error = Some(Str::SelectOneItem.text(self.locale).to_owned());
            return;
        };
        if let Some(frame) = self.panels[panel].archives.last() {
            let entry_path = if frame.inner.is_empty() {
                name.clone()
            } else {
                format!("{}/{}", frame.inner, name)
            };
            let entry = frame.entries.iter().find(|entry| entry.path == entry_path);
            let full_path = sevenz_fm_core::child_path(&self.panels[panel].path, &name);
            let rows = match entry {
                Some(entry) => sevenz_fm_core::archive_info_rows(&full_path, &name, entry),
                None => vec![
                    (Str::RowName, InfoValue::Text(name.clone())),
                    (Str::RowPath, InfoValue::Text(full_path)),
                ],
            };
            self.error = None;
            self.info_dialog = InfoDialog {
                open: true,
                title: Str::Properties.text(self.locale).to_owned(),
                rows: localized_info_rows(self.locale, rows),
            };
            return;
        }
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        if self.info_rx.is_some() {
            self.error = Some(Str::PropertiesAlready.text(self.locale).to_owned());
            return;
        }
        self.error = None;
        let path = sevenz_fm_core::child_path(&self.panels[panel].path, &name);
        let (tx, rx) = mpsc::channel();
        self.info_rx = Some(rx);
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let result = sevenz_fm_core::file_info(Path::new(&path));
            let _ = tx.send(result);
            notify(&ctx);
        });
    }

    fn request_new_folder(&mut self, panel: usize) {
        self.focused_panel = panel;
        if !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::CreateFolderInsideArchive.text(self.locale).to_owned());
            return;
        }
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        self.error = None;
        self.new_folder = NewFolderDialog {
            open: true,
            panel,
            name: Str::NewFolder.text(self.locale).to_owned(),
        };
    }

    fn submit_new_folder(&mut self) {
        let name = self.new_folder.name.trim().to_owned();
        if let Err(error) = sevenz_fm_core::validate_folder_name(&name) {
            self.error = Some(error.text(self.locale).to_owned());
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        let path = sevenz_fm_core::child_path(&self.panels[self.new_folder.panel].path, &name);
        self.new_folder.open = false;
        self.error = None;
        self.status = Some(Str::CreatingFolder.text(self.locale).to_owned());
        let op = FsOp::CreateFolder { path };
        self.fs_op = Some(self.spawn_fs_op(
            op,
            Str::CreatingFolder.text(self.locale).to_owned(),
            Str::CreatedFolderStatus.text(self.locale).to_owned(),
            Str::FileWorkerDied.text(self.locale),
        ));
    }

    fn request_create_file(&mut self, panel: usize) {
        self.focused_panel = panel;
        if !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::CreateFileInsideArchive.text(self.locale).to_owned());
            return;
        }
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        self.error = None;
        self.create_file = CreateFileDialog {
            open: true,
            panel,
            name: Str::NewFile.text(self.locale).to_owned(),
        };
    }

    fn submit_create_file(&mut self) {
        let name = self.create_file.name.trim().to_owned();
        if let Err(error) = sevenz_fm_core::validate_folder_name(&name) {
            self.error = Some(error.text(self.locale).to_owned());
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        let path = sevenz_fm_core::child_path(&self.panels[self.create_file.panel].path, &name);
        self.create_file.open = false;
        self.error = None;
        self.status = Some(Str::CreatingFile.text(self.locale).to_owned());
        let op = FsOp::CreateFile { path };
        self.fs_op = Some(self.spawn_fs_op(
            op,
            Str::CreatingFile.text(self.locale).to_owned(),
            Str::CreatedFileStatus.text(self.locale).to_owned(),
            Str::FileWorkerDied.text(self.locale),
        ));
    }

    fn spawn_fs_op(
        &mut self,
        op: FsOp,
        description: String,
        done_status: String,
        worker: &'static str,
    ) -> RunningFsOp {
        let (event_tx, event_rx) = mpsc::channel();
        let (cancel_tx, cancel_rx) = mpsc::channel();
        let (answer_tx, answer_rx) = mpsc::channel();
        let create_path = match &op {
            FsOp::CreateFolder { path } => Some(path.clone()),
            _ => None,
        };
        let error_caption = match &op {
            FsOp::CreateFile { .. } => Some(Str::ErrorCreatingFile),
            FsOp::Rename { .. } => Some(Str::ErrorRenaming),
            _ => None,
        };
        let ops = self.fs_ops.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let control = FsOpControl {
                events: event_tx.clone(),
                answers: answer_rx,
                cancel: cancel_rx,
                ctx: ctx.clone(),
            };
            let result = ops(op, control);
            let _ = event_tx.send(FsOpEvent::Finished(result));
            notify(&ctx);
        });
        RunningFsOp {
            description,
            lines: Vec::new(),
            worker,
            rx: event_rx,
            cancel_tx,
            answer_tx,
            done_status,
            create_path,
            error_caption,
        }
    }

    fn refresh_panels(&mut self) {
        for index in 0..self.panel_count {
            let panel = &self.panels[index];
            if panel.list_rx.is_none() && panel.archives.is_empty() {
                let path = panel.path.clone();
                self.begin_panel_listing(index, &path);
            }
        }
    }

    fn remember_folder(&mut self, path: &str) {
        if self.panels[self.focused_panel].path == path
            && self.folder_history.first().map(String::as_str) == Some(path)
        {
            return;
        }
        self.folder_history.retain(|old| old != path);
        self.folder_history.insert(0, path.to_owned());
        self.folder_history.truncate(16);
    }

    fn toggle_flat_view(&mut self, panel: usize) {
        self.focused_panel = panel;
        if !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::CreateFolderInsideArchive.text(self.locale).to_owned());
            return;
        }
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        self.panels[panel].flat = !self.panels[panel].flat;
        let path = self.panels[panel].path.clone();
        self.error = None;
        self.begin_panel_listing(panel, &path);
    }

    fn add_favorite(&mut self, panel: usize) {
        self.focused_panel = panel;
        let path = self.panels[panel].path.clone();
        self.favorites.retain(|old| old != &path);
        self.favorites.insert(0, path);
        self.favorites.truncate(16);
        self.error = None;
        self.status = Some(Str::FavoriteAdded.text(self.locale).to_owned());
    }

    fn set_bookmark(&mut self, panel: usize, index: usize) {
        self.focused_panel = panel;
        if index < self.bookmarks.len() {
            self.bookmarks[index] = Some(self.panels[panel].path.clone());
            self.error = None;
        }
    }

    fn open_bookmark(&mut self, panel: usize, index: usize) {
        self.focused_panel = panel;
        let Some(path) = self.bookmarks.get(index).and_then(Option::as_deref) else {
            return;
        };
        let path = path.to_owned();
        self.navigate_panel(panel, &path);
    }

    fn request_rename(&mut self, panel: usize) {
        self.focused_panel = panel;
        if !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::RenameInsideArchive.text(self.locale).to_owned());
            return;
        }
        let Some(name) = self.panels[panel].selection.info_target() else {
            self.error = Some(Str::SelectOneItem.text(self.locale).to_owned());
            return;
        };
        self.error = None;
        self.rename = RenameDialog {
            open: true,
            panel,
            name: name.clone(),
            input: name,
        };
    }

    fn submit_rename(&mut self) {
        let prompt = std::mem::take(&mut self.rename);
        let name = prompt.input.trim().to_owned();
        if name.is_empty() {
            self.error = Some(Str::RenameEmptyName.text(self.locale).to_owned());
            return;
        }
        if let Err(error) = sevenz_fm_core::validate_folder_name(&name) {
            self.error = Some(match error {
                Str::EnterFolderName => Str::RenameEmptyName.text(self.locale).to_owned(),
                _ => Str::RenameInvalidName.text(self.locale).to_owned(),
            });
            return;
        }
        let original = self.panels[prompt.panel].selection.info_target();
        let Some(name_before) = original else {
            self.error = Some(Str::SelectOneItem.text(self.locale).to_owned());
            return;
        };
        let path = sevenz_fm_core::child_path(&self.panels[prompt.panel].path, &name_before);
        let destination = sevenz_fm_core::child_path(&self.panels[prompt.panel].path, &name);
        if name != name_before && Path::new(&destination).exists() {
            self.error = Some(Str::RenameTargetExists.text(self.locale).to_owned());
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        self.error = None;
        self.status = Some(Str::RenamedStatus.text(self.locale).to_owned());
        self.fs_op = Some(self.spawn_fs_op(
            FsOp::Rename {
                path,
                new_name: name,
            },
            Str::RenamedStatus.text(self.locale).to_owned(),
            Str::RenamedStatus.text(self.locale).to_owned(),
            Str::FileWorkerDied.text(self.locale),
        ));
    }

    fn request_selection_dialog(&mut self, panel: usize, select: bool) {
        self.focused_panel = panel;
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        self.error = None;
        self.selection_dialog = SelectionDialog {
            open: true,
            panel,
            select,
            mask: "*".to_owned(),
        };
    }

    fn submit_selection(&mut self) {
        let prompt = std::mem::take(&mut self.selection_dialog);
        let entries = self.panels[prompt.panel].entries.clone();
        let selection = &mut self.panels[prompt.panel].selection;
        sevenz_fm_core::select_by_mask(&entries, &prompt.mask, prompt.select, selection);
        self.error = None;
    }

    fn select_by_type_panel(&mut self, panel: usize, select: bool) {
        self.focused_panel = panel;
        let entries = self.panels[panel].entries.clone();
        let Some(focused) = self.panels[panel].selection.focused_row.clone() else {
            self.error = Some(Str::NothingSelected.text(self.locale).to_owned());
            return;
        };
        sevenz_fm_core::select_by_type(
            &entries,
            &focused,
            select,
            &mut self.panels[panel].selection,
        );
        self.error = None;
    }

    fn drain_fs_op(&mut self) {
        let Some(op) = self.fs_op.as_mut() else {
            return;
        };
        match op.pump() {
            FsPump::Idle => {}
            FsPump::Conflict(question) => {
                self.file_overwrite_prompt = FileOverwritePrompt {
                    open: true,
                    question: Some(question),
                };
            }
            FsPump::Finished(result) => {
                let Some(op) = self.fs_op.take() else {
                    return;
                };
                self.file_overwrite_prompt = FileOverwritePrompt::default();
                match result {
                    Ok(OpOutcome::Completed) => {
                        self.status = Some(op.done_status);
                        self.error = None;
                        self.refresh_panels();
                    }
                    Ok(OpOutcome::Cancelled) => {
                        self.status = Some(Str::Cancelled.text(self.locale).to_owned());
                        self.error = None;
                        self.refresh_panels();
                    }
                    Err(error) => {
                        self.status = None;
                        let detail = match &op.create_path {
                            Some(path) => format!(
                                "{}\n{}",
                                Str::CannotCreateFolder.fmt(self.locale, &[("{path}", path)]),
                                error
                            ),
                            None => error.to_string(),
                        };
                        self.error = Some(match op.error_caption {
                            Some(caption) => {
                                format!("{}\n{detail}", caption.text(self.locale))
                            }
                            None => detail,
                        });
                    }
                }
            }
        }
    }

    fn drain_info(&mut self) {
        let Some(rx) = &self.info_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(info)) => {
                self.info_rx = None;
                self.error = None;
                self.info_dialog = InfoDialog {
                    open: true,
                    title: Str::Properties.text(self.locale).to_owned(),
                    rows: localized_info_rows(self.locale, sevenz_fm_core::file_info_rows(&info)),
                };
            }
            Ok(Err(error)) => {
                self.info_rx = None;
                self.error = Some(error.to_string());
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.info_rx = None;
                self.error = Some(Str::PropertiesWorkerDied.text(self.locale).to_owned());
            }
        }
    }

    fn password_for(&self, archive: &str) -> Option<String> {
        self.remembered_passwords.get(archive).cloned()
    }

    fn remember_password(&mut self, attempt: Option<(String, String)>) {
        if let Some((archive, password)) = attempt {
            self.remembered_passwords.insert(archive, password);
        }
    }

    fn forget_password(&mut self, archive: &str) {
        if self
            .list_attempt
            .as_ref()
            .is_some_and(|(attempt, _)| attempt == archive)
        {
            self.list_attempt = None;
        }
        self.remembered_passwords.remove(archive);
    }

    fn offer_password_prompt(&mut self, message: &str, retry: Option<PasswordRetry>) -> bool {
        let Some(retry) = retry else {
            return false;
        };
        if !sevenz_fm_core::is_password_error(message) {
            return false;
        }
        self.forget_password(retry.archive());
        self.password_prompt.archive = retry.archive().to_owned();
        self.password_prompt.password.clear();
        self.password_prompt.show_password = false;
        offer_retry(
            (
                &mut self.password_prompt.open,
                &mut self.password_prompt.message,
                &mut self.password_prompt.retry,
            ),
            message,
            retry,
        );
        true
    }

    fn submit_password(&mut self) {
        let password = std::mem::take(&mut self.password_prompt.password);
        if password.is_empty() {
            self.password_prompt.message =
                Some(Str::EnterPasswordError.text(self.locale).to_owned());
            return;
        }
        if self.password_prompt.retry.is_none() {
            return;
        }
        let Some(retry) = take_retry((
            &mut self.password_prompt.open,
            &mut self.password_prompt.message,
            &mut self.password_prompt.retry,
        )) else {
            return;
        };
        self.error = None;
        match retry {
            PasswordRetry::Open { path } => {
                self.list_attempt = Some((path.clone(), password.clone()));
                self.open_archive_with_password(&path, Some(password));
            }
            PasswordRetry::Extract(mut job) => {
                job.password = Some(password);
                self.start_extract_job(job, None, true);
            }
            PasswordRetry::Test { targets } => self.start_test(targets, Some(password), true),
            PasswordRetry::Mount { panel, mut request } => {
                request.password = Some(password);
                self.mount_panel_archive(panel, *request);
            }
        }
    }

    fn cancel_password(&mut self) {
        clear_retry((
            &mut self.password_prompt.open,
            &mut self.password_prompt.message,
            &mut self.password_prompt.retry,
        ));
        self.password_prompt.archive.clear();
        self.password_prompt.password.clear();
        self.password_prompt.show_password = false;
        self.error = None;
        self.idle_status();
    }

    fn offer_overwrite_prompt(&mut self, message: &str, retry: Option<ExtractJob>) -> bool {
        let Some(retry) = retry else {
            return false;
        };
        if !sevenz_fm_core::is_overwrite_error(message) {
            return false;
        }
        self.overwrite_prompt.archive = retry.archive.clone();
        offer_retry(
            (
                &mut self.overwrite_prompt.open,
                &mut self.overwrite_prompt.message,
                &mut self.overwrite_prompt.retry,
            ),
            message,
            retry,
        );
        true
    }

    fn submit_overwrite(&mut self, mode: OverwriteMode) {
        if self.overwrite_prompt.retry.is_none() {
            return;
        }
        let Some(job) = take_retry((
            &mut self.overwrite_prompt.open,
            &mut self.overwrite_prompt.message,
            &mut self.overwrite_prompt.retry,
        )) else {
            return;
        };
        self.error = None;
        self.start_extract_job(job, Some(mode), false);
    }

    fn cancel_overwrite(&mut self) {
        clear_retry((
            &mut self.overwrite_prompt.open,
            &mut self.overwrite_prompt.message,
            &mut self.overwrite_prompt.retry,
        ));
        self.overwrite_prompt.archive.clear();
        self.error = None;
        self.idle_status();
    }

    fn add_dropped_files(&mut self, ctx: &egui::Context) {
        let paths: Vec<String> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().display().to_string())
                .collect()
        });
        if !paths.is_empty() {
            self.dispatch(Command::OpenAddDialogForDropped { paths });
        }
    }

    fn ops_running(&self) -> bool {
        self.ops.as_ref().is_some_and(|ops| !ops.is_empty())
    }

    fn idle_status(&mut self) {
        if self.dialog_rx.is_none()
            && self.list_rx.is_none()
            && self.info_rx.is_none()
            && !self.ops_running()
            && self.fs_op.is_none()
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
                    DialogKind::PanelExtractDestination => Command::SetPanelExtractDestination {
                        path: picked[0].clone(),
                    },
                    DialogKind::AddArchivePath => Command::SetAddArchivePath {
                        path: picked[0].clone(),
                    },
                    DialogKind::AddFiles => Command::AddFilesToAddDialog { paths: picked },
                    DialogKind::AddFolder => Command::AddFolderToAddDialog {
                        path: picked[0].clone(),
                    },
                    DialogKind::CopyDestination => Command::SetCopyDestination {
                        path: picked[0].clone(),
                    },
                    DialogKind::SplitDestination => Command::SetSplitDestination {
                        path: picked[0].clone(),
                    },
                    DialogKind::CombineDestination => Command::SetCombineDestination {
                        path: picked[0].clone(),
                    },
                    DialogKind::OptionsWorkFolder => Command::SetWorkFolderPath {
                        path: picked[0].clone(),
                    },
                    DialogKind::EditorViewer => Command::SetEditorViewer {
                        path: picked[0].clone(),
                    },
                    DialogKind::EditorEditor => Command::SetEditorEditor {
                        path: picked[0].clone(),
                    },
                    DialogKind::EditorDiff => Command::SetEditorDiff {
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
                self.error = Some(Str::DialogWorkerDied.text(self.locale).to_owned());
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
                let attempt = self.list_attempt.take();
                self.remember_password(attempt);
                self.idle_status();
            }
            Ok(Err(e)) => {
                self.list_rx = None;
                self.entries.clear();
                self.list_attempt = None;
                let message = e.to_string();
                if let Some(archive) = self.archive.clone() {
                    self.offer_password_prompt(
                        &message,
                        Some(PasswordRetry::Open { path: archive }),
                    );
                }
                self.error = Some(message);
                self.idle_status();
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.list_rx = None;
                self.entries.clear();
                self.error = Some(Str::ListingWorkerDied.text(self.locale).to_owned());
                self.idle_status();
            }
        }
    }

    fn drain_panel_listings(&mut self) {
        for index in 0..2 {
            let Some(rx) = &self.panels[index].list_rx else {
                continue;
            };
            let outcome = match rx.try_recv() {
                Ok(outcome) => Some(outcome),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => Some(panel::PanelListing::Real(Err(
                    io::Error::other(Str::PanelListingWorkerDied.text(self.locale)),
                ))),
            };
            let Some(outcome) = outcome else {
                continue;
            };
            match outcome {
                panel::PanelListing::Real(result) => {
                    let panel = &mut self.panels[index];
                    panel.list_rx = None;
                    panel.pending_path = None;
                    panel.listed_once = true;
                    match result {
                        Ok(entries) => {
                            panel.entries = entries;
                        }
                        Err(e) => {
                            panel.entries.clear();
                            self.error = Some(e.to_string());
                        }
                    }
                }
                panel::PanelListing::Mount { request, result } => {
                    let request = *request;
                    match result {
                        Ok(mount) => {
                            let panel = &mut self.panels[index];
                            panel.list_rx = None;
                            if request.nested.is_none() {
                                panel.archives.clear();
                            }
                            panel.archives.push(panel::ArchiveFrame {
                                logical: request.logical,
                                source: mount.source,
                                inner: request.inner,
                                entries: mount.entries,
                                password: request.password,
                                temp: mount.temp_dir.map(panel::TempDir),
                            });
                            panel.apply_archive_frame();
                            panel.listed_once = true;
                            self.error = None;
                        }
                        Err(e) => {
                            {
                                let panel = &mut self.panels[index];
                                panel.list_rx = None;
                                panel.pending_path = None;
                            }
                            let message = e.to_string();
                            self.offer_password_prompt(
                                &message,
                                Some(PasswordRetry::Mount {
                                    panel: index,
                                    request: Box::new(request),
                                }),
                            );
                            self.error = Some(message);
                        }
                    }
                }
            }
        }
    }

    fn drain_panel_tree_listings(&mut self) {
        for index in 0..2 {
            let mut finished = Vec::new();
            {
                let panel = &mut self.panels[index];
                let mut cursor = 0;
                while cursor < panel.tree_rx.len() {
                    let outcome = match panel.tree_rx[cursor].1.try_recv() {
                        Ok(result) => Some(result),
                        Err(mpsc::TryRecvError::Empty) => {
                            cursor += 1;
                            None
                        }
                        Err(mpsc::TryRecvError::Disconnected) => {
                            Some(Err(io::Error::other(Str::TreeWorkerDied.text(self.locale))))
                        }
                    };
                    if let Some(result) = outcome {
                        let (path, _) = panel.tree_rx.swap_remove(cursor);
                        finished.push((path, result));
                    }
                }
            }
            for (path, result) in finished {
                match result {
                    Ok(entries) => {
                        let children = entries
                            .into_iter()
                            .filter(|entry| entry.is_dir)
                            .map(|entry| sevenz_fm_core::child_path(&path, &entry.name))
                            .collect();
                        self.panels[index].tree.apply_children(&path, children);
                    }
                    Err(e) => {
                        self.panels[index].tree.fail(&path);
                        self.error = Some(e.to_string());
                    }
                }
            }
        }
    }

    fn address_focus_key_command(&self, ctx: &egui::Context) -> Option<Command> {
        if ctx.input(|i| {
            (i.key_pressed(egui::Key::F1) || i.key_pressed(egui::Key::F2))
                && i.modifiers.alt
                && !i.modifiers.ctrl
                && !i.modifiers.shift
        }) {
            let panel = ctx.input(|i| if i.key_pressed(egui::Key::F1) { 0 } else { 1 });
            Some(Command::FocusAddressBar {
                panel: if self.panel_count == 1 {
                    self.focused_panel
                } else {
                    panel
                },
            })
        } else {
            None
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
        } else if ctx.input(|i| {
            i.key_pressed(egui::Key::F1)
                && !i.modifiers.ctrl
                && !i.modifiers.alt
                && !i.modifiers.shift
        }) {
            Some(Command::ShowHelp)
        } else if ctx.input(|i| {
            i.key_pressed(egui::Key::Tab)
                && !i.modifiers.ctrl
                && !i.modifiers.alt
                && !i.modifiers.shift
        }) {
            if self.panel_count == 2 {
                Some(Command::FocusPanel {
                    panel: 1 - self.focused_panel,
                })
            } else {
                None
            }
        } else if ctx.input(|i| {
            i.key_pressed(egui::Key::H)
                && i.modifiers.ctrl
                && !i.modifiers.alt
                && !i.modifiers.shift
        }) {
            Some(Command::SetViewOption {
                option: ViewOption::ShowHidden,
                enabled: !self.view_options.show_hidden,
            })
        } else if self.archive.is_some() {
            None
        } else {
            let index = self.focused_panel;
            let panel = &self.panels[index];
            let digits = [
                egui::Key::Num0,
                egui::Key::Num1,
                egui::Key::Num2,
                egui::Key::Num3,
                egui::Key::Num4,
                egui::Key::Num5,
                egui::Key::Num6,
                egui::Key::Num7,
                egui::Key::Num8,
                egui::Key::Num9,
            ];
            if let Some((slot, set)) = ctx.input(|i| {
                digits
                    .iter()
                    .position(|key| i.key_pressed(*key))
                    .map(|slot| (slot, i.modifiers.shift))
            }) && ctx.input(|i| i.modifiers.alt && !i.modifiers.ctrl)
            {
                Some(if set {
                    Command::SetBookmark {
                        panel: index,
                        index: slot,
                    }
                } else {
                    Command::OpenBookmark {
                        panel: index,
                        index: slot,
                    }
                })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::Enter)
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                panel.selection.focused_row.as_deref().and_then(|name| {
                    if name == sevenz_fm_core::PARENT_NAME {
                        sevenz_fm_core::parent_path(&panel.path)
                            .map(|path| Command::NavigatePanel { panel: index, path })
                    } else {
                        match panel.entries.iter().find(|e| e.name == name) {
                            Some(entry) if entry.is_dir => Some(Command::NavigatePanel {
                                panel: index,
                                path: sevenz_fm_core::child_path(&panel.path, name),
                            }),
                            Some(_) if sevenz_fm_core::is_archive_candidate(name) => {
                                Some(Command::OpenPanelEntry {
                                    panel: index,
                                    name: name.to_owned(),
                                })
                            }
                            _ => None,
                        }
                    }
                })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::PageDown)
                    && i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                panel.selection.focused_row.as_deref().and_then(|name| {
                    sevenz_fm_core::is_archive_candidate(name).then(|| Command::OpenPanelEntry {
                        panel: index,
                        name: name.to_owned(),
                    })
                })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::Enter)
                    && i.modifiers.shift
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
            }) {
                panel.selection.focused_row.as_deref().and_then(|name| {
                    panel
                        .entries
                        .iter()
                        .find(|entry| entry.name == name && !entry.is_dir)
                        .map(|_| Command::LaunchTool {
                            kind: ExternalTool::OpenOutside,
                            panel: index,
                        })
                })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::Backspace)
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                sevenz_fm_core::parent_path(&panel.path)
                    .map(|path| Command::NavigatePanel { panel: index, path })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::A)
                    && i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::SelectAllPanel { panel: index })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::F3)
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::LaunchTool {
                    kind: ExternalTool::Viewer,
                    panel: index,
                })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::F4)
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::LaunchTool {
                    kind: ExternalTool::Editor,
                    panel: index,
                })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::F5)
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::RequestCopy { panel: index })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::F6)
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::RequestMove { panel: index })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::F7)
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::OpenNewFolder { panel: index })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::Delete) && !i.modifiers.ctrl && !i.modifiers.alt
            }) {
                Some(Command::RequestDelete { panel: index })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::N)
                    && i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::OpenCreateFile { panel: index })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::Insert)
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::ToggleFocusedPanelRow { panel: index })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::Enter)
                    && i.modifiers.alt
                    && !i.modifiers.ctrl
                    && !i.modifiers.shift
            }) {
                Some(Command::ShowInfo { panel: index })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::F2)
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::OpenRename { panel: index })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::F12)
                    && i.modifiers.alt
                    && !i.modifiers.ctrl
                    && !i.modifiers.shift
            }) {
                Some(Command::OpenFoldersHistory)
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::R)
                    && i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::RefreshPanels)
            } else if let Some((alt, shift)) = ctx.input(|i| {
                if (i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Minus))
                    && !i.modifiers.ctrl
                    && !(i.modifiers.alt && i.modifiers.shift)
                {
                    Some((i.modifiers.alt, i.modifiers.shift))
                } else {
                    None
                }
            }) {
                let select = ctx.input(|i| i.key_pressed(egui::Key::Plus));
                Some(if alt {
                    Command::SelectByType {
                        panel: index,
                        select,
                    }
                } else if shift {
                    if select {
                        Command::SelectAllPanel { panel: index }
                    } else {
                        Command::DeselectAllPanel { panel: index }
                    }
                } else {
                    Command::OpenSelectionDialog {
                        panel: index,
                        select,
                    }
                })
            } else if let Some((delta, shift)) = ctx.input(|i| {
                if (i.key_pressed(egui::Key::ArrowUp) || i.key_pressed(egui::Key::ArrowDown))
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                {
                    Some((
                        if i.key_pressed(egui::Key::ArrowDown) {
                            1
                        } else {
                            -1
                        },
                        i.modifiers.shift,
                    ))
                } else {
                    None
                }
            }) {
                Some(Command::MovePanelFocus {
                    panel: index,
                    delta,
                    shift,
                })
            } else if ctx.input(|i| {
                (i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowRight))
                    && i.modifiers.alt
                    && !i.modifiers.ctrl
                    && !i.modifiers.shift
            }) && self.panel_count == 2
            {
                panel
                    .selection
                    .focused_row
                    .as_deref()
                    .and_then(|name| {
                        if name == sevenz_fm_core::PARENT_NAME {
                            sevenz_fm_core::parent_path(&panel.path)
                        } else if panel
                            .entries
                            .iter()
                            .find(|entry| entry.name == name)
                            .is_some_and(|entry| entry.is_dir)
                        {
                            Some(sevenz_fm_core::child_path(&panel.path, name))
                        } else {
                            None
                        }
                    })
                    .map(|path| Command::NavigateOtherPanel {
                        panel: 1 - index,
                        path,
                    })
            } else if let Some(delta) = ctx.input(|i| {
                if (i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowRight))
                    && i.modifiers.shift
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                {
                    Some(if i.key_pressed(egui::Key::ArrowRight) {
                        1
                    } else {
                        -1
                    })
                } else {
                    None
                }
            }) {
                Some(Command::MovePanelFocus {
                    panel: index,
                    delta,
                    shift: true,
                })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::PageDown)
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::MovePanelFocus {
                    panel: index,
                    delta: 10,
                    shift: false,
                })
            } else {
                None
            }
        }
    }

    fn finish_op(
        &mut self,
        kind: OpKind,
        result: io::Result<OpOutcome>,
        retry: Option<Retry>,
        remember: Option<(String, String)>,
        lines: Vec<String>,
    ) {
        match result {
            Ok(OpOutcome::Completed) => {
                self.remember_password(remember);
                self.status = Some(kind.done_status().text(self.locale).to_owned());
                if matches!(kind, OpKind::Hash | OpKind::Benchmark | OpKind::FormatInfo) {
                    self.engine_output = EngineOutput {
                        open: true,
                        title: if kind == OpKind::Hash {
                            Str::ChecksumInformation.text(self.locale).to_owned()
                        } else if kind == OpKind::Benchmark {
                            Str::MenuBenchmark.text(self.locale).to_owned()
                        } else {
                            Str::MenuFormatInfo.text(self.locale).to_owned()
                        },
                        lines,
                        checksum: kind == OpKind::Hash,
                    };
                }
            }
            Ok(OpOutcome::Cancelled) => {
                self.status = Some(Str::Cancelled.text(self.locale).to_owned());
                self.error = None;
            }
            Err(e) => {
                let message = e.to_string();
                match retry {
                    Some(Retry::Password(retry)) => {
                        self.offer_password_prompt(&message, Some(retry));
                    }
                    Some(Retry::Extract(job)) => {
                        let password_retry = PasswordRetry::Extract(job.clone());
                        if !self.offer_password_prompt(&message, Some(password_retry)) {
                            self.offer_overwrite_prompt(&message, Some(job));
                        }
                    }
                    None => {}
                }
                self.error = Some(message);
                self.idle_status();
            }
        }
    }

    fn drain_op(&mut self) {
        let Some(ops) = self.ops.as_mut() else {
            return;
        };
        let mut finished = Vec::new();
        for (kind, op) in ops.iter_mut() {
            if let Some(result) = op.pump() {
                finished.push((
                    *kind,
                    result,
                    op.retry.take(),
                    op.remember.take(),
                    std::mem::take(&mut op.result),
                ));
            }
        }
        for (kind, result, retry, remember, lines) in finished {
            if let Some(ops) = &mut self.ops {
                ops.remove(&kind);
            }
            self.finish_op(kind, result, retry, remember, lines);
        }
    }

    fn render_progress(&mut self, ctx: &egui::Context, locale: Locale) {
        let mut cancel = false;
        if let Some(ops) = &self.ops {
            for (kind, op) in ops {
                let id = format!("progress-{kind:?}");
                let title = match kind {
                    OpKind::Test => Str::ProgressTesting.text(locale),
                    OpKind::Hash => Str::ChecksumCalculating.text(locale),
                    _ => Str::Progress.text(locale),
                };
                let description = op.description.clone();
                let lines = op.lines.clone();
                let counts = op.counts;
                egui::Window::new(title)
                    .id(egui::Id::unique(id))
                    .resizable(true)
                    .collapsible(false)
                    .show(ctx, |ui| {
                        render_progress_body(ui, &description, &lines, counts, locale, &mut cancel);
                    });
            }
        }
        if let Some(op) = &self.fs_op {
            let description = op.description.clone();
            let lines = op.lines.clone();
            egui::Window::new(Str::Progress.text(locale))
                .id(egui::Id::unique("progress-file"))
                .resizable(true)
                .collapsible(false)
                .show(ctx, |ui| {
                    render_progress_body(
                        ui,
                        &description,
                        &lines,
                        ProgressCounts::default(),
                        locale,
                        &mut cancel,
                    );
                });
        }
        if cancel {
            self.dispatch(Command::RequestCancel);
        }
        if self.cancel_confirm && (self.ops.is_some() || self.fs_op.is_some()) {
            let mut confirm = false;
            let mut dismiss = false;
            ui_kit::prompt_window(ctx, Str::ProgressAskCancel.text(locale), false, |ui| {
                match ui_kit::choice_row(ui, &[Str::Yes.text(locale), Str::No.text(locale)]) {
                    Some(0) => confirm = true,
                    Some(_) => dismiss = true,
                    None => {}
                }
            });
            if confirm {
                self.dispatch(Command::ConfirmCancel);
            } else if dismiss {
                self.dispatch(Command::DismissCancel);
            }
        }
    }

    fn render_password_prompt(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.password_prompt.open {
            return;
        }
        let mut submit = false;
        let mut cancel = false;
        let message = self.password_prompt.message.clone();
        ui_kit::prompt_window(ctx, Str::EnterPasswordWindow.text(locale), false, |ui| {
            if let Some(message) = &message {
                ui.colored_label(egui::Color32::RED, message);
            }
            ui.horizontal(|ui| {
                ui.strong(Str::EnterPasswordLabel.text(locale));
                ui.add(
                    egui::TextEdit::singleline(&mut self.password_prompt.password)
                        .password(!self.password_prompt.show_password)
                        .hint_text(Str::PasswordHint.text(locale)),
                );
                ui.checkbox(
                    &mut self.password_prompt.show_password,
                    Str::ShowPassword.text(locale),
                );
            });
            match ui_kit::choice_row(ui, &[Str::Ok.text(locale), Str::Cancel.text(locale)]) {
                Some(0) => submit = true,
                Some(_) => cancel = true,
                None => {}
            }
        });
        if submit {
            self.dispatch(Command::SubmitPassword);
        }
        if cancel {
            self.dispatch(Command::CancelPassword);
        }
    }

    fn render_overwrite_prompt(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.overwrite_prompt.open {
            return;
        }
        let mut submit = None;
        let mut cancel = false;
        let message = self.overwrite_prompt.message.clone();
        ui_kit::prompt_window(ctx, Str::ConfirmFileReplace.text(locale), false, |ui| {
            ui.strong(Str::DestinationContains.text(locale));
            ui.label(Str::ReplaceQuestionWithThis.text(locale));
            if let Some(message) = &message {
                ui.colored_label(egui::Color32::RED, message);
            }
            ui.weak(Str::ExtractionScope.text(locale));
            match ui_kit::choice_row(
                ui,
                &[
                    Str::Yes.text(locale),
                    Str::YesToAll.text(locale),
                    Str::AutoRename.text(locale),
                ],
            ) {
                Some(0 | 1) => submit = Some(OverwriteMode::Overwrite),
                Some(_) => submit = Some(OverwriteMode::RenameNew),
                None => {}
            }
            match ui_kit::choice_row(
                ui,
                &[
                    Str::No.text(locale),
                    Str::NoToAll.text(locale),
                    Str::Cancel.text(locale),
                ],
            ) {
                Some(0 | 1) => submit = Some(OverwriteMode::Skip),
                Some(_) => cancel = true,
                None => {}
            }
        });
        if let Some(mode) = submit {
            self.dispatch(Command::SubmitOverwrite { mode });
        }
        if cancel {
            self.dispatch(Command::CancelOverwrite);
        }
    }

    fn render_copy_prompt(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.copy_prompt.open {
            return;
        }
        let mut submit = false;
        let mut cancel = false;
        let mut browse = false;
        let title = if self.copy_prompt.move_mode {
            Str::MoveTitle.text(locale)
        } else {
            Str::CopyTitle.text(locale)
        };
        let static_text = if self.copy_prompt.move_mode {
            Str::MoveTo.text(locale)
        } else {
            Str::CopyTo.text(locale)
        };
        ui_kit::prompt_window(ctx, title, true, |ui| {
            if ui_kit::dialog_field_row(
                ui,
                &mut self.copy_prompt.dest,
                static_text,
                Str::DestinationFolder.text(locale),
                Some("..."),
            ) {
                browse = true;
            }
            ui.add_space(4.0);
            ui.monospace(&self.copy_prompt.info);
            match ui_kit::choice_row(ui, &[Str::Ok.text(locale), Str::Cancel.text(locale)]) {
                Some(0) => submit = true,
                Some(_) => cancel = true,
                None => {}
            }
        });
        if browse {
            self.dispatch(Command::RequestDialog {
                kind: DialogKind::CopyDestination,
            });
        }
        if submit {
            self.dispatch(Command::SubmitCopy);
        }
        if cancel {
            self.dispatch(Command::CancelCopy);
        }
    }

    fn render_file_overwrite_prompt(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.file_overwrite_prompt.open {
            return;
        }
        let question = self.file_overwrite_prompt.question.clone();
        let mut choice = None;
        ui_kit::prompt_window(ctx, Str::ConfirmFileReplace.text(locale), false, |ui| {
            ui.strong(Str::DestinationContains.text(locale));
            ui.label(Str::ReplaceQuestion.text(locale));
            if let Some(question) = &question {
                ui.monospace(&question.destination);
                let mut details = String::new();
                if let Some(size) = question.existing_size {
                    details.push_str(&Str::Bytes.fmt(locale, &[("{n}", &size.to_string())]));
                }
                if let Some(modified) = question.existing_modified {
                    if !details.is_empty() {
                        details.push_str(", ");
                    }
                    details.push_str(&sevenz_fm_core::format_modified(modified));
                }
                if !details.is_empty() {
                    ui.weak(details);
                }
            }
            ui.label(Str::WithThisOne.text(locale));
            if let Some(question) = &question {
                ui.monospace(&question.source);
                if let Some(size) = question.new_size {
                    ui.weak(Str::Bytes.fmt(locale, &[("{n}", &size.to_string())]));
                }
            }
            match ui_kit::choice_row(
                ui,
                &[
                    Str::Yes.text(locale),
                    Str::YesToAll.text(locale),
                    Str::AutoRename.text(locale),
                ],
            ) {
                Some(0) => choice = Some(FileOverwrite::Yes),
                Some(1) => choice = Some(FileOverwrite::YesToAll),
                Some(_) => choice = Some(FileOverwrite::AutoRename),
                None => {}
            }
            match ui_kit::choice_row(
                ui,
                &[
                    Str::No.text(locale),
                    Str::NoToAll.text(locale),
                    Str::Cancel.text(locale),
                ],
            ) {
                Some(0) => choice = Some(FileOverwrite::No),
                Some(1) => choice = Some(FileOverwrite::NoToAll),
                Some(_) => choice = Some(FileOverwrite::Cancel),
                None => {}
            }
        });
        if let Some(choice) = choice {
            self.dispatch(Command::SubmitFileOverwrite { choice });
        }
    }

    fn render_delete_prompt(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.delete_prompt.open {
            return;
        }
        let mut confirm = false;
        let mut cancel = false;
        let title = self.delete_prompt.title.clone();
        let message = self.delete_prompt.message.clone();
        ui_kit::prompt_window(ctx, title, false, |ui| {
            ui.label(message);
            match ui_kit::choice_row(
                ui,
                &[
                    Str::Yes.text(locale),
                    Str::No.text(locale),
                    Str::Cancel.text(locale),
                ],
            ) {
                Some(0) => confirm = true,
                Some(_) => cancel = true,
                None => {}
            }
        });
        if confirm {
            self.dispatch(Command::ConfirmDelete);
        } else if cancel {
            self.dispatch(Command::CancelDelete);
        }
    }

    fn render_new_folder_dialog(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.new_folder.open {
            return;
        }
        let mut submit = false;
        let mut cancel = false;
        ui_kit::prompt_window(ctx, Str::CreateFolder.text(locale), true, |ui| {
            ui_kit::dialog_field_row(
                ui,
                &mut self.new_folder.name,
                Str::FolderName.text(locale),
                Str::FolderNameHint.text(locale),
                None,
            );
            match ui_kit::choice_row(ui, &[Str::Ok.text(locale), Str::Cancel.text(locale)]) {
                Some(0) => submit = true,
                Some(_) => cancel = true,
                None => {}
            }
        });
        if submit {
            self.dispatch(Command::SubmitNewFolder);
        }
        if cancel {
            self.dispatch(Command::CancelNewFolder);
        }
    }

    fn render_split_dialog(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.split.open {
            return;
        }
        let mut submit = false;
        let mut cancel = false;
        let mut browse = false;
        let name = Path::new(&self.split.source)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let title = format!("{} {name}", Str::SplitTitle.text(locale));
        ui_kit::prompt_window(ctx, &title, true, |ui| {
            if ui_kit::dialog_field_row(
                ui,
                &mut self.split.destination,
                Str::SplitToLabel.text(locale),
                Str::DestinationFolder.text(locale),
                Some("..."),
            ) {
                browse = true;
            }
            ui_kit::dialog_field_row(
                ui,
                &mut self.split.volume,
                Str::SplitVolumeLabel.text(locale),
                Str::SplitVolumeHint.text(locale),
                None,
            );
            match ui_kit::choice_row(ui, &[Str::Ok.text(locale), Str::Cancel.text(locale)]) {
                Some(0) => submit = true,
                Some(_) => cancel = true,
                None => {}
            }
        });
        if browse {
            self.dispatch(Command::RequestDialog {
                kind: DialogKind::SplitDestination,
            });
        }
        if submit {
            self.dispatch(Command::SubmitSplit);
        }
        if cancel {
            self.dispatch(Command::CancelSplit);
        }
    }

    fn render_combine_dialog(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.combine.open {
            return;
        }
        let mut submit = false;
        let mut cancel = false;
        let mut browse = false;
        let name = self
            .combine
            .parts
            .first()
            .map(|part| {
                Path::new(part)
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default()
            })
            .unwrap_or_default();
        let title = format!("{} {name}", Str::CombineTitle.text(locale));
        ui_kit::prompt_window(ctx, &title, true, |ui| {
            if ui_kit::dialog_field_row(
                ui,
                &mut self.combine.destination,
                Str::CombineToLabel.text(locale),
                Str::DestinationFolder.text(locale),
                Some("..."),
            ) {
                browse = true;
            }
            ui.add_space(4.0);
            ui.monospace(&self.combine.info);
            match ui_kit::choice_row(ui, &[Str::Ok.text(locale), Str::Cancel.text(locale)]) {
                Some(0) => submit = true,
                Some(_) => cancel = true,
                None => {}
            }
        });
        if browse {
            self.dispatch(Command::RequestDialog {
                kind: DialogKind::CombineDestination,
            });
        }
        if submit {
            self.dispatch(Command::SubmitCombine);
        }
        if cancel {
            self.dispatch(Command::CancelCombine);
        }
    }

    fn render_create_file_dialog(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.create_file.open {
            return;
        }
        let mut submit = false;
        let mut cancel = false;
        ui_kit::prompt_window(ctx, Str::MenuCreateFile.text(locale), true, |ui| {
            ui_kit::dialog_field_row(
                ui,
                &mut self.create_file.name,
                Str::FileName.text(locale),
                Str::FileNameHint.text(locale),
                None,
            );
            match ui_kit::choice_row(ui, &[Str::Ok.text(locale), Str::Cancel.text(locale)]) {
                Some(0) => submit = true,
                Some(_) => cancel = true,
                None => {}
            }
        });
        if submit {
            self.dispatch(Command::SubmitCreateFile);
        }
        if cancel {
            self.dispatch(Command::CancelCreateFile);
        }
    }

    fn render_rename_dialog(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.rename.open {
            return;
        }
        let mut submit = false;
        let mut cancel = false;
        ui_kit::prompt_window(ctx, Str::RenameTitle.text(locale), false, |ui| {
            ui.horizontal(|ui| {
                ui.strong(Str::RenameLabel.text(locale));
                ui.add(
                    egui::TextEdit::singleline(&mut self.rename.input)
                        .hint_text(Str::RenameLabel.text(locale))
                        .desired_width(200.0),
                );
            });
            match ui_kit::choice_row(ui, &[Str::Ok.text(locale), Str::Cancel.text(locale)]) {
                Some(0) => submit = true,
                Some(_) => cancel = true,
                None => {}
            }
        });
        if submit {
            self.dispatch(Command::SubmitRename);
        }
        if cancel {
            self.dispatch(Command::CancelRename);
        }
    }

    fn render_selection_dialog(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.selection_dialog.open {
            return;
        }
        let title = if self.selection_dialog.select {
            Str::MenuSelect
        } else {
            Str::MenuDeselect
        };
        let mut submit = false;
        let mut cancel = false;
        ui_kit::prompt_window(ctx, title.text(locale), true, |ui| {
            ui_kit::dialog_field_row(
                ui,
                &mut self.selection_dialog.mask,
                Str::SelectMaskLabel.text(locale),
                Str::SelectMaskLabel.text(locale),
                None,
            );
            match ui_kit::choice_row(ui, &[Str::Ok.text(locale), Str::Cancel.text(locale)]) {
                Some(0) => submit = true,
                Some(_) => cancel = true,
                None => {}
            }
        });
        if submit {
            self.dispatch(Command::SubmitSelection);
        }
        if cancel {
            self.dispatch(Command::CancelSelection);
        }
    }

    fn render_folder_history(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.history_open {
            return;
        }
        let mut open = !ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let mut navigate: Option<String> = None;
        let mut remove: Option<String> = None;
        let paths = self.folder_history.clone();
        egui::Window::new(Str::FoldersHistoryTitle.text(locale))
            .open(&mut open)
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                for path in paths {
                    ui.horizontal(|ui| {
                        if ui.button(&path).clicked() {
                            navigate = Some(path.clone());
                        }
                        let label = format!("{} {}", Str::MenuDelete.text(locale), path);
                        if ui.button(label).clicked() {
                            remove = Some(path.clone());
                        }
                    });
                }
            });
        if let Some(path) = navigate {
            self.dispatch(Command::NavigatePanel {
                panel: self.focused_panel,
                path,
            });
        }
        if let Some(path) = remove {
            self.dispatch(Command::RemoveFolderHistory { path });
        }
        if !open {
            self.history_open = false;
        }
    }

    fn render_about(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.about_open {
            return;
        }
        let mut open = true;
        let mut close = false;
        egui::Window::new(Str::AboutTitle.text(locale))
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(Str::AboutVersion.text(locale));
                ui.label(Str::AboutDate.text(locale));
                ui.label(Str::AboutCopyright.text(locale));
                ui.label(Str::AboutFreeSoftware.text(locale));
                ui.horizontal(|ui| {
                    if ui.button(Str::Ok.text(locale)).clicked() {
                        close = true;
                    }
                    ui.hyperlink_to(Str::AboutHomepage.text(locale), "https://www.7-zip.org/");
                });
                theme::bevel_frame(ui.painter(), ui.min_rect(), true);
            });
        if !open || close {
            self.about_open = false;
        }
        if close {
            self.dispatch(Command::CloseAbout);
        }
    }

    fn render_options(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.options.open {
            return;
        }
        let mut open = true;
        let mut close = false;
        let mut page = None;
        let mut work_mode = None;
        let mut work_path = self.work_folder.path.clone();
        let mut browse = None;
        let mut eliminate_dup = self.options.eliminate_dup;
        let mut viewer = self.options.editor.viewer.clone();
        let mut editor = self.options.editor.editor.clone();
        let mut diff = self.options.editor.diff.clone();
        let mut help = false;
        let mut dots = self.view_options.show_dots;
        let mut grid = self.view_options.show_grid;
        let mut single_click = self.view_options.single_click;
        let mut time_display = self.view_options.time_display;
        let now = (self.clock)();
        let mut language = None;
        let mode = self.work_folder.mode;
        let current_page = self.options.page;
        egui::Window::new(Str::Options.text(locale))
            .open(&mut open)
            .resizable(false)
            .default_width(360.0)
            .min_width(360.0)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (candidate, caption) in [
                        (OptionsPage::SevenZip, Str::PageSevenZip.text(locale)),
                        (OptionsPage::Folders, Str::PageFolders.text(locale)),
                        (OptionsPage::Editor, Str::PageEditor.text(locale)),
                        (OptionsPage::Settings, Str::PageSettings.text(locale)),
                        (OptionsPage::Language, Str::LanguageLabel.text(locale)),
                    ] {
                        let response =
                            ui.add(egui::Button::new(caption).selected(current_page == candidate));
                        if response.clicked() {
                            page = Some(candidate);
                        }
                    }
                });
                ui.separator();
                match current_page {
                    OptionsPage::SevenZip => {
                        ui.checkbox(&mut eliminate_dup, Str::EliminateDup.text(locale));
                    }
                    OptionsPage::Folders => {
                        ui.label(Str::WorkFolderLabel.text(locale));
                        for (candidate, caption) in [
                            (WorkFolderMode::SystemTemp, Str::WorkSystemTemp.text(locale)),
                            (WorkFolderMode::Current, Str::WorkCurrent.text(locale)),
                            (WorkFolderMode::Specified, Str::WorkSpecified.text(locale)),
                        ] {
                            if ui
                                .add(egui::RadioButton::new(mode == candidate, caption))
                                .clicked()
                            {
                                work_mode = Some(candidate);
                            }
                        }
                        ui.horizontal(|ui| {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button(Str::BrowseEllipsis.text(locale)).clicked() {
                                        browse = Some(DialogKind::OptionsWorkFolder);
                                    }
                                    ui.add_enabled(
                                        mode == WorkFolderMode::Specified,
                                        egui::TextEdit::singleline(&mut work_path)
                                            .hint_text(Str::PathHint.text(locale))
                                            .desired_width(ui.available_width()),
                                    );
                                },
                            );
                        });
                    }
                    OptionsPage::Editor => {
                        for (label, value, kind) in [
                            (Str::ViewerLabel, &mut viewer, DialogKind::EditorViewer),
                            (Str::EditorLabel, &mut editor, DialogKind::EditorEditor),
                            (Str::DiffLabel, &mut diff, DialogKind::EditorDiff),
                        ] {
                            if ui_kit::dialog_field_row(
                                ui,
                                value,
                                label.text(locale),
                                Str::PathHint.text(locale),
                                Some(Str::BrowseEllipsis.text(locale)),
                            ) {
                                browse = Some(kind);
                            }
                        }
                    }
                    OptionsPage::Settings => {
                        ui.checkbox(&mut dots, Str::ShowDotsLabel.text(locale));
                        ui.checkbox(&mut grid, Str::ShowGridLabel.text(locale));
                        ui.checkbox(&mut single_click, Str::SingleClickLabel.text(locale));
                        ui.label(Str::MenuViewTime.text(locale));
                        for candidate in
                            [TimeDisplay::Day, TimeDisplay::Minute, TimeDisplay::Second]
                        {
                            let caption = format_time(now, candidate);
                            if ui
                                .add(egui::RadioButton::new(time_display == candidate, caption))
                                .clicked()
                            {
                                time_display = candidate;
                            }
                        }
                    }
                    OptionsPage::Language => {
                        ui.label(Str::LanguageFieldLabel.text(locale));
                        for available in Locale::ALL {
                            if ui.button(language_name(available).text(locale)).clicked() {
                                language = Some(available);
                            }
                        }
                    }
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(Str::Close.text(locale)).clicked() {
                        close = true;
                    }
                    if ui.button(Str::MenuHelp.text(locale)).clicked() {
                        help = true;
                    }
                });
            });
        if let Some(page) = page {
            self.dispatch(Command::SelectOptionsPage { page });
        }
        if let Some(mode) = work_mode {
            self.dispatch(Command::SetWorkFolderMode { mode });
        }
        if mode == WorkFolderMode::Specified && work_path != self.work_folder.path {
            self.dispatch(Command::SetWorkFolderPath { path: work_path });
        }
        if eliminate_dup != self.options.eliminate_dup {
            self.dispatch(Command::SetEliminateDup {
                enabled: eliminate_dup,
            });
        }
        if viewer != self.options.editor.viewer {
            self.dispatch(Command::SetEditorViewer { path: viewer });
        }
        if editor != self.options.editor.editor {
            self.dispatch(Command::SetEditorEditor { path: editor });
        }
        if diff != self.options.editor.diff {
            self.dispatch(Command::SetEditorDiff { path: diff });
        }
        if let Some(kind) = browse {
            self.dispatch(Command::RequestDialog { kind });
        }
        if help {
            self.dispatch(Command::ShowHelp);
        }
        if dots != self.view_options.show_dots {
            self.dispatch(Command::SetViewOption {
                option: ViewOption::ShowDots,
                enabled: dots,
            });
        }
        if grid != self.view_options.show_grid {
            self.dispatch(Command::SetViewOption {
                option: ViewOption::ShowGrid,
                enabled: grid,
            });
        }
        if single_click != self.view_options.single_click {
            self.dispatch(Command::SetViewOption {
                option: ViewOption::SingleClick,
                enabled: single_click,
            });
        }
        if time_display != self.view_options.time_display {
            self.dispatch(Command::SetTimeDisplay {
                level: time_display,
            });
        }
        if let Some(locale) = language {
            self.dispatch(Command::SetLocale { locale });
        }
        if !open || close {
            if close {
                self.dispatch(Command::CloseOptions);
            } else {
                self.options.open = false;
            }
        }
    }

    fn render_messages(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.messages_open {
            return;
        }
        let mut open = true;
        let mut close = false;
        let messages = self.messages.clone();
        egui::Window::new(Str::MessagesTitle.text(locale))
            .open(&mut open)
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                egui::Grid::new("diagnostic-messages")
                    .num_columns(2)
                    .striped(true)
                    .show(ui, |ui| {
                        ui.label("");
                        ui.strong(Str::MessageColumn.text(locale));
                        ui.end_row();
                        for (index, message) in messages.iter().enumerate() {
                            ui.label(index.to_string());
                            ui.label(message);
                            ui.end_row();
                        }
                    });
                if ui.button(Str::Close.text(locale)).clicked() {
                    close = true;
                }
            });
        if !open || close {
            if close {
                self.dispatch(Command::CloseMessages);
            } else {
                self.messages_open = false;
            }
        }
    }

    fn render_benchmark_dialog(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.benchmark.open {
            return;
        }
        let mut submit = false;
        let mut cancel = false;
        egui::Window::new(Str::MenuBenchmark.text(locale))
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                for (label, value) in [
                    (Str::IterationsLabel, &mut self.benchmark.iterations),
                    (Str::Threads, &mut self.benchmark.threads),
                    (Str::Dictionary, &mut self.benchmark.dict_mb),
                    (Str::TimeMsLabel, &mut self.benchmark.time_ms),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(label.text(locale));
                        ui.add(
                            egui::TextEdit::singleline(value)
                                .hint_text(Str::DefaultHint.text(locale))
                                .desired_width(90.0),
                        );
                    });
                }
                match ui_kit::choice_row(ui, &[Str::Ok.text(locale), Str::Cancel.text(locale)]) {
                    Some(0) => submit = true,
                    Some(_) => cancel = true,
                    None => {}
                }
            });
        if submit {
            self.dispatch(Command::SubmitBenchmark);
        } else if cancel {
            self.dispatch(Command::CancelBenchmark);
        }
    }

    fn render_archive_edit_dialog(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.archive_edit.open {
            return;
        }
        let mut submit = false;
        let mut cancel = false;
        let rename = self.archive_edit.rename;
        let title = if rename {
            Str::MenuRenameInArchive.text(locale)
        } else {
            Str::MenuDeleteFromArchive.text(locale)
        };
        egui::Window::new(title)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.monospace(&self.archive_edit.archive);
                ui.horizontal(|ui| {
                    ui.label(Str::EntryName.text(locale));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.archive_edit.entry)
                            .hint_text(Str::PathHint.text(locale))
                            .desired_width(220.0),
                    );
                });
                if rename {
                    ui.horizontal(|ui| {
                        ui.label(Str::RenameLabel.text(locale));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.archive_edit.new_name)
                                .hint_text(Str::FileNameHint.text(locale))
                                .desired_width(220.0),
                        );
                    });
                }
                match ui_kit::choice_row(ui, &[Str::Ok.text(locale), Str::Cancel.text(locale)]) {
                    Some(0) => submit = true,
                    Some(_) => cancel = true,
                    None => {}
                }
            });
        if submit {
            self.dispatch(Command::SubmitArchiveEdit);
        } else if cancel {
            self.dispatch(Command::CancelArchiveEdit);
        }
    }

    fn render_engine_output(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.engine_output.open {
            return;
        }
        let mut close = false;
        let title = self.engine_output.title.clone();
        let lines = self.engine_output.lines.clone();
        let checksum = self.engine_output.checksum;
        egui::Window::new(title)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                if checksum {
                    ui.label(Str::ChecksumCrcData.text(locale));
                }
                egui::ScrollArea::vertical()
                    .max_height(200.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for line in &lines {
                            ui.monospace(line);
                        }
                    });
                if ui.button(Str::Close.text(locale)).clicked() {
                    close = true;
                }
            });
        if close {
            self.dispatch(Command::CloseEngineOutput);
        }
    }

    fn render_info_dialog(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.info_dialog.open {
            return;
        }
        let title = self.info_dialog.title.clone();
        let mut open = self.info_dialog.open;
        let mut close = false;
        egui::Window::new(title)
            .open(&mut open)
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                egui::Grid::new("info-grid")
                    .num_columns(2)
                    .striped(true)
                    .show(ui, |ui| {
                        for (label, value) in &self.info_dialog.rows {
                            ui.strong(label);
                            ui.label(value);
                            ui.end_row();
                        }
                    });
                if ui.button(Str::Close.text(locale)).clicked() {
                    close = true;
                }
            });
        self.info_dialog.open = open;
        if close {
            self.dispatch(Command::CloseInfo);
        }
    }

    fn render_add_dialog(&mut self, ctx: &egui::Context, locale: Locale) {
        let mut request = false;
        let mut cancel = false;
        let mut help = false;
        let mut open = self.add.open;
        egui::Window::new(Str::AddToArchive.text(locale))
            .open(&mut open)
            .resizable(false)
            .show(ctx, |ui| {
                if ui_kit::dialog_field_row(
                    ui,
                    &mut self.add.archive_path,
                    Str::ArchivePath.text(locale),
                    Str::NewArchiveFile.text(locale),
                    Some(Str::Browse.text(locale)),
                ) {
                    self.dispatch(Command::RequestDialog {
                        kind: DialogKind::AddArchivePath,
                    });
                }
                ui.horizontal(|ui| {
                    egui::ComboBox::from_label(Str::FormatLabel.text(locale))
                        .selected_text(self.add.format.label().text(locale))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.add.format,
                                Format::SevenZ,
                                Str::FormatSevenZ.text(locale),
                            );
                            ui.selectable_value(
                                &mut self.add.format,
                                Format::Zip,
                                Str::FormatZip.text(locale),
                            );
                        });
                    egui::ComboBox::from_label(Str::LevelLabel.text(locale))
                        .selected_text(self.add.level.label().text(locale))
                        .show_ui(ui, |ui| {
                            for level in [
                                Level::Store,
                                Level::Fastest,
                                Level::Fast,
                                Level::Normal,
                                Level::Maximum,
                                Level::Ultra,
                            ] {
                                ui.selectable_value(
                                    &mut self.add.level,
                                    level,
                                    level.label().text(locale),
                                );
                            }
                        });
                });
                if self.add.format == Format::SevenZ {
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_label(Str::MethodLabel.text(locale))
                            .selected_text(self.add.method.map_or_else(
                                || Str::MethodDefault.text(locale).to_owned(),
                                |m| m.label().text(locale).to_owned(),
                            ))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.add.method,
                                    None,
                                    Str::MethodDefault.text(locale),
                                );
                                ui.selectable_value(
                                    &mut self.add.method,
                                    Some(Method::Lzma2),
                                    Str::MethodLzma2.text(locale),
                                );
                                ui.selectable_value(
                                    &mut self.add.method,
                                    Some(Method::Lzma),
                                    Str::MethodLzma.text(locale),
                                );
                            });
                        ui.checkbox(&mut self.add.solid, Str::SolidBlock.text(locale));
                    });
                }
                ui.horizontal(|ui| {
                    ui.strong(Str::Dictionary.text(locale));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add.dict_mb)
                            .hint_text(Str::DefaultHint.text(locale))
                            .desired_width(40.0),
                    );
                    ui.strong(Str::Threads.text(locale));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add.threads)
                            .hint_text(Str::DefaultHint.text(locale))
                            .desired_width(40.0),
                    );
                    ui.strong(Str::Split.text(locale));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add.split)
                            .hint_text(Str::SplitHint.text(locale))
                            .desired_width(50.0),
                    );
                    ui.strong(Str::ParametersLabel.text(locale));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add.parameters)
                            .hint_text(Str::DefaultHint.text(locale))
                            .desired_width(70.0),
                    );
                });
                ui.horizontal(|ui| {
                    egui::ComboBox::from_label(Str::UpdateModeLabel.text(locale))
                        .selected_text(self.add.update.label().text(locale))
                        .show_ui(ui, |ui| {
                            for mode in [
                                UpdateMode::AddAndReplace,
                                UpdateMode::UpdateAndAdd,
                                UpdateMode::FreshenExisting,
                                UpdateMode::Synchronize,
                            ] {
                                ui.selectable_value(
                                    &mut self.add.update,
                                    mode,
                                    mode.label().text(locale),
                                );
                            }
                        });
                });
                ui.strong(Str::Options.text(locale));
                ui.horizontal(|ui| {
                    ui.checkbox(
                        &mut self.add.compress_shared,
                        Str::CompressShared.text(locale),
                    );
                    ui.checkbox(
                        &mut self.add.delete_after,
                        Str::DeleteAfterCompress.text(locale),
                    );
                });
                ui.strong(Str::EncryptionGroup.text(locale));
                ui.horizontal(|ui| {
                    ui.strong(Str::PasswordLabel.text(locale));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add.password)
                            .password(!self.add.show_password)
                            .hint_text(Str::PasswordHint.text(locale))
                            .desired_width(90.0),
                    );
                    ui.strong(Str::RepeatLabel.text(locale));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add.password_repeat)
                            .password(!self.add.show_password)
                            .hint_text(Str::RepeatHint.text(locale))
                            .desired_width(90.0),
                    );
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.add.show_password, Str::ShowPassword.text(locale));
                    ui.checkbox(
                        &mut self.add.encrypt_filenames,
                        Str::EncryptFilenames.text(locale),
                    );
                });
                ui.separator();
                ui.strong(Str::FilesLabel.text(locale));
                ui.horizontal(|ui| {
                    if ui.button(Str::AddFiles.text(locale)).clicked() {
                        self.dispatch(Command::RequestDialog {
                            kind: DialogKind::AddFiles,
                        });
                    }
                    if ui.button(Str::AddFolder.text(locale)).clicked() {
                        self.dispatch(Command::RequestDialog {
                            kind: DialogKind::AddFolder,
                        });
                    }
                });
                let mut removed: Option<usize> = None;
                for (index, path) in self.add.paths.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.monospace(path);
                        if ui.button(Str::Remove.text(locale)).clicked() {
                            removed = Some(index);
                        }
                    });
                }
                if let Some(index) = removed {
                    self.dispatch(Command::RemoveFileFromAddDialog { index });
                }
                ui.separator();
                ui.weak(self.add.summary(locale));
                ui.horizontal(|ui| {
                    if ui.button(Str::AddButton.text(locale)).clicked() {
                        request = true;
                    }
                    if ui.button(Str::Cancel.text(locale)).clicked() {
                        cancel = true;
                    }
                    if ui.button(Str::MenuHelp.text(locale)).clicked() {
                        help = true;
                    }
                });
            });
        self.add.open = open;
        if request {
            self.dispatch(Command::RequestAdd);
        }
        if cancel {
            self.dispatch(Command::CancelAdd);
        }
        if help {
            self.dispatch(Command::ShowHelp);
        }
    }

    fn render_extract_dialog(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.extract.open {
            return;
        }
        let mut submit = false;
        let mut cancel = false;
        let mut help = false;
        let mut browse = false;
        let mut dest = self.extract.dest.clone();
        let mut password = self.extract.password.clone().unwrap_or_default();
        let mut full_paths = self.extract.full_paths;
        let mut eliminate_dup = self.extract.eliminate_dup;
        let mut overwrite = self.extract.overwrite;
        let mut show_password = self.extract.show_password;
        let title = Str::ExtractTitle.fmt(locale, &[("{archive}", &self.extract.archive)]);
        let items = self.extract.items.clone();
        egui::Window::new(title)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                if ui_kit::dialog_field_row(
                    ui,
                    &mut dest,
                    Str::ExtractTo.text(locale),
                    Str::DestinationFolder.text(locale),
                    Some("..."),
                ) {
                    browse = true;
                }
                ui.horizontal(|ui| {
                    ui.strong(Str::SelectedItems.text(locale));
                    for item in &items {
                        ui.monospace(item);
                    }
                });
                ui.strong(Str::PathModeLabel.text(locale));
                ui.horizontal(|ui| {
                    ui.radio_value(&mut full_paths, true, Str::FullPathnames.text(locale));
                    ui.radio_value(&mut full_paths, false, Str::NoPathnames.text(locale));
                });
                ui.checkbox(&mut eliminate_dup, Str::EliminateDup.text(locale));
                ui.horizontal(|ui| {
                    egui::ComboBox::from_label(Str::OverwriteModeLabel.text(locale))
                        .selected_text(overwrite_mode_label(overwrite, locale))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut overwrite,
                                None,
                                Str::OverwriteAsk.text(locale),
                            );
                            ui.selectable_value(
                                &mut overwrite,
                                Some(OverwriteMode::Overwrite),
                                Str::OverwriteWithoutPrompt.text(locale),
                            );
                            ui.selectable_value(
                                &mut overwrite,
                                Some(OverwriteMode::Skip),
                                Str::OverwriteSkip.text(locale),
                            );
                            ui.selectable_value(
                                &mut overwrite,
                                Some(OverwriteMode::RenameNew),
                                Str::OverwriteAutoRename.text(locale),
                            );
                            ui.selectable_value(
                                &mut overwrite,
                                Some(OverwriteMode::RenameExisting),
                                Str::OverwriteRenameExisting.text(locale),
                            );
                        });
                });
                ui.strong(Str::PasswordGroup.text(locale));
                ui.horizontal(|ui| {
                    ui.strong(Str::PasswordLabel.text(locale));
                    ui.add(
                        egui::TextEdit::singleline(&mut password)
                            .password(!show_password)
                            .hint_text(Str::PasswordHint.text(locale))
                            .desired_width(90.0),
                    );
                });
                ui.checkbox(&mut show_password, Str::ShowPassword.text(locale));
                match ui_kit::choice_row(
                    ui,
                    &[
                        Str::Ok.text(locale),
                        Str::Cancel.text(locale),
                        Str::MenuHelp.text(locale),
                    ],
                ) {
                    Some(0) => submit = true,
                    Some(1) => cancel = true,
                    Some(_) => help = true,
                    None => {}
                }
            });
        self.extract.dest = dest;
        self.extract.password = (!password.is_empty()).then_some(password);
        self.extract.full_paths = full_paths;
        self.extract.eliminate_dup = eliminate_dup;
        self.extract.overwrite = overwrite;
        self.extract.show_password = show_password;
        if browse {
            self.dispatch(Command::RequestDialog {
                kind: DialogKind::PanelExtractDestination,
            });
        }
        if submit {
            self.dispatch(Command::SubmitPanelExtract);
        }
        if cancel {
            self.dispatch(Command::CancelPanelExtract);
        }
        if help {
            self.dispatch(Command::ShowHelp);
        }
    }

    fn archive_list_rows(&self) -> Vec<FsEntry> {
        let mut rows: Vec<FsEntry> = self.entries.iter().map(archive_entry_to_fs).collect();
        for row in &mut rows {
            if row.is_dir {
                let (folders, files) = archive_child_counts(&self.entries, &row.name);
                row.folders = folders;
                row.files = files;
                row.size = archive_folder_size(&self.entries, &row.name);
            }
        }
        rows
    }

    fn render_archive_list(&self, ui: &mut egui::Ui, locale: Locale) -> Option<String> {
        let rows = self.archive_list_rows();
        let columns = ColumnVisibility::default().archive_columns();
        let measured = |ui: &mut egui::Ui, text: &str| ui_kit::small_text_width(ui, text) + 10.0;
        let mut widths = Vec::new();
        for column in columns.iter().skip(1) {
            let mut width = measured(ui, column.header().text(locale));
            for row in &rows {
                let value = column_value(row, *column, self.view_options.time_display);
                width = width.max(measured(ui, &value));
            }
            widths.push(width);
        }
        let available = ui.available_width();
        let min_name = (available * 0.25).max(60.0);
        let budget = (available - min_name).max(0.0);
        let measured_sum: f32 = widths.iter().sum();
        if measured_sum > budget && measured_sum > 0.0 {
            let scale = budget / measured_sum;
            for width in &mut widths {
                *width = (*width * scale).max(24.0);
            }
        }
        let fixed: f32 = widths.iter().sum();
        let name_width = (available - fixed).max(60.0);
        let spacing = ui.spacing().item_spacing;
        let interact = ui.spacing().interact_size;
        let mut toggled = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .scroll_bar_visibility(
                egui::containers::scroll_area::ScrollBarVisibility::AlwaysVisible,
            )
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.spacing_mut().interact_size.y = ui_kit::DETAIL_ROW_HEIGHT;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui_kit::column_header(ui, Str::ColumnName.text(locale), name_width, None);
                    for (column, width) in columns.iter().skip(1).zip(&widths) {
                        ui_kit::column_header(ui, column.header().text(locale), *width, None);
                    }
                });
                for row in &rows {
                    let selected = self.selected.contains(&row.name);
                    if selected {
                        let band = egui::Rect::from_min_size(
                            ui.cursor().min,
                            egui::vec2(name_width + fixed, ui_kit::DETAIL_ROW_HEIGHT),
                        );
                        crate::chrome::full_row_selection(ui, band, row.is_dir);
                    }
                    let response = ui
                        .horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            let response =
                                ui_kit::detail_name_cell(ui, &row.name, name_width, selected);
                            for (column, width) in columns.iter().skip(1).zip(&widths) {
                                ui_kit::detail_value_cell(
                                    ui,
                                    &column_value(row, *column, self.view_options.time_display),
                                    *width,
                                    matches!(
                                        column,
                                        Column::Size
                                            | Column::PackedSize
                                            | Column::Crc
                                            | Column::Block
                                    ),
                                    selected,
                                );
                            }
                            response
                        })
                        .inner;
                    if response.clicked() {
                        toggled = Some(row.name.clone());
                    }
                    response.dnd_set_drag_payload(row.name.clone());
                    crate::chrome::row_separator(ui, response.rect);
                }
                ui.spacing_mut().item_spacing = spacing;
                ui.spacing_mut().interact_size = interact;
            });
        toggled
    }

    pub fn render(&mut self, ui: &mut egui::Ui) {
        let theme_state = (self.theme, self.theme_mode);
        if self.theme_rendered != Some(theme_state) {
            theme::apply(ui.ctx(), self.theme, self.theme_mode);
            self.theme_rendered = Some(theme_state);
        }
        let requested = self.locale;
        let locale = if requested.is_cjk() && !self.cjk_font_ready {
            install_cjk_font(ui.ctx());
            self.cjk_font_ready = true;
            self.last_render_locale
        } else {
            requested
        };
        self.last_render_locale = locale;
        self.ctx = Some(ui.ctx().clone());
        if let Some(error) = &self.error
            && self.messages.last() != Some(error)
        {
            self.messages.push(error.clone());
        }
        if let Some(path) = self.pending_open.take() {
            let is_directory = Path::new(&path).is_dir() && !is_archive_candidate(&path);
            if is_directory {
                self.focused_panel = 0;
                self.navigate_panel(0, &path);
            } else {
                self.open_archive(&path);
            }
        }
        self.add_dropped_files(ui.ctx());
        self.drain_dialog();
        self.drain_listing();
        self.drain_panel_listings();
        self.drain_panel_tree_listings();
        self.drain_op();
        self.drain_fs_op();
        if self.ops.is_none() && self.fs_op.is_none() {
            self.cancel_confirm = false;
        }
        self.drain_info();
        for index in 0..2 {
            if !self.panels[index].listed_once && self.panels[index].list_rx.is_none() {
                let path = self.panels[index].path.clone();
                self.begin_panel_listing(index, &path);
            }
        }
        if let Some(command) = self.address_focus_key_command(ui.ctx()) {
            self.dispatch(command);
        }
        if !ui.ctx().egui_wants_keyboard_input()
            && let Some(command) = self.panel_key_command(ui.ctx())
        {
            self.dispatch(command);
        }
        if self.dialog_rx.is_some()
            || self.list_rx.is_some()
            || self.ops_running()
            || self.fs_op.is_some()
            || self.info_rx.is_some()
            || self
                .panels
                .iter()
                .any(|p| p.list_rx.is_some() || !p.tree_rx.is_empty())
        {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        if self.add.open {
            self.render_add_dialog(ui.ctx(), locale);
        }
        self.render_extract_dialog(ui.ctx(), locale);
        self.render_create_file_dialog(ui.ctx(), locale);
        self.render_split_dialog(ui.ctx(), locale);
        self.render_combine_dialog(ui.ctx(), locale);
        self.render_copy_prompt(ui.ctx(), locale);
        self.render_file_overwrite_prompt(ui.ctx(), locale);
        self.render_delete_prompt(ui.ctx(), locale);
        self.render_info_dialog(ui.ctx(), locale);
        self.render_new_folder_dialog(ui.ctx(), locale);
        self.render_rename_dialog(ui.ctx(), locale);
        self.render_selection_dialog(ui.ctx(), locale);
        self.render_folder_history(ui.ctx(), locale);
        self.render_about(ui.ctx(), locale);
        self.render_options(ui.ctx(), locale);
        self.render_messages(ui.ctx(), locale);
        self.render_benchmark_dialog(ui.ctx(), locale);
        self.render_archive_edit_dialog(ui.ctx(), locale);
        self.render_engine_output(ui.ctx(), locale);
        self.render_progress(ui.ctx(), locale);
        self.render_password_prompt(ui.ctx(), locale);
        self.render_overwrite_prompt(ui.ctx(), locale);
        self.icons_rendered.clear();
        let menubar = egui::Panel::top("menubar").show(ui, |ui| {
            let mut command: Option<Command> = None;
            egui::menu::MenuBar::new().ui(ui, |ui| {
                egui::menu::MenuButton::new(Str::MenuFile.text(locale)).ui(ui, |ui| {
                    if ui.button(Str::MenuOpenArchive.text(locale)).clicked() {
                        command = Some(Command::RequestDialog {
                            kind: DialogKind::OpenArchive,
                        });
                    }
                    if ui.button(Str::MenuNewArchive.text(locale)).clicked() {
                        command = Some(if self.archive.is_some() {
                            Command::OpenAddDialog
                        } else {
                            Command::OpenAddDialogForPanel {
                                panel: self.focused_panel,
                            }
                        });
                    }
                    if ui.button(Str::MenuTestArchive.text(locale)).clicked() {
                        command = Some(Command::RequestTest);
                    }
                    ui.separator();
                    if ui.button(Str::MenuCopyTo.text(locale)).clicked() {
                        command = Some(Command::RequestCopy {
                            panel: self.focused_panel,
                        });
                    }
                    if ui.button(Str::MenuMoveTo.text(locale)).clicked() {
                        command = Some(Command::RequestMove {
                            panel: self.focused_panel,
                        });
                    }
                    if ui.button(Str::MenuDelete.text(locale)).clicked() {
                        command = Some(Command::RequestDelete {
                            panel: self.focused_panel,
                        });
                    }
                    if ui.button(Str::MenuRename.text(locale)).clicked() {
                        command = Some(Command::OpenRename {
                            panel: self.focused_panel,
                        });
                    }
                    if ui.button(Str::MenuProperties.text(locale)).clicked() {
                        command = Some(Command::ShowInfo {
                            panel: self.focused_panel,
                        });
                    }
                    egui::menu::SubMenuButton::new(Str::MenuCrc.text(locale)).ui(ui, |ui| {
                        for (label, algorithm) in [
                            (Str::MenuHashCrc32, HashAlgorithm::Crc32),
                            (Str::MenuHashCrc64, HashAlgorithm::Crc64),
                            (Str::MenuHashXxh64, HashAlgorithm::Xxh64),
                            (Str::MenuHashMd5, HashAlgorithm::Md5),
                            (Str::MenuHashSha1, HashAlgorithm::Sha1),
                            (Str::MenuHashSha256, HashAlgorithm::Sha256),
                            (Str::MenuHashSha384, HashAlgorithm::Sha384),
                            (Str::MenuHashSha512, HashAlgorithm::Sha512),
                            (Str::MenuHashSha3_256, HashAlgorithm::Sha3_256),
                            (Str::MenuHashBlake2Sp, HashAlgorithm::Blake2Sp),
                            (Str::MenuHashAll, HashAlgorithm::All),
                        ] {
                            if ui.button(label.text(locale)).clicked() {
                                command = Some(Command::RequestHash { algorithm });
                            }
                        }
                    });
                    if ui.button(Str::MenuDeleteFromArchive.text(locale)).clicked() {
                        command = Some(Command::RequestDeleteFromArchive {
                            panel: self.focused_panel,
                        });
                    }
                    if ui.button(Str::MenuRenameInArchive.text(locale)).clicked() {
                        command = Some(Command::RequestRenameInArchive {
                            panel: self.focused_panel,
                        });
                    }
                    if ui.button(Str::MenuCreateFile.text(locale)).clicked() {
                        command = Some(Command::OpenCreateFile {
                            panel: self.focused_panel,
                        });
                    }
                });
                egui::menu::MenuButton::new(Str::MenuEdit.text(locale)).ui(ui, |ui| {
                    if ui.button(Str::MenuSelectAll.text(locale)).clicked() {
                        command = Some(Command::SelectAllPanel {
                            panel: self.focused_panel,
                        });
                    }
                    if ui.button(Str::DeselectAll.text(locale)).clicked() {
                        command = Some(Command::DeselectAllPanel {
                            panel: self.focused_panel,
                        });
                    }
                    if ui.button(Str::MenuInvertSelection.text(locale)).clicked() {
                        command = Some(Command::InvertPanelSelection {
                            panel: self.focused_panel,
                        });
                    }
                    if ui.button(Str::MenuSelect.text(locale)).clicked() {
                        command = Some(Command::OpenSelectionDialog {
                            panel: self.focused_panel,
                            select: true,
                        });
                    }
                    if ui.button(Str::MenuDeselect.text(locale)).clicked() {
                        command = Some(Command::OpenSelectionDialog {
                            panel: self.focused_panel,
                            select: false,
                        });
                    }
                    if ui.button(Str::MenuSelectByType.text(locale)).clicked() {
                        command = Some(Command::SelectByType {
                            panel: self.focused_panel,
                            select: true,
                        });
                    }
                    if ui.button(Str::MenuDeselectByType.text(locale)).clicked() {
                        command = Some(Command::SelectByType {
                            panel: self.focused_panel,
                            select: false,
                        });
                    }
                    if ui.button(Str::MenuDiff.text(locale)).clicked() {
                        command = Some(Command::LaunchTool {
                            kind: ExternalTool::Diff,
                            panel: self.focused_panel,
                        });
                    }
                });
                egui::menu::MenuButton::new(Str::MenuView.text(locale)).ui(ui, |ui| {
                    let panel = self.focused_panel;
                    let mode = self.panels[panel].view_mode;
                    for (label, variant) in [
                        (Str::MenuViewLargeIcons, ViewMode::LargeIcons),
                        (Str::MenuViewSmallIcons, ViewMode::SmallIcons),
                    ] {
                        let response =
                            ui.add(egui::Button::new(label.text(locale)).selected(mode == variant));
                        if response.clicked() {
                            command = Some(Command::SetViewMode {
                                panel,
                                mode: variant,
                            });
                        }
                    }
                    if ui.button(Str::MenuViewList.text(locale)).clicked() {
                        command = Some(Command::SetViewMode {
                            panel: self.focused_panel,
                            mode: ViewMode::List,
                        });
                    }
                    if ui.button(Str::MenuViewDetails.text(locale)).clicked() {
                        command = Some(Command::SetViewMode {
                            panel: self.focused_panel,
                            mode: ViewMode::Details,
                        });
                    }
                    let sort = self.panels[panel].sort.key;
                    for (label, key) in [
                        (Str::MenuViewArangeByType, SortKey::Type),
                        (Str::MenuViewArangeNoSort, SortKey::Unsorted),
                    ] {
                        let response =
                            ui.add(egui::Button::new(label.text(locale)).selected(sort == key));
                        if response.clicked() {
                            command = Some(Command::SortPanel { panel, key });
                        }
                    }
                    egui::menu::SubMenuButton::new(Str::MenuToolbars.text(locale)).ui(ui, |ui| {
                        let options = self.view_options;
                        for (label, option, enabled) in [
                            (
                                Str::MenuArchiveToolbar,
                                ViewOption::ShowArchiveToolbar,
                                options.show_archive_toolbar,
                            ),
                            (
                                Str::MenuStandardToolbar,
                                ViewOption::ShowStandardToolbar,
                                options.show_standard_toolbar,
                            ),
                        ] {
                            let response =
                                ui.add(egui::Button::new(label.text(locale)).selected(enabled));
                            if response.clicked() {
                                command = Some(Command::SetViewOption {
                                    option,
                                    enabled: !enabled,
                                });
                            }
                        }
                        ui.separator();
                        for (label, option, enabled) in [
                            (
                                Str::MenuLargeButtons,
                                ViewOption::LargeButtons,
                                options.large_buttons,
                            ),
                            (
                                Str::MenuShowButtonsText,
                                ViewOption::ShowButtonsText,
                                options.show_buttons_text,
                            ),
                        ] {
                            let response =
                                ui.add(egui::Button::new(label.text(locale)).selected(enabled));
                            if response.clicked() {
                                command = Some(Command::SetViewOption {
                                    option,
                                    enabled: !enabled,
                                });
                            }
                        }
                    });
                    let show_hidden = self.view_options.show_hidden;
                    let response = ui.add(
                        egui::Button::new(Str::ShowHiddenLabel.text(locale)).selected(show_hidden),
                    );
                    if response.clicked() {
                        command = Some(Command::SetViewOption {
                            option: ViewOption::ShowHidden,
                            enabled: !show_hidden,
                        });
                    }
                    if ui.button(Str::MenuFlatView.text(locale)).clicked() {
                        command = Some(Command::ToggleFlatView {
                            panel: self.focused_panel,
                        });
                    }
                    if ui.button(Str::MenuTwoPanels.text(locale)).clicked() {
                        command = Some(Command::TogglePanels);
                    }
                    if ui.button(Str::MenuOpenParentFolder.text(locale)).clicked()
                        && let Some(path) =
                            sevenz_fm_core::parent_path(&self.panels[self.focused_panel].path)
                    {
                        command = Some(Command::NavigatePanel {
                            panel: self.focused_panel,
                            path,
                        });
                    }
                    if ui.button(Str::MenuOpenRootFolder.text(locale)).clicked() {
                        command = Some(Command::NavigatePanel {
                            panel: self.focused_panel,
                            path: "/".to_owned(),
                        });
                    }
                    if ui.button(Str::MenuFoldersHistory.text(locale)).clicked() {
                        command = Some(Command::OpenFoldersHistory);
                    }
                    if ui.button(Str::MenuRefresh.text(locale)).clicked() {
                        command = Some(Command::RefreshPanels);
                    }
                    ui.separator();
                    egui::menu::SubMenuButton::new(Str::MenuTheme.text(locale)).ui(ui, |ui| {
                        for theme in ThemeId::ALL {
                            let selected = theme == self.theme;
                            let label = theme.label().text(locale);
                            let response = ui.add(egui::Button::new(label).selected(selected));
                            if response.clicked() {
                                command = Some(Command::SetTheme {
                                    theme,
                                    mode: self.theme_mode,
                                });
                            }
                        }
                    });
                    egui::menu::SubMenuButton::new(Str::MenuMode.text(locale)).ui(ui, |ui| {
                        for mode in ThemeMode::ALL {
                            let selected = mode == self.theme_mode;
                            let label = mode.label().text(locale);
                            let response = ui.add(egui::Button::new(label).selected(selected));
                            if response.clicked() {
                                command = Some(Command::SetTheme {
                                    theme: self.theme,
                                    mode,
                                });
                            }
                        }
                    });
                });
                egui::menu::MenuButton::new(Str::MenuFavorites.text(locale)).ui(ui, |ui| {
                    if ui.button(Str::MenuAddToFavorites.text(locale)).clicked() {
                        command = Some(Command::AddFavorite {
                            panel: self.focused_panel,
                        });
                    }
                    for slot in 0..self.bookmarks.len() {
                        let label = Str::BookmarkSlot.fmt(locale, &[("{n}", &slot.to_string())]);
                        if ui.button(&label).clicked() {
                            command = Some(Command::SetBookmark {
                                panel: self.focused_panel,
                                index: slot,
                            });
                        }
                    }
                    for (slot, bookmark) in self.bookmarks.iter().enumerate() {
                        let Some(path) = bookmark else { continue };
                        let label = format!(
                            "{}: {}",
                            Str::BookmarkSlot.fmt(locale, &[("{n}", &slot.to_string())]),
                            path
                        );
                        if ui.button(&label).clicked() {
                            command = Some(Command::OpenBookmark {
                                panel: self.focused_panel,
                                index: slot,
                            });
                        }
                    }
                    for path in self.favorites.clone() {
                        if ui.button(&path).clicked() {
                            command = Some(Command::NavigatePanel {
                                panel: self.focused_panel,
                                path,
                            });
                        }
                    }
                });
                egui::menu::MenuButton::new(Str::MenuTools.text(locale)).ui(ui, |ui| {
                    if ui.button(Str::MenuOptions.text(locale)).clicked() {
                        command = Some(Command::OpenOptions);
                    }
                    if ui.button(Str::MessagesButton.text(locale)).clicked() {
                        command = Some(Command::ShowMessages);
                    }
                    if ui.button(Str::MenuBenchmark.text(locale)).clicked() {
                        command = Some(Command::OpenBenchmark);
                    }
                    if ui.button(Str::MenuFormatInfo.text(locale)).clicked() {
                        command = Some(Command::RequestFormatInfo);
                    }
                    ui.separator();
                    ui.label(Str::LanguageLabel.text(locale));
                    for available in Locale::ALL {
                        if ui.button(language_name(available).text(locale)).clicked() {
                            command = Some(Command::SetLocale { locale: available });
                        }
                    }
                });
                egui::menu::MenuButton::new(Str::MenuHelp.text(locale)).ui(ui, |ui| {
                    if ui.button(Str::MenuHelpContents.text(locale)).clicked() {
                        command = Some(Command::ShowHelp);
                    }
                    if ui.button(Str::MenuAbout.text(locale)).clicked() {
                        command = Some(Command::ShowAbout);
                    }
                });
            });
            if let Some(command) = command {
                self.dispatch(command);
            }
        });
        chrome::frame(ui, menubar.response.rect, false);
        chrome::elevation(ui, menubar.response.rect);
        let toolbar = egui::Panel::top("toolbar").show(ui, |ui| {
            let options = self.view_options;
            let clicked = ui_kit::toolbar(
                ui,
                options,
                &mut self.icons,
                &mut self.icons_rendered,
                [
                    Str::AddButton.text(locale),
                    Str::ToolExtract.text(locale),
                    Str::ToolTest.text(locale),
                    Str::ToolCopy.text(locale),
                    Str::ToolMove.text(locale),
                    Str::MenuDelete.text(locale),
                    Str::ToolInfo.text(locale),
                ],
            );
            match clicked {
                Some(ToolbarSlot::Add) => {
                    self.dispatch(if self.archive.is_some() {
                        Command::OpenAddDialog
                    } else {
                        Command::OpenAddDialogForPanel {
                            panel: self.focused_panel,
                        }
                    });
                }
                Some(ToolbarSlot::Extract) => {
                    self.dispatch(if self.archive.is_some() {
                        Command::RequestExtract {
                            paths: self.selected.iter().cloned().collect(),
                        }
                    } else {
                        Command::RequestExtractFromPanel {
                            panel: self.focused_panel,
                        }
                    });
                }
                Some(ToolbarSlot::Test) => self.dispatch(Command::RequestTest),
                Some(ToolbarSlot::Copy) => self.dispatch(Command::RequestCopy {
                    panel: self.focused_panel,
                }),
                Some(ToolbarSlot::Move) => self.dispatch(Command::RequestMove {
                    panel: self.focused_panel,
                }),
                Some(ToolbarSlot::Delete) => self.dispatch(Command::RequestDelete {
                    panel: self.focused_panel,
                }),
                Some(ToolbarSlot::Info) => self.dispatch(Command::ShowInfo {
                    panel: self.focused_panel,
                }),
                None => {}
            }
        });
        chrome::frame(ui, toolbar.response.rect, false);
        chrome::elevation(ui, toolbar.response.rect);
        let (status_entries, status_selected, status_focused) = if self.archive.is_some() {
            (
                self.entries
                    .iter()
                    .map(archive_entry_to_fs)
                    .collect::<Vec<_>>(),
                self.selected.clone(),
                self.selected.iter().next().cloned(),
            )
        } else {
            let panel = &self.panels[self.focused_panel];
            (
                panel.rows(self.view_options.show_hidden),
                panel.selection.selected.clone(),
                panel.selection.focused_row.clone(),
            )
        };
        let status_count = Str::ObjectsSelected.fmt(
            locale,
            &[(
                "{n}",
                &format!("{} / {}", status_selected.len(), status_entries.len()),
            )],
        );
        let status_selected_size = if status_selected.is_empty() {
            String::new()
        } else {
            format_size(
                status_entries
                    .iter()
                    .filter(|entry| status_selected.contains(&entry.name))
                    .filter_map(|entry| entry.size)
                    .sum(),
            )
        };
        let focused_entry = status_focused
            .as_deref()
            .and_then(|name| status_entries.iter().find(|entry| entry.name == name));
        let status_focused_size = focused_entry
            .and_then(|entry| entry.size)
            .map(format_size)
            .unwrap_or_default();
        let status_focused_date = focused_entry
            .and_then(|entry| entry.modified)
            .map(|secs| format_time(secs, self.view_options.time_display))
            .unwrap_or_default();
        egui::Panel::bottom("statusbar").show(ui, |ui| {
            let status_status = self.status.clone();
            let mut cells = vec![
                status_count.clone(),
                status_selected_size.clone(),
                status_focused_size.clone(),
                status_focused_date.clone(),
            ];
            if let Some(status) = &status_status {
                cells.push(status.clone());
            }
            if let Some(error) = &self.error {
                cells.push(Str::ErrorPrefix.fmt(locale, &[("{error}", error)]));
            }
            if self.native_wayland_notice {
                cells.push(Str::WaylandDropNotice.text(locale).to_owned());
            }
            let path = if self.archive.is_some() {
                self.archive
                    .as_deref()
                    .unwrap_or(Str::NoneArchive.text(locale))
                    .to_owned()
            } else {
                self.panels[self.focused_panel].path.clone()
            };
            ui_kit::status_bar(ui, &path, &cells);
        });
        egui::CentralPanel::default().show(ui, |ui| {
            let mut archive_toggle = None;
            let (_, dropped) = ui.dnd_drop_zone::<String, ()>(egui::Frame::default(), |ui| {
                if self.archive.is_some() {
                    archive_toggle = self.render_archive_list(ui, locale);
                } else {
                    let mut commands = Vec::new();
                    let tools = panel::ToolAvailability {
                        viewer: !self.options.editor.viewer.trim().is_empty(),
                        editor: !self.options.editor.editor.trim().is_empty(),
                    };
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
                                panel::PanelView {
                                    locale,
                                    options: &self.view_options,
                                    tools,
                                    bookmarks: &self.bookmarks,
                                    favorites: &self.favorites,
                                    history: &self.folder_history,
                                },
                            );
                            panel::show(
                                &mut columns[1],
                                &mut right[0],
                                1,
                                focused == 1,
                                &mut commands,
                                panel::PanelView {
                                    locale,
                                    options: &self.view_options,
                                    tools,
                                    bookmarks: &self.bookmarks,
                                    favorites: &self.favorites,
                                    history: &self.folder_history,
                                },
                            );
                        });
                    } else {
                        let index = self.focused_panel;
                        let panel = &mut self.panels[index];
                        ui.columns(1, |columns| {
                            panel::show(
                                &mut columns[0],
                                panel,
                                index,
                                true,
                                &mut commands,
                                panel::PanelView {
                                    locale,
                                    options: &self.view_options,
                                    tools,
                                    bookmarks: &self.bookmarks,
                                    favorites: &self.favorites,
                                    history: &self.folder_history,
                                },
                            );
                        });
                    }
                    for command in commands {
                        self.dispatch(command);
                    }
                }
            });
            if let Some(path) = archive_toggle {
                self.dispatch(Command::ToggleSelection { path });
            }
            if let Some(dropped) = dropped {
                let dropped = dropped.as_str();
                let paths: Vec<String> = if self.selected.contains(dropped) {
                    self.selected.iter().cloned().collect()
                } else {
                    vec![dropped.to_owned()]
                };
                self.dispatch(Command::RequestExtract { paths });
            }
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::APP_ICON;

    #[test]
    fn app_icon_from_upstream_fm_ico_is_48x48_rgba_with_alpha() {
        assert!(!APP_ICON.is_empty());
        assert_eq!(APP_ICON.len(), 48 * 48 * 4);
        let (pixels, remainder) = APP_ICON.as_chunks::<4>();
        assert!(remainder.is_empty());
        assert!(
            pixels
                .iter()
                .any(|pixel| pixel[..3].iter().any(|channel| *channel != 0))
        );
        assert!(pixels.iter().any(|pixel| pixel[3] == 0));
        assert!(pixels.iter().any(|pixel| pixel[3] == 255));
    }
}
