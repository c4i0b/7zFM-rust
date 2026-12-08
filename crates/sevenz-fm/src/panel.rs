use eframe::egui;
use sevenz_fm_core::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::UNIX_EPOCH;

use crate::command::Command;
use crate::{MountOutcome, MountRequest};

pub type FsListerProvider = Arc<dyn Fn(String) -> io::Result<Vec<FsEntry>> + Send + Sync>;

pub enum PanelListing {
    Real(io::Result<Vec<FsEntry>>),
    Mount {
        request: Box<MountRequest>,
        result: io::Result<MountOutcome>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FsEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: Option<u64>,
    pub modified: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Size,
    Modified,
}

impl SortKey {
    pub fn header(self) -> &'static str {
        match self {
            SortKey::Name => "Name",
            SortKey::Size => "Size",
            SortKey::Modified => "Modified",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortState {
    pub key: SortKey,
    pub ascending: bool,
}

impl Default for SortState {
    fn default() -> Self {
        Self {
            key: SortKey::Name,
            ascending: true,
        }
    }
}

pub const PARENT_NAME: &str = "..";

pub fn real_fs_lister() -> FsListerProvider {
    Arc::new(|path: String| {
        let mut entries = Vec::new();
        for item in std::fs::read_dir(PathBuf::from(&path))? {
            let item = item?;
            let name = item.file_name().to_string_lossy().into_owned();
            let meta = item.metadata()?;
            let modified = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs());
            let (is_dir, size) = if meta.is_dir() {
                (true, None)
            } else {
                (false, Some(meta.len()))
            };
            entries.push(FsEntry {
                name,
                is_dir,
                size,
                modified,
            });
        }
        Ok(entries)
    })
}

pub fn format_modified(secs: u64) -> String {
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    let (hour, minute, second) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}")
}

pub fn archive_entry_to_fs(entry: &Entry) -> FsEntry {
    FsEntry {
        name: entry.path.clone(),
        is_dir: entry.is_dir(),
        size: entry.size,
        modified: entry
            .modified
            .as_deref()
            .and_then(sevenz_fm_core::slt_timestamp),
    }
}

pub fn virtual_display(logical: &str, inner: &str) -> String {
    if inner.is_empty() {
        logical.to_owned()
    } else {
        format!("{logical}/{inner}")
    }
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

pub fn sorted_entries(entries: &[FsEntry], sort: SortState) -> Vec<FsEntry> {
    let mut sorted = entries.to_vec();
    sorted.sort_by(|a, b| {
        let dirs_first = b.is_dir.cmp(&a.is_dir);
        let mut rest = match sort.key {
            SortKey::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            SortKey::Size => a
                .size
                .cmp(&b.size)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            SortKey::Modified => a
                .modified
                .cmp(&b.modified)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        };
        if !sort.ascending {
            rest = rest.reverse();
        }
        dirs_first.then(rest)
    });
    sorted
}

pub fn child_path(path: &str, name: &str) -> String {
    Path::new(path).join(name).display().to_string()
}

pub fn parent_path(path: &str) -> Option<String> {
    Path::new(path)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| p.display().to_string())
}

pub fn ancestor_paths(path: &str) -> Vec<String> {
    let mut chain: Vec<String> = Path::new(path)
        .ancestors()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| p.display().to_string())
        .collect();
    chain.reverse();
    chain
}

pub fn tree_node_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_owned())
}

#[derive(Default)]
pub struct PanelTree {
    pub expanded: BTreeSet<String>,
    pub loaded: BTreeMap<String, Vec<String>>,
    pub pending: BTreeSet<String>,
    pub failed: BTreeSet<String>,
}

impl PanelTree {
    pub fn reveal(&mut self, path: &str) -> Vec<String> {
        let chain = ancestor_paths(path);
        let ancestors = chain.len().saturating_sub(1);
        let mut requests = Vec::new();
        for ancestor in chain.into_iter().take(ancestors) {
            self.expanded.insert(ancestor.clone());
            if !self.loaded.contains_key(&ancestor)
                && !self.pending.contains(&ancestor)
                && !self.failed.contains(&ancestor)
            {
                requests.push(ancestor);
            }
        }
        requests
    }

    pub fn toggle(&mut self, path: &str) -> bool {
        if self.expanded.remove(path) {
            return false;
        }
        self.expanded.insert(path.to_owned());
        self.failed.remove(path);
        !self.loaded.contains_key(path) && !self.pending.contains(path)
    }

