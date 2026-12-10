use eframe::egui;
use sevenz_fm_core::{
    Column, ColumnVisibility, Entry, FsEntry, HashAlgorithm, PARENT_NAME, PanelTree, Selection,
    SortKey, SortState, ancestor_paths, apply_sort, archive_child_counts, archive_entry_to_fs,
    archive_folder_size, child_path, is_hidden_name, parent_path, sorted_entries, tree_node_name,
    virtual_display, visible_entries,
};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::UNIX_EPOCH;

use crate::command::{Command, ViewMode};
use crate::ui_kit;
use crate::{ColumnLayout, Locale, MountOutcome, MountRequest, Str, ViewOptions};

pub type FsListerProvider = Arc<dyn Fn(String) -> io::Result<Vec<FsEntry>> + Send + Sync>;
pub type FlatListerProvider = Arc<dyn Fn(String) -> io::Result<Vec<FsEntry>> + Send + Sync>;

#[derive(Clone, Copy)]
pub struct ToolAvailability {
    pub viewer: bool,
    pub editor: bool,
}

#[derive(Clone, Copy)]
pub struct PanelView<'a> {
    pub locale: Locale,
    pub options: &'a ViewOptions,
    pub tools: ToolAvailability,
    pub bookmarks: &'a [Option<String>],
    pub favorites: &'a [String],
    pub history: &'a [String],
    pub roots: &'a [String],
}

pub enum PanelListing {
    Real(io::Result<Vec<FsEntry>>),
    Mount {
        request: Box<MountRequest>,
        result: io::Result<MountOutcome>,
    },
}

const FOLDER_STAT_BUDGET: usize = 512;

fn folder_stats(path: &Path, budget: &mut usize) -> Option<(u64, usize, usize)> {
    let mut size = 0u64;
    let mut folders = 0usize;
    let mut files = 0usize;
    let mut pending = vec![path.to_path_buf()];
    while let Some(folder) = pending.pop() {
        if *budget == 0 {
            return None;
        }
        *budget -= 1;
        let Ok(children) = std::fs::read_dir(folder) else {
            continue;
        };
        for child in children.flatten() {
            if *budget == 0 {
                return None;
            }
            *budget -= 1;
            let Ok(kind) = child.file_type() else {
                continue;
            };
            if kind.is_dir() {
                folders += 1;
                pending.push(child.path());
            } else {
                files += 1;
                if let Ok(meta) = child.metadata() {
                    size += meta.len();
                }
            }
        }
    }
    Some((size, folders, files))
}

pub fn real_fs_lister() -> FsListerProvider {
    Arc::new(|path: String| {
        let mut entries = Vec::new();
        let mut budget = FOLDER_STAT_BUDGET;
        for item in std::fs::read_dir(PathBuf::from(&path))? {
            let Ok(item) = item else {
                continue;
            };
            let name = item.file_name().to_string_lossy().into_owned();
            let kind = item.file_type().ok();
            let meta = item
                .metadata()
                .or_else(|_| std::fs::symlink_metadata(item.path()))
                .ok();
            let is_dir = kind.is_some_and(|kind| kind.is_dir());
            let is_symlink = kind.is_some_and(|kind| kind.is_symlink());
            let modified = meta
                .as_ref()
                .and_then(|meta| meta.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs());
            let created = meta
                .as_ref()
                .and_then(|meta| meta.created().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs());
            let (size, folders, files) = if is_dir {
                match folder_stats(&item.path(), &mut budget) {
                    Some((size, folders, files)) => (Some(size), Some(folders), Some(files)),
                    None => (None, None, None),
                }
            } else if is_symlink {
                (None, None, None)
            } else {
                (meta.as_ref().map(|meta| meta.len()), None, None)
            };
            entries.push(FsEntry {
                name,
                is_dir,
                size,
                modified,
                created,
                folders,
                files,
                archive: None,
            });
        }
        Ok(entries)
    })
}

