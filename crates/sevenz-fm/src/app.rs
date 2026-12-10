use crate::dialogs::language_name;
use crate::providers::{
    real_clock, real_dialogs, real_external_tool, real_fs_ops, real_help, real_lister, real_mount,
    real_op_runner, real_root_locations,
};
use crate::*;

use eframe::egui;
use sevenz_fm_core::{
    BackendDecision, CopyInfo, Entry, InfoValue, archive_child_counts, archive_entry_to_fs,
    archive_folder_size, format_size, is_archive_candidate,
};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

pub(crate) fn localized_info_rows(
    locale: Locale,
    rows: Vec<(Str, InfoValue)>,
) -> Vec<(String, String)> {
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

pub(crate) fn aggregated_info_rows(locale: Locale, info: &CopyInfo) -> Vec<(String, String)> {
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

pub(crate) fn localized_error(locale: Locale, message: &str) -> String {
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

pub(crate) fn copy_info_text(locale: Locale, info: &CopyInfo) -> String {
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

pub struct App {
    pub archive: Option<String>,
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
    pub root_locations: Vec<String>,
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
    pub(crate) dialog_rx: Option<mpsc::Receiver<(DialogKind, Option<Vec<PathBuf>>)>>,
    pub(crate) list_rx: Option<mpsc::Receiver<io::Result<Vec<Entry>>>>,
    pub(crate) info_rx: Option<mpsc::Receiver<io::Result<FileInfo>>>,
    pub(crate) ops: Option<BTreeMap<OpKind, RunningOp>>,
    pub(crate) fs_op: Option<RunningFsOp>,
    pub(crate) cancel_confirm: bool,
    pub(crate) dispatched: Option<Command>,
    pub(crate) ctx: Option<egui::Context>,
    pub(crate) pending_open: Option<String>,
    pub(crate) remembered_passwords: BTreeMap<String, String>,
    pub(crate) list_attempt: Option<(String, String)>,
    pub native_wayland_notice: bool,
    pub panels: [panel::Panel; 2],
    pub archive_layout: ColumnLayout,
    pub panel_count: usize,
    pub focused_panel: usize,
    pub icons: Icons,
    pub icons_rendered: Vec<&'static str>,
    pub theme: theme::ThemeId,
    pub theme_mode: theme::ThemeMode,
    pub(crate) theme_rendered: Option<(theme::ThemeId, theme::ThemeMode)>,
    pub(crate) locale: Locale,
    pub(crate) cjk_font_ready: bool,
    pub(crate) last_render_locale: Locale,
    pub(crate) last_title: Option<String>,
}

pub(crate) fn start_folder() -> String {
    std::env::current_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "/".to_owned())
}

impl App {
    pub(crate) fn empty() -> Self {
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
            root_locations: real_root_locations(),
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
            archive_layout: ColumnLayout::default(),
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
            last_title: None,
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

    pub(crate) fn refresh_title(&mut self, ctx: &egui::Context) {
        let path = self
            .archive
            .as_deref()
            .filter(|path| !path.is_empty())
            .unwrap_or_else(|| self.panels[self.focused_panel].path.as_str());
        let title = if path.is_empty() { APP_NAME } else { path }.to_owned();
        if self.last_title.as_deref() != Some(title.as_str()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = Some(title);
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
            Command::ToggleTree => self.view_options.show_tree = !self.view_options.show_tree,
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
                if self.view_options.show_dots
                    && sevenz_fm_core::parent_path(&self.panels[panel].path).is_some()
                {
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
                }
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

    pub(crate) fn archive_list_rows(&self) -> Vec<FsEntry> {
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

    pub(crate) fn render_archive_list(
        &mut self,
        ui: &mut egui::Ui,
        locale: Locale,
    ) -> Option<String> {
        let rows = self.archive_list_rows();
        let columns = self
            .archive_layout
            .ordered(&ColumnVisibility::default().archive_columns());
        let (name_width, widths) = ui_kit::detail_widths(
            ui,
            &self.archive_layout,
            &columns,
            &rows,
            locale,
            self.view_options.time_display,
            0.25,
        );
        let fixed: f32 = widths.iter().sum();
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
                ui_kit::detail_header(
                    ui,
                    ui_kit::DetailHeader {
                        id: egui::Id::unique("archive-columns"),
                        locale,
                        layout: &mut self.archive_layout,
                        name_width,
                        columns: &columns,
                        widths: &widths,
                        rows: &rows,
                        time: self.view_options.time_display,
                        sorted: None,
                    },
                );
                for row in &rows {
                    let selected = self.selected.contains(&row.name);
                    if selected {
                        let band = ui_kit::detail_band(ui, name_width + fixed);
                        crate::chrome::full_row_selection(ui, band);
                    }
                    let response = ui
                        .horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui_kit::detail_row(
                                ui,
                                ui_kit::DetailRow {
                                    entry: row,
                                    time: self.view_options.time_display,
                                    name_width,
                                    columns: &columns,
                                    widths: &widths,
                                    numeric_columns: ui_kit::ARCHIVE_NUMERIC_COLUMNS,
                                    selected,
                                },
                            )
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
            ui_kit::menu_bar(ui, |ui| {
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
                    let show_tree = self.view_options.show_tree;
                    let response = ui.add(
                        egui::Button::new(Str::ShowFolderTree.text(locale)).selected(show_tree),
                    );
                    if response.clicked() {
                        command = Some(Command::ToggleTree);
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
        let clicked = ui_kit::toolbar_panel(
            ui,
            self.view_options,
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
        let mut status_cells = vec![
            status_count,
            status_selected_size,
            status_focused_size,
            status_focused_date,
        ];
        if let Some(status) = &self.status {
            status_cells.push(status.clone());
        }
        if let Some(error) = &self.error {
            status_cells.push(Str::ErrorPrefix.fmt(locale, &[("{error}", error)]));
        }
        if self.native_wayland_notice {
            status_cells.push(Str::WaylandDropNotice.text(locale).to_owned());
        }
        ui_kit::status_panel(ui, &status_cells);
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
                                    roots: &self.root_locations,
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
                                    roots: &self.root_locations,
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
                                    roots: &self.root_locations,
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
        self.refresh_title(ui.ctx());
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render(ui);
    }
}