    pub fn apply_children(&mut self, path: &str, mut children: Vec<String>) {
        children.sort_by_key(|child| child.to_lowercase());
        children.dedup();
        self.loaded.insert(path.to_owned(), children);
        self.pending.remove(path);
        self.failed.remove(path);
    }

    pub fn fail(&mut self, path: &str) {
        self.pending.remove(path);
        self.expanded.remove(path);
        self.failed.insert(path.to_owned());
    }
}

pub struct Panel {
    pub path: String,
    pub address_input: String,
    pub entries: Vec<FsEntry>,
    pub selected: BTreeSet<String>,
    pub anchor: Option<String>,
    pub focused_row: Option<String>,
    pub sort: SortState,
    pub list_rx: Option<mpsc::Receiver<PanelListing>>,
    pub pending_path: Option<String>,
    pub listed_once: bool,
    pub tree: PanelTree,
    pub tree_rx: Vec<(String, mpsc::Receiver<io::Result<Vec<FsEntry>>>)>,
    pub archives: Vec<ArchiveFrame>,
}

impl Panel {
    pub fn new(path: String) -> Self {
        let address_input = path.clone();
        Self {
            path,
            address_input,
            entries: Vec::new(),
            selected: BTreeSet::new(),
            anchor: None,
            focused_row: None,
            sort: SortState::default(),
            list_rx: None,
            pending_path: None,
            listed_once: false,
            tree: PanelTree::default(),
            tree_rx: Vec::new(),
            archives: Vec::new(),
        }
    }