pub fn real_flat_fs_lister() -> FlatListerProvider {
    let lister = real_fs_lister();
    Arc::new(move |path: String| {
        sevenz_fm_core::flat_entries(&path, |path| lister(path.to_owned()))
    })
}

pub struct TempDir(pub PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub struct ArchiveFrame {
    pub logical: String,
    pub source: String,
    pub inner: String,
    pub entries: Vec<Entry>,
    pub password: Option<String>,
    pub temp: Option<TempDir>,
}

pub struct Panel {
    pub path: String,
    pub address_input: String,
    pub entries: Vec<FsEntry>,
    pub selection: Selection,
    pub sort: SortState,
    pub list_rx: Option<mpsc::Receiver<PanelListing>>,
    pub pending_path: Option<String>,
    pub listed_once: bool,
    pub tree: PanelTree,
    pub tree_rx: Vec<(String, mpsc::Receiver<io::Result<Vec<FsEntry>>>)>,
    pub archives: Vec<ArchiveFrame>,
    pub flat: bool,
    pub view_mode: ViewMode,
    pub columns: ColumnVisibility,
    pub fs_layout: ColumnLayout,
    pub archive_layout: ColumnLayout,
    pub focus_address: bool,
}

impl Panel {
    pub fn new(path: String) -> Self {
        let address_input = path.clone();
        Self {
            path,
            address_input,
            entries: Vec::new(),
            selection: Selection::default(),
            sort: SortState::default(),
            list_rx: None,
            pending_path: None,
            listed_once: false,
            tree: PanelTree::default(),
            tree_rx: Vec::new(),
            archives: Vec::new(),
            flat: false,
            view_mode: ViewMode::Details,
            columns: ColumnVisibility::default(),
            fs_layout: ColumnLayout::default(),
            archive_layout: ColumnLayout::default(),
            focus_address: false,
        }
    }

    pub fn apply_archive_frame(&mut self) {
        if let Some(frame) = self.archives.last() {
            let children = sevenz_fm_core::child_entries(&frame.entries, &frame.inner);
            self.entries = children
                .iter()
                .map(|child| {
                    let mut row = archive_entry_to_fs(child);
                    if row.is_dir {
                        let parent = if frame.inner.is_empty() {
                            child.path.clone()
                        } else {
                            format!("{}/{}", frame.inner, child.path)
                        };
                        let (folders, files) = archive_child_counts(&frame.entries, &parent);
                        row.folders = folders;
                        row.files = files;
                        row.size = archive_folder_size(&frame.entries, &parent);
                    }
                    row
                })
                .collect();
            self.path = virtual_display(&frame.logical, &frame.inner);
            self.address_input = self.path.clone();
        }
        self.pending_path = None;
        self.selection.clear();
    }

    pub fn set_archive_inner(&mut self, inner: String) {
        if let Some(frame) = self.archives.last_mut() {
            frame.inner = inner;
        }
        self.apply_archive_frame();
    }

    pub fn leave_archive(&mut self) {
        self.archives.clear();
        self.pending_path = None;
    }

    pub fn rows(&self, show_hidden: bool) -> Vec<FsEntry> {
        if self.archives.is_empty() {
            sorted_entries(&visible_entries(&self.entries, show_hidden), self.sort)
        } else {
            sorted_entries(&self.entries, self.sort)
        }
    }

    pub fn apply_sort(&mut self, key: SortKey) {
        apply_sort(&mut self.sort, key);
    }

    pub fn select_row(&mut self, name: &str, ctrl: bool, shift: bool, show_hidden: bool) {
        let rows = self.rows(show_hidden);
        self.selection.select_row(&rows, name, ctrl, shift);
    }

    pub fn select_all(&mut self, show_hidden: bool) {
        self.selection.select_all(&self.rows(show_hidden));
    }

    pub fn invert_selection(&mut self, show_hidden: bool) {
        self.selection.invert(&self.rows(show_hidden));
    }
}

pub fn show(
    ui: &mut egui::Ui,
    panel: &mut Panel,
    index: usize,
    _focused: bool,
    commands: &mut Vec<Command>,
    view: PanelView<'_>,
) {
    let locale = view.locale;
    let options = view.options;
    ui.scope_builder(
        egui::UiBuilder::new().scope_id(egui::Id::unique(format!("panel-{index}"))),
        |ui| {
            egui::Frame::default().show(ui, |ui| {
                ui.set_min_height(ui.available_height());
                let address_id = ui.scope_id().with(egui::IdSalt::new(index));
                let focus_address = panel.focus_address;
                panel.focus_address = false;
                let pending = if panel.list_rx.is_some() {
                    Some(
                        panel
                            .pending_path
                            .as_deref()
                            .unwrap_or(&panel.path)
                            .to_owned(),
                    )
                } else {
                    None
                };
                let navigate = ui_kit::panel_header(
                    ui,
                    ui_kit::AddressRow {
                        path: &panel.path,
                        input: &mut panel.address_input,
                        id: address_id,
                        focus: focus_address,
                        up_label: Str::AddressUp.text(locale),
                        dropdown_label: Str::PathDropdown.text(locale),
                        hint: Str::PathHint.text(locale),
                        ancestors: ancestor_paths(&panel.path),
                        roots: view.roots,
                    },
                    pending.as_deref(),
                    locale,
                );
                if let Some(path) = navigate {
                    commands.push(Command::NavigatePanel { panel: index, path });
                }
                ui.horizontal_top(|ui| {
                    if panel.archives.is_empty() && options.show_tree {
                        let tree_width = (ui.available_width() * 0.35).max(80.0);
                        ui_kit::sidebar_pane(ui, tree_width, |ui| {
                            show_tree(
                                ui,
                                panel,
                                index,
                                commands,
                                TreeStyle {
                                    locale,
                                    show_hidden: options.show_hidden,
                                    bookmarks: view.bookmarks,
                                    favorites: view.favorites,
                                    history: view.history,
                                },
                            );
                        });
                        ui.separator();
                    }
                    egui::ScrollArea::vertical()
                        .id_salt(format!("panel-list-{index}"))
                        .auto_shrink([false, false])
                        .scroll_bar_visibility(
                            egui::containers::scroll_area::ScrollBarVisibility::AlwaysVisible,
                        )
                        .show(ui, |ui| {
                            let details = panel.view_mode == ViewMode::Details;
                            let icon_size = match panel.view_mode {
                                ViewMode::LargeIcons => Some(80.0),
                                ViewMode::SmallIcons => Some(44.0),
                                ViewMode::Details | ViewMode::List => None,
                            };
                            let parent = FsEntry {
                                name: PARENT_NAME.to_owned(),
                                is_dir: true,
                                size: None,
                                modified: None,
                                created: None,
                                folders: None,
                                files: None,
                                archive: None,
                            };
                            let rows: Vec<FsEntry> =
                                if options.show_dots && parent_path(&panel.path).is_some() {
                                    std::iter::once(parent)
                                        .chain(panel.rows(options.show_hidden))
                                        .collect()
                                } else {
                                    panel.rows(options.show_hidden)
                                };
                            if let Some(icon_size) = icon_size {
                                ui.horizontal_wrapped(|ui| {
                                    for entry in &rows {
                                        let response = show_row(
                                            ui,
                                            panel,
                                            index,
                                            entry,
                                            commands,
                                            options,
                                            Some(egui::vec2(icon_size, icon_size)),
                                        );
                                        show_context_menu(
                                            ui, &response, panel, index, entry, commands, view,
                                        );
                                    }
                                });
                                return;
                            }
                            ui.vertical(|ui| {
                                let spacing = ui.spacing().item_spacing;
                                let interact = ui.spacing().interact_size;
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.spacing_mut().interact_size.y = ui_kit::DETAIL_ROW_HEIGHT;
                                let (visible, layout) = if panel.archives.is_empty() {
                                    (panel.columns.columns(), &mut panel.fs_layout)
                                } else {
                                    (panel.columns.archive_columns(), &mut panel.archive_layout)
                                };
                                let columns = layout.ordered(&visible);
                                let (name_width, fixed_widths) = ui_kit::detail_widths(
                                    ui,
                                    layout,
                                    &columns,
                                    &rows,
                                    locale,
                                    options.time_display,
                                    0.3,
                                );
                                let fixed_sum: f32 = fixed_widths.iter().sum();
                                let mut header_rects = Vec::new();
                                if details {
                                    let headers = ui_kit::detail_header(
                                        ui,
                                        ui_kit::DetailHeader {
                                            id: egui::Id::unique(format!("panel-{index}-columns")),
                                            locale,
                                            layout,
                                            name_width,
                                            columns: &columns,
                                            widths: &fixed_widths,
                                            rows: &rows,
                                            time: options.time_display,
                                            sorted: Some((panel.sort.key, panel.sort.ascending)),
                                        },
                                    );
                                    for (column, response) in headers {
                                        header_rects.push(response.rect);
                                        if response.clicked() {
                                            commands.push(Command::FocusPanel { panel: index });
                                            if let Some(key) = column.sort_key() {
                                                commands
                                                    .push(Command::SortPanel { panel: index, key });
                                            }
                                        }
                                        show_column_menu(
                                            ui, &response, panel, index, column, commands, locale,
                                        );
                                    }
                                    for pair in header_rects.windows(2) {
                                        crate::chrome::column_divider(
                                            ui,
                                            pair[0].max.x,
                                            pair[0].min.y,
                                            pair[0].max.y,
                                        );
                                    }
                                    if let (Some(first), Some(last)) =
                                        (header_rects.first(), header_rects.last())
                                    {
                                        crate::chrome::row_separator(
                                            ui,
                                            egui::Rect::from_min_max(
                                                egui::pos2(first.min.x, last.max.y - 1.0),
                                                egui::pos2(last.max.x, last.max.y),
                                            ),
                                        );
                                    }
                                }
                                for (row_index, entry) in rows.iter().enumerate() {
                                    let selected = panel.selection.selected.contains(&entry.name);
                                    if options.show_grid && details && row_index % 2 == 1 {
                                        let rect = ui_kit::detail_band(ui, name_width + fixed_sum);
                                        ui.painter().rect_filled(
                                            rect,
                                            0.0,
                                            ui.visuals().faint_bg_color,
                                        );
                                    }
                                    if details && selected {
                                        let band = ui_kit::detail_band(ui, name_width + fixed_sum);
                                        crate::chrome::full_row_selection(ui, band);
                                    }
                                    let row = ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 0.0;
                                        let response = if details {
                                            let response = ui_kit::detail_row(
                                                ui,
                                                ui_kit::DetailRow {
                                                    entry,
                                                    time: options.time_display,
                                                    name_width,
                                                    columns: &columns,
                                                    widths: &fixed_widths,
                                                    numeric_columns: ui_kit::DETAIL_NUMERIC_COLUMNS,
                                                    selected,
                                                },
                                            );
                                            row_interaction(
                                                ui, &response, panel, index, entry, commands,
                                                options,
                                            );
                                            response
                                        } else {
                                            show_row(
                                                ui,
                                                panel,
                                                index,
                                                entry,
                                                commands,
                                                options,
                                                Some(egui::vec2(
                                                    ui.available_width(),
                                                    ui_kit::DETAIL_ROW_HEIGHT,
                                                )),
                                            )
                                        };
                                        show_context_menu(
                                            ui, &response, panel, index, entry, commands, view,
                                        );
                                        response
                                    });
                                    let row_rect = row.response.rect;
                                    crate::chrome::row_separator(ui, row_rect);
                                    for pair in header_rects.windows(2) {
                                        crate::chrome::column_divider(
                                            ui,
                                            pair[0].max.x,
                                            row_rect.min.y,
                                            row_rect.max.y,
                                        );
                                    }
                                }
                                ui.spacing_mut().item_spacing = spacing;
                                ui.spacing_mut().interact_size = interact;
                            });
                        });
                });
            });
        },
    );
}

fn row_interaction(
    ui: &egui::Ui,
    response: &egui::Response,
    panel: &Panel,
    index: usize,
    entry: &FsEntry,
    commands: &mut Vec<Command>,
    options: &ViewOptions,
) {
    let modifiers = ui.input(|i| i.modifiers);
    if response.clicked() {
        commands.push(Command::SelectPanelRow {
            panel: index,
            name: entry.name.clone(),
            ctrl: modifiers.ctrl,
            shift: modifiers.shift,
        });
        if options.single_click
            && !modifiers.ctrl
            && !modifiers.shift
            && let Some(command) = open_entry_command(index, &panel.path, entry)
        {
            commands.push(command);
        }
    }
    if response.double_clicked()
        && let Some(command) = open_entry_command(index, &panel.path, entry)
    {
        commands.push(command);
    }
    response.dnd_set_drag_payload(entry.name.clone());
}

fn show_row(
    ui: &mut egui::Ui,
    panel: &Panel,
    index: usize,
    entry: &FsEntry,
    commands: &mut Vec<Command>,
    options: &ViewOptions,
    min_size: Option<egui::Vec2>,
) -> egui::Response {
    let selected = panel.selection.selected.contains(&entry.name);
    let mut button =
        egui::Button::selectable(selected, &entry.name).sense(egui::Sense::click_and_drag());
    if let Some(size) = min_size {
        button = button.min_size(size);
    }
    let response = ui.add(button);
    row_interaction(ui, &response, panel, index, entry, commands, options);
    response
}