    pub fn apply_archive_frame(&mut self) {
        if let Some(frame) = self.archives.last() {
            let children = sevenz_fm_core::child_entries(&frame.entries, &frame.inner);
            self.entries = children.iter().map(archive_entry_to_fs).collect();
            self.path = virtual_display(&frame.logical, &frame.inner);
            self.address_input = self.path.clone();
        }
        self.pending_path = None;
        self.selected.clear();
        self.anchor = None;
        self.focused_row = None;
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

    pub fn rows(&self) -> Vec<FsEntry> {
        sorted_entries(&self.entries, self.sort)
    }

    pub fn apply_sort(&mut self, key: SortKey) {
        if key == self.sort.key {
            self.sort.ascending = !self.sort.ascending;
        } else {
            self.sort.key = key;
            self.sort.ascending = !matches!(key, SortKey::Size | SortKey::Modified);
        }
    }

    pub fn select_row(&mut self, name: &str, ctrl: bool, shift: bool) {
        if name == PARENT_NAME {
            self.anchor = Some(PARENT_NAME.to_owned());
            self.focused_row = Some(PARENT_NAME.to_owned());
            return;
        }
        if shift {
            let Some(anchor) = self.anchor.clone() else {
                return;
            };
            let rows = self.rows();
            let Some(anchor_index) = rows.iter().position(|r| r.name == anchor) else {
                return;
            };
            let Some(index) = rows.iter().position(|r| r.name == name) else {
                return;
            };
            let lo = anchor_index.min(index);
            let hi = anchor_index.max(index);
            self.selected = rows
                .iter()
                .enumerate()
                .filter(|(i, r)| lo <= *i && *i <= hi && r.name != PARENT_NAME)
                .map(|(_, r)| r.name.clone())
                .collect();
            self.focused_row = Some(name.to_owned());
            return;
        }
        if ctrl {
            if !self.selected.remove(name) {
                self.selected.insert(name.to_owned());
            }
        } else {
            self.selected.clear();
            self.selected.insert(name.to_owned());
        }
        self.anchor = Some(name.to_owned());
        self.focused_row = Some(name.to_owned());
    }

    pub fn select_all(&mut self) {
        self.selected = self.entries.iter().map(|e| e.name.clone()).collect();
    }

    pub fn invert_selection(&mut self) {
        let all: Vec<String> = self.entries.iter().map(|e| e.name.clone()).collect();
        self.selected = all
            .into_iter()
            .filter(|name| !self.selected.contains(name))
            .collect();
    }
}

pub fn show(
    ui: &mut egui::Ui,
    panel: &mut Panel,
    index: usize,
    focused: bool,
    commands: &mut Vec<Command>,
) {
    ui.scope_builder(
        egui::UiBuilder::new().scope_id(egui::Id::unique(format!("panel-{index}"))),
        |ui| {
            let frame = if focused {
                egui::Frame::default().stroke(egui::Stroke::new(1.0, egui::Color32::WHITE))
            } else {
                egui::Frame::default()
            };
            frame.show(ui, |ui| {
                ui.set_min_height(ui.available_height());
                ui.add_space(4.0);
                ui.monospace(&panel.path);
                ui.horizontal(|ui| {
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut panel.address_input)
                            .hint_text("path")
                            .desired_width(200.0),
                    );
                    let enter_pressed =
                        response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.button("Go").clicked() || enter_pressed {
                        commands.push(Command::NavigatePanel {
                            panel: index,
                            path: panel.address_input.clone(),
                        });
                    }
                });
                if panel.list_rx.is_some() {
                    let pending = panel.pending_path.as_deref().unwrap_or(&panel.path);
                    ui.label(format!("listing {pending}"));
                }
                ui.separator();
                ui.horizontal_top(|ui| {
                    if panel.archives.is_empty() {
                        let tree_width = (ui.available_width() * 0.35).clamp(80.0, 200.0);
                        ui.vertical(|ui| {
                            ui.set_width(tree_width);
                            show_tree(ui, panel, index, commands);
                        });
                        ui.separator();
                    }
                    egui::ScrollArea::vertical()
                        .id_salt(format!("panel-list-{index}"))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            egui::Grid::new(format!("panel-grid-{index}"))
                                .striped(true)
                                .num_columns(3)
                                .show(ui, |ui| {
                                    for key in [SortKey::Name, SortKey::Size, SortKey::Modified] {
                                        if ui.button(key.header()).clicked() {
                                            commands.push(Command::FocusPanel { panel: index });
                                            commands.push(Command::SortPanel { panel: index, key });
                                        }
                                    }
                                    ui.end_row();
                                    let modifiers = ui.input(|i| i.modifiers);
                                    let parent = FsEntry {
                                        name: PARENT_NAME.to_owned(),
                                        is_dir: true,
                                        size: None,
                                        modified: None,
                                    };
                                    for entry in std::iter::once(parent).chain(panel.rows()) {
                                        let selected = panel.selected.contains(&entry.name);
                                        let response = ui.add(
                                            egui::Button::selectable(selected, &entry.name)
                                                .sense(egui::Sense::click_and_drag()),
                                        );
                                        if response.clicked() {
                                            commands.push(Command::SelectPanelRow {
                                                panel: index,
                                                name: entry.name.clone(),
                                                ctrl: modifiers.ctrl,
                                                shift: modifiers.shift,
                                            });
                                        }
                                        if response.double_clicked() {
                                            if entry.is_dir || entry.name == PARENT_NAME {
                                                let path = if entry.name == PARENT_NAME {
                                                    parent_path(&panel.path)
                                                } else {
                                                    Some(child_path(&panel.path, &entry.name))
                                                };
                                                if let Some(path) = path {
                                                    commands.push(Command::NavigatePanel {
                                                        panel: index,
                                                        path,
                                                    });
                                                }
                                            } else if sevenz_fm_core::is_archive_candidate(
                                                &entry.name,
                                            ) {
                                                commands.push(Command::OpenPanelEntry {
                                                    panel: index,
                                                    name: entry.name.clone(),
                                                });
                                            }
                                        }
                                        ui.label(
                                            entry.size.map(|s| s.to_string()).unwrap_or_default(),
                                        );
                                        ui.label(
                                            entry.modified.map(format_modified).unwrap_or_default(),
                                        );
                                        ui.end_row();
                                    }
                                });
                        });
                });
            });
        },
    );
}

fn show_tree(ui: &mut egui::Ui, panel: &Panel, index: usize, commands: &mut Vec<Command>) {
    let Some(root) = ancestor_paths(&panel.path).into_iter().next() else {
        return;
    };
    egui::ScrollArea::vertical()
        .id_salt(format!("panel-tree-{index}"))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            show_tree_node(ui, panel, index, &root, 0, commands);
        });
}

fn show_tree_node(
    ui: &mut egui::Ui,
    panel: &Panel,
    index: usize,
    path: &str,
    depth: usize,
    commands: &mut Vec<Command>,
) {
    let expanded = panel.tree.expanded.contains(path);
    let pending = panel.tree.pending.contains(path);
    ui.horizontal(|ui| {
        ui.add_space(depth as f32 * 10.0);
        if pending {
            let response = ui.add_enabled(false, egui::Button::new("…").small().frame(false));
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, false, format!("loading {path}"))
            });
        } else {
            let response = ui.add(
                egui::Button::new(if expanded { "-" } else { "+" })
                    .small()
                    .frame(false),
            );
            let action = if expanded { "collapse" } else { "expand" };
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
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, current, format!("tree {path}"))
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
    if expanded && let Some(children) = panel.tree.loaded.get(path) {
        for child in children {
            show_tree_node(ui, panel, index, child, depth + 1, commands);
        }
    }
}