fn show_column_menu(
    ui: &mut egui::Ui,
    response: &egui::Response,
    panel: &Panel,
    index: usize,
    column: Column,
    commands: &mut Vec<Command>,
    locale: Locale,
) {
    let salt = column as usize;
    if let Some(toggled) = ui_kit::column_menu(
        response,
        ui.scope_id().with(egui::IdSalt::new((index, salt))),
        locale,
        |column| panel.columns.visible(column),
    ) {
        commands.push(Command::ToggleColumn {
            panel: index,
            column: toggled,
        });
    }
}

fn open_entry_command(index: usize, path: &str, entry: &FsEntry) -> Option<Command> {
    if entry.is_dir || entry.name == PARENT_NAME {
        let target = if entry.name == PARENT_NAME {
            parent_path(path)
        } else {
            Some(child_path(path, &entry.name))
        };
        target.map(|path| Command::NavigatePanel { panel: index, path })
    } else if sevenz_fm_core::is_archive_candidate(&entry.name) {
        Some(Command::OpenPanelEntry {
            panel: index,
            name: entry.name.clone(),
        })
    } else {
        None
    }
}

fn select_target(commands: &mut Vec<Command>, panel: &Panel, index: usize, entry: &FsEntry) {
    if entry.name != PARENT_NAME && !panel.selection.selected.contains(&entry.name) {
        commands.push(Command::SelectPanelRow {
            panel: index,
            name: entry.name.clone(),
            ctrl: false,
            shift: false,
        });
    }
}

fn target_names(panel: &Panel, entry: &FsEntry) -> Vec<String> {
    if entry.name != PARENT_NAME && panel.selection.selected.contains(&entry.name) {
        panel.selection.operated_names()
    } else if entry.name != PARENT_NAME {
        vec![entry.name.clone()]
    } else {
        Vec::new()
    }
}

fn target_is_file(panel: &Panel, name: &str) -> bool {
    panel
        .entries
        .iter()
        .any(|entry| entry.name == name && !entry.is_dir)
}

fn show_context_menu(
    ui: &mut egui::Ui,
    response: &egui::Response,
    panel: &Panel,
    index: usize,
    entry: &FsEntry,
    commands: &mut Vec<Command>,
    view: PanelView<'_>,
) {
    let locale = view.locale;
    let tools = view.tools;
    ui_kit::popup(
        response,
        ui.scope_id().with(egui::IdSalt::new((index, &entry.name))),
        |ui| {
            let is_entry = entry.name != PARENT_NAME;
            let targets = target_names(panel, entry);
            let single_file = panel.archives.is_empty()
                && targets.len() == 1
                && target_is_file(panel, &targets[0]);
            let all_files = panel.archives.is_empty()
                && !targets.is_empty()
                && targets.iter().all(|name| target_is_file(panel, name));
            let open = if entry.name == PARENT_NAME {
                parent_path(&panel.path).map(|path| Command::NavigatePanel { panel: index, path })
            } else if entry.is_dir {
                Some(Command::NavigatePanel {
                    panel: index,
                    path: child_path(&panel.path, &entry.name),
                })
            } else if sevenz_fm_core::is_archive_candidate(&entry.name) {
                Some(Command::OpenPanelEntry {
                    panel: index,
                    name: entry.name.clone(),
                })
            } else {
                None
            };
            if let Some(command) = open
                && ui_kit::menu_entry(ui, Str::MenuOpen, locale, true).clicked()
            {
                commands.push(command);
            }
            if sevenz_fm_core::is_archive_candidate(&entry.name)
                && ui_kit::menu_entry(ui, Str::MenuOpenInside, locale, true).clicked()
            {
                commands.push(Command::OpenPanelEntry {
                    panel: index,
                    name: entry.name.clone(),
                });
            }
            if is_entry
                && !entry.is_dir
                && ui_kit::menu_entry(ui, Str::MenuOpenOutside, locale, true).clicked()
            {
                select_target(commands, panel, index, entry);
                commands.push(Command::LaunchTool {
                    kind: crate::ExternalTool::OpenOutside,
                    panel: index,
                });
            }
            if is_entry
                && !entry.is_dir
                && tools.viewer
                && ui_kit::menu_entry(ui, Str::MenuFileView, locale, true).clicked()
            {
                select_target(commands, panel, index, entry);
                commands.push(Command::LaunchTool {
                    kind: crate::ExternalTool::Viewer,
                    panel: index,
                });
            }
            if is_entry
                && !entry.is_dir
                && tools.editor
                && ui_kit::menu_entry(ui, Str::MenuFileEdit, locale, true).clicked()
            {
                select_target(commands, panel, index, entry);
                commands.push(Command::LaunchTool {
                    kind: crate::ExternalTool::Editor,
                    panel: index,
                });
            }
            ui.separator();
            if ui_kit::menu_entry(ui, Str::MenuRename, locale, true).clicked() {
                commands.push(Command::OpenRename { panel: index });
            }
            if ui_kit::menu_entry(ui, Str::MenuCopyTo, locale, true).clicked() {
                commands.push(Command::RequestCopy { panel: index });
            }
            if ui_kit::menu_entry(ui, Str::MenuMoveTo, locale, true).clicked() {
                commands.push(Command::RequestMove { panel: index });
            }
            if ui_kit::menu_entry(ui, Str::MenuDelete, locale, true).clicked() {
                commands.push(Command::RequestDelete { panel: index });
            }
            ui.separator();
            if ui_kit::menu_entry(ui, Str::MenuSplitFile, locale, single_file).clicked() {
                select_target(commands, panel, index, entry);
                commands.push(Command::RequestSplit { panel: index });
            }
            if ui_kit::menu_entry(ui, Str::MenuCombineFiles, locale, all_files).clicked() {
                select_target(commands, panel, index, entry);
                commands.push(Command::RequestCombine { panel: index });
            }
            ui.separator();
            if ui_kit::menu_entry(ui, Str::MenuProperties, locale, true).clicked() {
                commands.push(Command::ShowInfo { panel: index });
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
                        commands.push(Command::RequestHash { algorithm });
                    }
                }
            });
            ui.separator();
            if ui_kit::menu_entry(ui, Str::CreateFolder, locale, true).clicked() {
                commands.push(Command::OpenNewFolder { panel: index });
            }
            if ui_kit::menu_entry(ui, Str::MenuCreateFile, locale, true).clicked() {
                commands.push(Command::OpenCreateFile { panel: index });
            }
            ui.separator();
            let can_add = !targets.is_empty() && panel.archives.is_empty();
            egui::menu::SubMenuButton::new(Str::MenuSevenZip.text(locale)).ui(ui, |ui| {
                if ui_kit::plain_menu_entry(ui, Str::MenuAddToArchive.text(locale), can_add)
                    .clicked()
                {
                    select_target(commands, panel, index, entry);
                    commands.push(Command::OpenAddDialogForPanel { panel: index });
                }
                let paths: Vec<String> = targets
                    .iter()
                    .map(|name| child_path(&panel.path, name))
                    .collect();
                for (format, extension) in [
                    (sevenz_fm_core::Format::SevenZ, "7z"),
                    (sevenz_fm_core::Format::Zip, "zip"),
                ] {
                    let name = sevenz_fm_core::add_archive_name(&paths, extension);
                    let label = Str::MenuAddTo.fmt(locale, &[("{name}", &name)]);
                    if ui_kit::plain_menu_entry(ui, &label, can_add).clicked() {
                        select_target(commands, panel, index, entry);
                        commands.push(Command::AddPanelToArchive {
                            panel: index,
                            format,
                        });
                    }
                }
            });
        },
    );
}

#[derive(Clone, Copy)]
struct TreeStyle<'a> {
    locale: Locale,
    show_hidden: bool,
    bookmarks: &'a [Option<String>],
    favorites: &'a [String],
    history: &'a [String],
}

fn show_tree(
    ui: &mut egui::Ui,
    panel: &Panel,
    index: usize,
    commands: &mut Vec<Command>,
    style: TreeStyle<'_>,
) {
    let Some(root) = ancestor_paths(&panel.path).into_iter().next() else {
        return;
    };
    egui::ScrollArea::vertical()
        .id_salt(format!("panel-tree-{index}"))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let x0 = ui.max_rect().min.x;
            let width = ui.max_rect().width().max(80.0);
            crate::chrome::section(ui, Str::SidebarArchive.text(style.locale));
            show_tree_node(ui, panel, index, &root, 0, commands, style);
            crate::chrome::section(ui, Str::SidebarBookmarks.text(style.locale));
            let mut labels: Vec<&str> = style
                .bookmarks
                .iter()
                .flatten()
                .map(String::as_str)
                .collect();
            for favorite in style.favorites {
                labels.push(favorite);
            }
            for label in labels.into_iter().take(4) {
                crate::chrome::sidebar_row(
                    ui,
                    crate::chrome::SidebarRow {
                        x0,
                        width,
                        depth: 0,
                        label: label.to_owned(),
                        icon: crate::chrome::Icon::Bookmark,
                        expandable: false,
                        expanded: false,
                        selected: false,
                    },
                );
            }
            crate::chrome::section(ui, Str::SidebarFilesystem.text(style.locale));
            for path in ancestor_paths(&panel.path).into_iter().rev().take(3) {
                let kind = if path == "/" {
                    crate::chrome::Icon::Drive
                } else {
                    crate::chrome::Icon::Folder
                };
                crate::chrome::sidebar_row(
                    ui,
                    crate::chrome::SidebarRow {
                        x0,
                        width,
                        depth: 0,
                        label: path,
                        icon: kind,
                        expandable: false,
                        expanded: false,
                        selected: false,
                    },
                );
            }
            crate::chrome::section(ui, Str::SidebarHistory.text(style.locale));
            for path in style.history.iter().take(3) {
                crate::chrome::sidebar_row(
                    ui,
                    crate::chrome::SidebarRow {
                        x0,
                        width,
                        depth: 0,
                        label: path.clone(),
                        icon: crate::chrome::Icon::History,
                        expandable: false,
                        expanded: false,
                        selected: false,
                    },
                );
            }
            crate::chrome::section(ui, Str::SidebarOpen.text(style.locale));
            for (label, kind) in [
                (
                    Str::MenuOpenArchive.text(style.locale),
                    crate::chrome::Icon::Open,
                ),
                (
                    Str::MenuAddToArchive.text(style.locale),
                    crate::chrome::Icon::Archive,
                ),
            ] {
                crate::chrome::sidebar_row(
                    ui,
                    crate::chrome::SidebarRow {
                        x0,
                        width,
                        depth: 0,
                        label: label.to_owned(),
                        icon: kind,
                        expandable: false,
                        expanded: false,
                        selected: false,
                    },
                );
            }
        });
}

fn show_tree_node(
    ui: &mut egui::Ui,
    panel: &Panel,
    index: usize,
    path: &str,
    depth: usize,
    commands: &mut Vec<Command>,
    style: TreeStyle<'_>,
) {
    let expanded = panel.tree.expanded.contains(path);
    let pending = panel.tree.pending.contains(path);
    let mut toggle_rect = None;
    let mut label_rect = None;
    let row = ui.horizontal(|ui| {
        ui.add_space(depth as f32 * 10.0);
        if pending {
            let response = ui.add_enabled(
                false,
                egui::Button::new("…")
                    .small()
                    .frame(false)
                    .min_size(egui::vec2(11.0, 11.0)),
            );
            response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::Role::Button,
                    false,
                    Str::Loading.fmt(style.locale, &[("{path}", path)]),
                )
            });
        } else {
            let response = ui.add(
                egui::Button::new("")
                    .small()
                    .frame(false)
                    .min_size(egui::vec2(11.0, 11.0)),
            );
            toggle_rect = Some(response.rect);
            let action = if expanded {
                Str::Collapse.text(style.locale)
            } else {
                Str::Expand.text(style.locale)
            };
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{action} {path}"))
            });
            if response.clicked() {
                commands.push(Command::FocusPanel { panel: index });
                commands.push(Command::ToggleTreeFolder {
                    panel: index,
                    path: path.to_owned(),
                });
            }
        }
        let current = path == panel.path;
        let response = ui.selectable_label(current, tree_node_name(path));
        label_rect = Some(response.rect);
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::Button,
                true,
                current,
                Str::TreeLabel.fmt(style.locale, &[("{path}", path)]),
            )
        });
        if response.clicked() {
            commands.push(Command::FocusPanel { panel: index });
            if !current {
                commands.push(Command::NavigatePanel {
                    panel: index,
                    path: path.to_owned(),
                });
            }
        }
    });
    if let Some(label_rect) = label_rect {
        crate::chrome::tree_row(
            ui,
            crate::chrome::TreeRow {
                row: row.response.rect,
                label_rect,
                toggle: toggle_rect,
                label: tree_node_name(path),
                current: path == panel.path,
                depth,
                expanded,
            },
        );
    }
    if expanded && let Some(children) = panel.tree.loaded.get(path) {
        for child in children {
            if !style.show_hidden && is_hidden_name(&tree_node_name(child)) {
                continue;
            }
            show_tree_node(ui, panel, index, child, depth + 1, commands, style);
        }
    }
}
