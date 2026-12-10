use crate::{Entry, FileInfo, Str, child_entries, slt_timestamp};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ArchiveMeta {
    pub packed_size: Option<u64>,
    pub attributes: Option<String>,
    pub crc: Option<String>,
    pub encrypted: Option<String>,
    pub method: Option<String>,
    pub block: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FsEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: Option<u64>,
    pub modified: Option<u64>,
    pub created: Option<u64>,
    pub folders: Option<usize>,
    pub files: Option<usize>,
    pub archive: Option<ArchiveMeta>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Type,
    Size,
    Modified,
    Unsorted,
}

impl SortKey {
    pub fn header(self) -> Str {
        match self {
            SortKey::Name => Str::ColumnName,
            SortKey::Type => Str::MenuViewArangeByType,
            SortKey::Size => Str::ColumnSize,
            SortKey::Modified => Str::ColumnModified,
            SortKey::Unsorted => Str::MenuViewArangeNoSort,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    Name,
    Size,
    Modified,
    Created,
    Comment,
    Folders,
    Files,
    PackedSize,
    Attributes,
    Crc,
    Encrypted,
    Method,
    Block,
}

impl Column {
    pub const ALL: [Column; 7] = [
        Column::Name,
        Column::Size,
        Column::Modified,
        Column::Created,
        Column::Comment,
        Column::Folders,
        Column::Files,
    ];

    pub const EXTRA: [Column; 6] = [
        Column::PackedSize,
        Column::Attributes,
        Column::Crc,
        Column::Encrypted,
        Column::Method,
        Column::Block,
    ];

    pub const ARCHIVE: [Column; 9] = [
        Column::Name,
        Column::Size,
        Column::PackedSize,
        Column::Modified,
        Column::Attributes,
        Column::Crc,
        Column::Encrypted,
        Column::Method,
        Column::Block,
    ];

    pub fn header(self) -> Str {
        match self {
            Column::Name => Str::ColumnName,
            Column::Size => Str::ColumnSize,
            Column::Modified => Str::ColumnModified,
            Column::Created => Str::ColumnCreated,
            Column::Comment => Str::ColumnComment,
            Column::Folders => Str::ColumnFolders,
            Column::Files => Str::ColumnFiles,
            Column::PackedSize => Str::RowPackedSize,
            Column::Attributes => Str::RowAttributes,
            Column::Crc => Str::MenuCrc,
            Column::Encrypted => Str::ColumnEncrypted,
            Column::Method => Str::ColumnMethod,
            Column::Block => Str::ColumnBlock,
        }
    }

    pub fn sort_key(self) -> Option<SortKey> {
        match self {
            Column::Name => Some(SortKey::Name),
            Column::Size => Some(SortKey::Size),
            Column::Modified => Some(SortKey::Modified),
            _ => None,
        }
    }
}

pub fn column_value(entry: &FsEntry, column: Column, time: TimeDisplay) -> String {
    match column {
        Column::Name => entry.name.clone(),
        Column::Size => entry.size.map(format_size).unwrap_or_default(),
        Column::Modified => entry
            .modified
            .map(|secs| format_time(secs, time))
            .unwrap_or_default(),
        Column::Created => entry
            .created
            .map(|secs| format_time(secs, time))
            .unwrap_or_default(),
        Column::Comment => String::new(),
        Column::Folders => entry
            .folders
            .map(|count| count.to_string())
            .unwrap_or_default(),
        Column::Files => entry
            .files
            .map(|count| count.to_string())
            .unwrap_or_default(),
        Column::PackedSize => entry
            .archive
            .as_ref()
            .and_then(|meta| meta.packed_size.map(format_size))
            .unwrap_or_default(),
        Column::Attributes => entry
            .archive
            .as_ref()
            .and_then(|meta| meta.attributes.clone())
            .unwrap_or_default(),
        Column::Crc => entry
            .archive
            .as_ref()
            .and_then(|meta| meta.crc.clone())
            .unwrap_or_default(),
        Column::Encrypted => entry
            .archive
            .as_ref()
            .and_then(|meta| meta.encrypted.clone())
            .unwrap_or_default(),
        Column::Method => entry
            .archive
            .as_ref()
            .and_then(|meta| meta.method.clone())
            .unwrap_or_default(),
        Column::Block => entry
            .archive
            .as_ref()
            .and_then(|meta| meta.block.clone())
            .unwrap_or_default(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColumnVisibility {
    pub name: bool,
    pub size: bool,
    pub modified: bool,
    pub created: bool,
    pub comment: bool,
    pub folders: bool,
    pub files: bool,
    pub packed_size: bool,
    pub attributes: bool,
    pub crc: bool,
    pub encrypted: bool,
    pub method: bool,
    pub block: bool,
}

impl Default for ColumnVisibility {
    fn default() -> Self {
        Self {
            name: true,
            size: true,
            modified: true,
            created: true,
            comment: true,
            folders: true,
            files: true,
            packed_size: true,
            attributes: true,
            crc: true,
            encrypted: true,
            method: true,
            block: true,
        }
    }
}

impl ColumnVisibility {
    pub fn visible(self, column: Column) -> bool {
        match column {
            Column::Name => self.name,
            Column::Size => self.size,
            Column::Modified => self.modified,
            Column::Created => self.created,
            Column::Comment => self.comment,
            Column::Folders => self.folders,
            Column::Files => self.files,
            Column::PackedSize => self.packed_size,
            Column::Attributes => self.attributes,
            Column::Crc => self.crc,
            Column::Encrypted => self.encrypted,
            Column::Method => self.method,
            Column::Block => self.block,
        }
    }

    pub fn toggle(&mut self, column: Column) {
        match column {
            Column::Name => {}
            Column::Size => self.size = !self.size,
            Column::Modified => self.modified = !self.modified,
            Column::Created => self.created = !self.created,
            Column::Comment => self.comment = !self.comment,
            Column::Folders => self.folders = !self.folders,
            Column::Files => self.files = !self.files,
            Column::PackedSize => self.packed_size = !self.packed_size,
            Column::Attributes => self.attributes = !self.attributes,
            Column::Crc => self.crc = !self.crc,
            Column::Encrypted => self.encrypted = !self.encrypted,
            Column::Method => self.method = !self.method,
            Column::Block => self.block = !self.block,
        }
    }

    pub fn columns(self) -> Vec<Column> {
        Column::ALL
            .into_iter()
            .filter(|column| self.visible(*column))
            .collect()
    }

    pub fn archive_columns(self) -> Vec<Column> {
        Column::ARCHIVE
            .into_iter()
            .filter(|column| self.visible(*column))
            .collect()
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

pub fn is_hidden_name(name: &str) -> bool {
    name.starts_with('.') && name != "." && name != ".."
}

pub fn visible_entries(entries: &[FsEntry], show_hidden: bool) -> Vec<FsEntry> {
    if show_hidden {
        return entries.to_vec();
    }
    entries
        .iter()
        .filter(|entry| !is_hidden_name(&entry.name))
        .cloned()
        .collect()
}

pub fn sorted_entries(entries: &[FsEntry], sort: SortState) -> Vec<FsEntry> {
    let mut sorted = entries.to_vec();
    if sort.key == SortKey::Unsorted {
        return sorted;
    }
    sorted.sort_by(|a, b| {
        let dirs_first = b.is_dir.cmp(&a.is_dir);
        let mut rest = match sort.key {
            SortKey::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            SortKey::Type => a
                .name
                .rsplit_once('.')
                .map(|(_, extension)| extension.to_lowercase())
                .unwrap_or_default()
                .cmp(
                    &b.name
                        .rsplit_once('.')
                        .map(|(_, extension)| extension.to_lowercase())
                        .unwrap_or_default(),
                )
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            SortKey::Size => a
                .size
                .cmp(&b.size)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            SortKey::Modified => a
                .modified
                .cmp(&b.modified)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            SortKey::Unsorted => std::cmp::Ordering::Equal,
        };
        if !sort.ascending {
            rest = rest.reverse();
        }
        dirs_first.then(rest)
    });
    sorted
}

pub fn apply_sort(sort: &mut SortState, key: SortKey) {
    if key == sort.key {
        sort.ascending = !sort.ascending;
    } else {
        sort.key = key;
        sort.ascending = !matches!(key, SortKey::Size | SortKey::Modified);
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Selection {
    pub selected: BTreeSet<String>,
    pub anchor: Option<String>,
    pub focused_row: Option<String>,
}

impl Selection {
    pub fn select_row(&mut self, rows: &[FsEntry], name: &str, ctrl: bool, shift: bool) {
        if name == PARENT_NAME {
            self.anchor = Some(PARENT_NAME.to_owned());
            self.focused_row = Some(PARENT_NAME.to_owned());
            return;
        }
        if shift {
            let Some(anchor) = self.anchor.clone() else {
                return;
            };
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

    pub fn select_all(&mut self, entries: &[FsEntry]) {
        self.selected = entries.iter().map(|e| e.name.clone()).collect();
    }

    pub fn invert(&mut self, entries: &[FsEntry]) {
        let all: Vec<String> = entries.iter().map(|e| e.name.clone()).collect();
        self.selected = all
            .into_iter()
            .filter(|name| !self.selected.contains(name))
            .collect();
    }

    pub fn clear(&mut self) {
        self.selected.clear();
        self.anchor = None;
        self.focused_row = None;
    }

    pub fn operated_names(&self) -> Vec<String> {
        if self.selected.is_empty() {
            self.focused_row
                .iter()
                .filter(|name| *name != PARENT_NAME)
                .cloned()
                .collect()
        } else {
            self.selected
                .iter()
                .filter(|name| *name != PARENT_NAME)
                .cloned()
                .collect()
        }
    }

    pub fn info_target(&self) -> Option<String> {
        if self.selected.is_empty() {
            self.focused_row.clone().filter(|name| name != PARENT_NAME)
        } else if self.selected.len() == 1 {
            self.selected.iter().next().cloned()
        } else {
            None
        }
    }
}

pub fn wildcard_matches(mask: &str, name: &str) -> bool {
    let pattern: Vec<char> = mask.to_ascii_lowercase().chars().collect();
    let value: Vec<char> = name.to_ascii_lowercase().chars().collect();
    let (mut p, mut v) = (0usize, 0usize);
    let (mut star, mut mark) = (None, 0usize);
    while v < value.len() {
        if p < pattern.len() && (pattern[p] == '?' || pattern[p] == value[v]) {
            p += 1;
            v += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            star = Some(p);
            mark = v;
            p += 1;
        } else if let Some(index) = star {
            p = index + 1;
            mark += 1;
            v = mark;
        } else {
            return false;
        }
    }
    while p < pattern.len() && pattern[p] == '*' {
        p += 1;
    }
    p == pattern.len()
}

pub fn select_by_mask(entries: &[FsEntry], mask: &str, select: bool, selection: &mut Selection) {
    for entry in entries {
        if entry.name != PARENT_NAME && wildcard_matches(mask, &entry.name) {
            set_selected(selection, &entry.name, select);
        }
    }
}

pub fn select_by_type(
    entries: &[FsEntry],
    focused_name: &str,
    select: bool,
    selection: &mut Selection,
) {
    let Some(focused) = entries.iter().find(|entry| entry.name == focused_name) else {
        return;
    };
    let extension = if focused.is_dir {
        None
    } else {
        focused
            .name
            .rfind('.')
            .filter(|index| *index > 0)
            .map(|index| focused.name[index..].to_ascii_lowercase())
    };
    for entry in entries {
        let matches = if focused.is_dir {
            entry.is_dir
        } else if !entry.is_dir {
            match &extension {
                Some(extension) => entry
                    .name
                    .rfind('.')
                    .filter(|index| *index > 0)
                    .is_some_and(|index| entry.name[index..].eq_ignore_ascii_case(extension)),
                None => entry.name.rfind('.').is_none(),
            }
        } else {
            false
        };
        if matches {
            set_selected(selection, &entry.name, select);
        }
    }
}

pub fn move_focus(rows: &[FsEntry], delta: isize, shift: bool, selection: &mut Selection) {
    let current = selection
        .focused_row
        .as_deref()
        .and_then(|name| rows.iter().position(|row| row.name == name))
        .unwrap_or(0);
    let next = (current as isize + delta).clamp(0, rows.len().saturating_sub(1) as isize) as usize;
    let Some(name) = rows.get(next).map(|row| row.name.clone()) else {
        return;
    };
    if shift && name != PARENT_NAME {
        set_selected(selection, &name, !selection.selected.contains(&name));
    }
    selection.focused_row = Some(name);
}

fn set_selected(selection: &mut Selection, name: &str, select: bool) {
    if select {
        selection.selected.insert(name.to_owned());
    } else {
        selection.selected.remove(name);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimeDisplay {
    Day,
    #[default]
    Minute,
    Second,
}

pub fn format_time(secs: u64, level: TimeDisplay) -> String {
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
    let date = format!("{year:04}-{month:02}-{day:02}");
    match level {
        TimeDisplay::Day => date,
        TimeDisplay::Minute => format!("{date} {hour:02}:{minute:02}"),
        TimeDisplay::Second => format!("{date} {hour:02}:{minute:02}:{second:02}"),
    }
}

pub fn format_modified(secs: u64) -> String {
    format_time(secs, TimeDisplay::Minute)
}

pub fn format_size(value: u64) -> String {
    let digits = value.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(' ');
        }
        grouped.push(digit);
    }
    grouped
}

pub fn archive_entry_to_fs(entry: &Entry) -> FsEntry {
    FsEntry {
        name: entry.path.clone(),
        is_dir: entry.is_dir(),
        size: entry.size,
        modified: entry.modified.as_deref().and_then(slt_timestamp),
        created: None,
        folders: None,
        files: None,
        archive: Some(ArchiveMeta {
            packed_size: entry.packed_size,
            attributes: entry.attributes.clone(),
            crc: entry.crc.clone(),
            encrypted: entry.encrypted.clone(),
            method: entry.method.clone(),
            block: entry.block.clone(),
        }),
    }
}

pub fn archive_folder_size(entries: &[Entry], parent: &str) -> Option<u64> {
    let prefix = if parent.is_empty() {
        String::new()
    } else {
        format!("{parent}/")
    };
    Some(
        entries
            .iter()
            .filter(|entry| !entry.is_dir())
            .filter(|entry| entry.path.starts_with(&prefix))
            .filter_map(|entry| entry.size)
            .sum(),
    )
}

pub fn archive_child_counts(entries: &[Entry], parent: &str) -> (Option<usize>, Option<usize>) {
    let children = child_entries(entries, parent);
    let folders = children.iter().filter(|child| child.is_dir()).count();
    (Some(folders), Some(children.len() - folders))
}

pub fn virtual_display(logical: &str, inner: &str) -> String {
    if inner.is_empty() {
        logical.to_owned()
    } else {
        format!("{logical}/{inner}")
    }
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyInfo {
    pub folders: usize,
    pub files: usize,
    pub size: Option<u64>,
    pub path: String,
    pub names: Vec<String>,
}

pub fn copy_info(entries: &[FsEntry], path: &str, sources: &[String]) -> CopyInfo {
    let mut folders = 0usize;
    let mut files = 0usize;
    let mut size = 0u64;
    let mut size_known = true;
    let mut names = Vec::new();
    for name in sources {
        let mut displayed = name.clone();
        if let Some(entry) = entries.iter().find(|entry| &entry.name == name) {
            if entry.is_dir {
                folders += 1;
                displayed.push('/');
            } else {
                files += 1;
                match entry.size {
                    Some(entry_size) => size += entry_size,
                    None => size_known = false,
                }
            }
        }
        names.push(displayed);
    }
    CopyInfo {
        folders,
        files,
        size: (files > 0 && size_known).then_some(size),
        path: path.to_owned(),
        names,
    }
}

pub fn validate_folder_name(name: &str) -> Result<(), Str> {
    if name.is_empty() {
        return Err(Str::EnterFolderName);
    }
    if name == "." || name == ".." || name.contains('/') || name.contains('\\') {
        return Err(Str::InvalidFolderName);
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InfoValue {
    Key(Str),
    Text(String),
}

pub fn archive_info_rows(full_path: &str, name: &str, entry: &Entry) -> Vec<(Str, InfoValue)> {
    let mut rows = vec![
        (Str::RowName, InfoValue::Text(name.to_owned())),
        (Str::RowPath, InfoValue::Text(full_path.to_owned())),
    ];
    if let Some(size) = entry.size {
        rows.push((Str::RowSize, InfoValue::Text(size.to_string())));
    }
    if let Some(packed_size) = entry.packed_size {
        rows.push((Str::RowPackedSize, InfoValue::Text(packed_size.to_string())));
    }
    if let Some(attributes) = &entry.attributes {
        rows.push((Str::RowAttributes, InfoValue::Text(attributes.clone())));
    }
    if let Some(modified) = &entry.modified {
        rows.push((Str::RowModified, InfoValue::Text(modified.clone())));
    }
    rows
}

pub fn file_info_rows(info: &FileInfo) -> Vec<(Str, InfoValue)> {
    let mut rows = vec![
        (Str::RowName, InfoValue::Text(info.name.clone())),
        (Str::RowPath, InfoValue::Text(info.path.clone())),
        (
            Str::RowType,
            InfoValue::Key(if info.is_dir {
                Str::TypeFolder
            } else {
                Str::TypeFile
            }),
        ),
    ];
    if let Some(size) = info.size {
        rows.push((Str::RowSize, InfoValue::Text(size.to_string())));
    }
    if let Some(modified) = info.modified {
        rows.push((Str::RowModified, InfoValue::Text(format_modified(modified))));
    }
    if let Some(created) = info.created {
        rows.push((Str::RowCreated, InfoValue::Text(format_modified(created))));
    }
    if let Some(accessed) = info.accessed {
        rows.push((Str::RowAccessed, InfoValue::Text(format_modified(accessed))));
    }
    rows.push((Str::RowAttributes, InfoValue::Text(info.attributes.clone())));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{parse_slt, slt_timestamp};

    const FIXTURE: &str = include_str!("../../../tests/fixtures/sample.slt.txt");

    fn entry(name: &str, is_dir: bool, size: Option<u64>, modified: Option<u64>) -> FsEntry {
        FsEntry {
            name: name.to_owned(),
            is_dir,
            size,
            modified,
            created: None,
            folders: None,
            files: None,
            archive: None,
        }
    }

    fn names(entries: &[FsEntry]) -> Vec<&str> {
        entries.iter().map(|entry| entry.name.as_str()).collect()
    }

    fn sorted_rows() -> Vec<FsEntry> {
        sorted_entries(
            &[
                entry("sub", true, None, Some(400)),
                entry("zdir", true, None, Some(100)),
                entry("Alpha.txt", false, Some(100), Some(200)),
                entry("beta.txt", false, Some(50), Some(300)),
                entry("middle.txt", false, Some(75), Some(250)),
            ],
            SortState::default(),
        )
    }

    #[test]
    fn hidden_dot_entries_are_excluded_until_the_toggle_is_on() {
        let entries = [
            entry(".env", false, Some(3), None),
            entry(".config", true, None, None),
            entry("visible.txt", false, Some(1), None),
            entry("notes.md", false, Some(2), None),
        ];
        assert_eq!(
            names(&visible_entries(&entries, false)),
            ["visible.txt", "notes.md"]
        );
        assert_eq!(
            names(&visible_entries(&entries, true)),
            [".env", ".config", "visible.txt", "notes.md"]
        );
    }

    #[test]
    fn hidden_name_predicate_keeps_parent_rows_and_dots_inside_names() {
        assert!(is_hidden_name(".secret"));
        assert!(is_hidden_name(".hidden_dir"));
        assert!(!is_hidden_name(".."));
        assert!(!is_hidden_name("."));
        assert!(!is_hidden_name("a.b"));
        assert!(!is_hidden_name("visible"));
    }

    #[test]
    fn sorted_entries_keep_directories_before_files_regardless_of_name() {
        let sorted = sorted_entries(
            &[
                entry("z.txt", false, Some(1), None),
                entry("a_dir", true, None, None),
            ],
            SortState::default(),
        );
        assert_eq!(names(&sorted), ["a_dir", "z.txt"]);
    }

    #[test]
    fn sorted_entries_compare_names_case_insensitively() {
        let sorted = sorted_entries(
            &[
                entry("beta.txt", false, None, None),
                entry("Alpha.txt", false, None, None),
                entry("gamma.txt", false, None, None),
            ],
            SortState::default(),
        );
        assert_eq!(names(&sorted), ["Alpha.txt", "beta.txt", "gamma.txt"]);
    }

    #[test]
    fn sorted_entries_order_by_size_and_then_by_name() {
        let sorted = sorted_entries(
            &[
                entry("b", false, Some(10), None),
                entry("a", false, Some(10), None),
                entry("c", false, Some(5), None),
            ],
            SortState {
                key: SortKey::Size,
                ascending: true,
            },
        );
        assert_eq!(names(&sorted), ["c", "a", "b"]);
    }

    #[test]
    fn sorted_entries_order_by_modified_and_then_by_name() {
        let sorted = sorted_entries(
            &[
                entry("b", false, None, Some(20)),
                entry("a", false, None, Some(20)),
                entry("c", false, None, Some(10)),
            ],
            SortState {
                key: SortKey::Modified,
                ascending: true,
            },
        );
        assert_eq!(names(&sorted), ["c", "a", "b"]);
    }

    #[test]
    fn sorted_entries_reverse_ties_with_the_descending_flag() {
        let sorted = sorted_entries(
            &[
                entry("a", false, Some(10), Some(20)),
                entry("b", false, Some(10), Some(20)),
                entry("dir", true, None, None),
            ],
            SortState {
                key: SortKey::Size,
                ascending: false,
            },
        );
        assert_eq!(names(&sorted), ["dir", "b", "a"]);
        let sorted = sorted_entries(
            &[
                entry("a", false, Some(10), Some(20)),
                entry("b", false, Some(10), Some(20)),
            ],
            SortState {
                key: SortKey::Modified,
                ascending: false,
            },
        );
        assert_eq!(names(&sorted), ["b", "a"]);
    }

    #[test]
    fn sorted_entries_order_by_extension_for_the_type_sort_key() {
        let sorted = sorted_entries(
            &[
                entry("beta.txt", false, None, None),
                entry("alpha.7z", false, None, None),
                entry("sub", true, None, None),
                entry("readme", false, None, None),
                entry("gamma.TXT", false, None, None),
            ],
            SortState {
                key: SortKey::Type,
                ascending: true,
            },
        );
        assert_eq!(
            names(&sorted),
            ["sub", "readme", "alpha.7z", "beta.txt", "gamma.TXT"]
        );
        let mut sort = SortState::default();
        apply_sort(&mut sort, SortKey::Type);
        assert!(sort.ascending);
        apply_sort(&mut sort, SortKey::Type);
        assert!(!sort.ascending);
    }

    #[test]
    fn sorted_entries_keep_input_order_for_the_unsorted_sort_key() {
        let entries = [
            entry("zeta.txt", false, Some(3), Some(1)),
            entry("dir", true, None, None),
            entry("alpha.txt", false, Some(1), Some(9)),
        ];
        let sorted = sorted_entries(
            &entries,
            SortState {
                key: SortKey::Unsorted,
                ascending: true,
            },
        );
        assert_eq!(names(&sorted), ["zeta.txt", "dir", "alpha.txt"]);
    }

    #[test]
    fn seven_upstream_columns_are_visible_by_default_and_hide_independently() {
        let mut columns = ColumnVisibility::default();
        let all = [
            Column::Name,
            Column::Size,
            Column::Modified,
            Column::Created,
            Column::Comment,
            Column::Folders,
            Column::Files,
        ];
        assert_eq!(columns.columns(), all);
        columns.toggle(Column::Name);
        assert!(columns.visible(Column::Name));
        assert_eq!(columns.columns(), all);
        for column in all.into_iter().skip(1) {
            columns.toggle(column);
            assert!(!columns.visible(column));
            assert_eq!(columns.columns().len(), all.len() - 1);
            assert!(!columns.columns().contains(&column));
            columns.toggle(column);
            assert!(columns.visible(column));
            assert_eq!(columns.columns(), all);
        }
    }

    #[test]
    fn apply_sort_starts_name_ascending_and_size_or_modified_descending() {
        let mut sort = SortState::default();
        assert_eq!(sort.key, SortKey::Name);
        assert!(sort.ascending);
        apply_sort(&mut sort, SortKey::Size);
        assert_eq!(
            sort,
            SortState {
                key: SortKey::Size,
                ascending: false
            }
        );
        let mut sort = SortState::default();
        apply_sort(&mut sort, SortKey::Modified);
        assert!(!sort.ascending);
    }

    #[test]
    fn apply_sort_toggles_a_reclick_and_resets_on_a_new_key() {
        let mut sort = SortState::default();
        apply_sort(&mut sort, SortKey::Size);
        apply_sort(&mut sort, SortKey::Size);
        assert!(sort.ascending);
        apply_sort(&mut sort, SortKey::Name);
        assert_eq!(sort.key, SortKey::Name);
        assert!(sort.ascending);
        apply_sort(&mut sort, SortKey::Modified);
        apply_sort(&mut sort, SortKey::Name);
        assert!(sort.ascending);
    }

    #[test]
    fn select_row_click_replaces_the_selection_and_sets_the_anchor() {
        let rows = sorted_rows();
        let mut selection = Selection::default();
        selection.select_row(&rows, "beta.txt", false, false);
        assert_eq!(selection.selected, BTreeSet::from(["beta.txt".to_owned()]));
        assert_eq!(selection.anchor.as_deref(), Some("beta.txt"));
        assert_eq!(selection.focused_row.as_deref(), Some("beta.txt"));
        selection.select_row(&rows, "sub", false, false);
        assert_eq!(selection.selected, BTreeSet::from(["sub".to_owned()]));
        assert_eq!(selection.anchor.as_deref(), Some("sub"));
    }

    #[test]
    fn select_row_ctrl_click_toggles_without_losing_the_rest() {
        let rows = sorted_rows();
        let mut selection = Selection::default();
        selection.select_row(&rows, "Alpha.txt", false, false);
        selection.select_row(&rows, "beta.txt", true, false);
        assert_eq!(
            selection.selected,
            BTreeSet::from(["Alpha.txt".to_owned(), "beta.txt".to_owned()])
        );
        selection.select_row(&rows, "beta.txt", true, false);
        assert_eq!(selection.selected, BTreeSet::from(["Alpha.txt".to_owned()]));
    }

    #[test]
    fn select_row_shift_click_selects_the_sorted_range_without_the_parent() {
        let mut rows = sorted_rows();
        rows.insert(0, entry("..", true, None, None));
        let mut selection = Selection::default();
        selection.select_row(&rows, "Alpha.txt", false, false);
        selection.select_row(&rows, "middle.txt", false, true);
        assert_eq!(
            selection.selected,
            BTreeSet::from([
                "Alpha.txt".to_owned(),
                "beta.txt".to_owned(),
                "middle.txt".to_owned()
            ])
        );
        selection.select_row(&rows, "..", false, true);
        assert_eq!(selection.anchor.as_deref(), Some(".."));
        assert_eq!(selection.focused_row.as_deref(), Some(".."));
        selection.select_row(&rows, "Alpha.txt", false, false);
        selection.select_row(&rows, "sub", false, true);
        assert!(!selection.selected.contains(".."));
        assert!(selection.selected.contains("sub"));
        assert!(selection.selected.contains("zdir"));
    }

    #[test]
    fn select_row_ignores_shift_click_without_an_anchor() {
        let rows = sorted_rows();
        let mut selection = Selection::default();
        selection.select_row(&rows, "beta.txt", false, true);
        assert!(selection.selected.is_empty());
        assert!(selection.focused_row.is_none());
    }

    #[test]
    fn select_row_on_the_parent_only_moves_the_focus() {
        let rows = sorted_rows();
        let mut selection = Selection::default();
        selection.select_row(&rows, "..", false, false);
        assert!(selection.selected.is_empty());
        assert_eq!(selection.anchor.as_deref(), Some(".."));
        assert_eq!(selection.focused_row.as_deref(), Some(".."));
    }

    #[test]
    fn select_all_and_invert_use_only_real_entries() {
        let entries = [
            entry("sub", true, None, None),
            entry("a.txt", false, Some(1), None),
        ];
        let mut selection = Selection::default();
        selection.select_all(&entries);
        assert_eq!(
            selection.selected,
            BTreeSet::from(["sub".to_owned(), "a.txt".to_owned()])
        );
        selection.invert(&entries);
        assert!(selection.selected.is_empty());
        selection.select_row(
            &sorted_entries(&entries, SortState::default()),
            "a.txt",
            false,
            false,
        );
        selection.invert(&entries);
        assert_eq!(selection.selected, BTreeSet::from(["sub".to_owned()]));
    }

    #[test]
    fn operated_names_prefer_the_selection_and_fall_back_to_the_focused_row() {
        let mut selection = Selection {
            focused_row: Some("focused".to_owned()),
            ..Selection::default()
        };
        assert_eq!(selection.operated_names(), ["focused"]);
        selection.selected.insert("one".to_owned());
        selection.selected.insert("two".to_owned());
        assert_eq!(selection.operated_names(), ["one", "two"]);
        selection.selected.clear();
        selection.focused_row = Some(PARENT_NAME.to_owned());
        assert!(selection.operated_names().is_empty());
    }

    #[test]
    fn operated_names_and_info_target_never_return_the_parent() {
        let mut selection = Selection {
            focused_row: Some(PARENT_NAME.to_owned()),
            ..Selection::default()
        };
        assert!(selection.operated_names().is_empty());
        assert_eq!(selection.info_target(), None);
        selection.selected.insert(PARENT_NAME.to_owned());
        selection.selected.insert("one".to_owned());
        assert_eq!(selection.operated_names(), ["one"]);
        selection.selected.remove("one");
        assert_eq!(selection.info_target(), Some(PARENT_NAME.to_owned()));
    }

    #[test]
    fn info_target_requires_exactly_one_selected_item() {
        let mut selection = Selection {
            focused_row: Some("focused".to_owned()),
            ..Selection::default()
        };
        assert_eq!(selection.info_target(), Some("focused".to_owned()));
        selection.selected.insert("one".to_owned());
        selection.selected.insert("two".to_owned());
        assert_eq!(selection.info_target(), None);
        selection.selected.remove("two");
        assert_eq!(selection.info_target(), Some("one".to_owned()));
    }

    #[test]
    fn panel_tree_reveal_expands_ancestors_and_requests_each_only_once() {
        let mut tree = PanelTree::default();
        assert_eq!(tree.reveal("/a/b/c"), ["/", "/a", "/a/b"]);
        assert!(tree.expanded.contains("/a/b"));
        assert!(!tree.expanded.contains("/a/b/c"));
        tree.pending.insert("/".to_owned());
        assert_eq!(tree.reveal("/a/b/c"), ["/a", "/a/b"]);
        tree.apply_children("/a", vec!["/a/b".to_owned()]);
        assert_eq!(tree.reveal("/a/b/c"), ["/a/b"]);
    }

    #[test]
    fn panel_tree_toggle_collapses_and_reopens_without_a_cached_request() {
        let mut tree = PanelTree::default();
        tree.reveal("/a/b/c");
        assert!(!tree.toggle("/a/b"));
        assert!(!tree.expanded.contains("/a/b"));
        tree.apply_children("/a/b", vec!["/a/b/c".to_owned()]);
        assert!(!tree.toggle("/a/b"));
        assert!(!tree.toggle("/a/b"));
    }

    #[test]
    fn panel_tree_toggle_reopens_a_failed_node() {
        let mut tree = PanelTree::default();
        tree.reveal("/a/b/c");
        tree.fail("/a/b");
        assert!(tree.failed.contains("/a/b"));
        assert!(!tree.expanded.contains("/a/b"));
        assert!(tree.toggle("/a/b"));
        assert!(tree.failed.is_empty());
    }

    #[test]
    fn panel_tree_apply_children_sorts_dedups_and_clears_pending() {
        let mut tree = PanelTree::default();
        tree.pending.insert("/a".to_owned());
        tree.failed.insert("/a".to_owned());
        tree.apply_children(
            "/a",
            vec![
                "/a/b".to_owned(),
                "/a/A".to_owned(),
                "/a/a".to_owned(),
                "/a/b".to_owned(),
            ],
        );
        assert_eq!(
            tree.loaded.get("/a"),
            Some(&vec![
                "/a/A".to_owned(),
                "/a/a".to_owned(),
                "/a/b".to_owned()
            ])
        );
        assert!(tree.pending.is_empty());
        assert!(tree.failed.is_empty());
    }

    #[test]
    fn panel_tree_fail_marks_the_node_and_clears_pending() {
        let mut tree = PanelTree::default();
        tree.reveal("/a/b");
        tree.pending.insert("/a".to_owned());
        tree.fail("/a");
        assert!(tree.failed.contains("/a"));
        assert!(!tree.pending.contains("/a"));
        assert!(!tree.expanded.contains("/a"));
    }

    #[test]
    fn time_display_formats_upstream_levels_parity_m_view_time_parity_m_view_time_popup() {
        let seconds = slt_timestamp("2026-12-08 10:56:26").expect("fixture timestamp");
        assert_eq!(format_time(seconds, TimeDisplay::Day), "2026-12-08");
        assert_eq!(
            format_time(seconds, TimeDisplay::Minute),
            "2026-12-08 10:56"
        );
        assert_eq!(
            format_time(seconds, TimeDisplay::Second),
            "2026-12-08 10:56:26"
        );
        assert_eq!(
            format_modified(seconds),
            format_time(seconds, TimeDisplay::Minute)
        );
    }

    #[test]
    fn format_modified_round_trips_the_fixture_timestamps_at_minute_precision() {
        let modified: Vec<String> = parse_slt(FIXTURE)
            .into_iter()
            .filter_map(|entry| entry.modified)
            .collect();
        assert!(!modified.is_empty());
        for value in modified {
            let seconds = slt_timestamp(&value).expect("fixture timestamp");
            let formatted = format_modified(seconds);
            assert_eq!(formatted, "2026-12-08 10:56");
            assert!(!formatted.contains('.'));
            assert_eq!(
                slt_timestamp(&format!("{formatted}:00")),
                Some(seconds - seconds % 60)
            );
        }
    }

    #[test]
    fn time_display_defaults_to_the_upstream_minute_level() {
        assert_eq!(TimeDisplay::default(), TimeDisplay::Minute);
        let seconds = slt_timestamp("2026-12-08 10:56:26").expect("fixture timestamp");
        assert_eq!(format_modified(seconds), "2026-12-08 10:56");
    }

    #[test]
    fn format_size_groups_thousands_with_spaces() {
        assert_eq!(format_size(0), "0");
        assert_eq!(format_size(999), "999");
        assert_eq!(format_size(2_048), "2 048");
        assert_eq!(format_size(123_456), "123 456");
        assert_eq!(format_size(1_234_567_890), "1 234 567 890");
    }

    #[test]
    fn column_values_group_sizes_and_format_minutes() {
        let stamp = slt_timestamp("2026-12-08 10:56:26").expect("fixture timestamp");
        let row = entry("a.txt", false, Some(2_048), Some(stamp));
        assert_eq!(
            column_value(&row, Column::Size, TimeDisplay::Minute),
            "2 048"
        );
        assert_eq!(
            column_value(&row, Column::Modified, TimeDisplay::Minute),
            "2026-12-08 10:56"
        );
        assert_eq!(column_value(&row, Column::Created, TimeDisplay::Minute), "");
    }

    #[test]
    fn archive_column_headers_name_the_slt_property_captions() {
        assert_eq!(Column::PackedSize.header(), Str::RowPackedSize);
        assert_eq!(Column::Attributes.header(), Str::RowAttributes);
        assert_eq!(Column::Crc.header(), Str::MenuCrc);
        assert_eq!(Column::Encrypted.header(), Str::ColumnEncrypted);
        assert_eq!(Column::Method.header(), Str::ColumnMethod);
        assert_eq!(Column::Block.header(), Str::ColumnBlock);
        assert_eq!(Str::ColumnEncrypted.text(crate::Locale::En), "Encrypted");
        assert_eq!(Str::ColumnMethod.text(crate::Locale::En), "Method");
        assert_eq!(Str::ColumnBlock.text(crate::Locale::En), "Block");
    }

    #[test]
    fn archive_column_values_render_the_slt_metadata() {
        let row = FsEntry {
            archive: Some(ArchiveMeta {
                packed_size: Some(58),
                attributes: Some("A -rw-r--r--".to_owned()),
                crc: Some("DBF51FFF".to_owned()),
                encrypted: Some("-".to_owned()),
                method: Some("LZMA2:12".to_owned()),
                block: Some("0".to_owned()),
            }),
            ..entry("hello.txt", false, Some(23), None)
        };
        let time = TimeDisplay::Minute;
        assert_eq!(column_value(&row, Column::PackedSize, time), "58");
        assert_eq!(column_value(&row, Column::Attributes, time), "A -rw-r--r--");
        assert_eq!(column_value(&row, Column::Crc, time), "DBF51FFF");
        assert_eq!(column_value(&row, Column::Encrypted, time), "-");
        assert_eq!(column_value(&row, Column::Method, time), "LZMA2:12");
        assert_eq!(column_value(&row, Column::Block, time), "0");
        let plain = entry("local.txt", false, Some(1), None);
        for column in [
            Column::PackedSize,
            Column::Attributes,
            Column::Crc,
            Column::Encrypted,
            Column::Method,
            Column::Block,
        ] {
            assert_eq!(column_value(&plain, column, time), "");
        }
    }

    #[test]
    fn archive_folder_size_sums_every_descendant_file() {
        let entries = parse_slt(FIXTURE);
        assert_eq!(archive_folder_size(&entries, ""), Some(54));
        assert_eq!(archive_folder_size(&entries, "dir"), Some(7));
        assert_eq!(archive_folder_size(&entries, "empty"), Some(0));
    }

    #[test]
    fn archive_and_filesystem_columns_stay_distinct() {
        assert_eq!(
            Column::ARCHIVE.map(|column| column.header().text(crate::Locale::En)),
            [
                "Name",
                "Size",
                "Packed Size",
                "Modified",
                "Attributes",
                "CRC",
                "Encrypted",
                "Method",
                "Block"
            ]
        );
        let columns = ColumnVisibility::default();
        assert_eq!(columns.columns(), Column::ALL.to_vec());
        assert_eq!(columns.archive_columns(), Column::ARCHIVE.to_vec());
    }

    #[test]
    fn archive_entry_to_fs_maps_name_directory_size_and_timestamp() {
        let source = crate::Entry {
            path: "dir".to_owned(),
            size: Some(0),
            packed_size: None,
            attributes: Some("D".to_owned()),
            modified: Some("2026-12-08 10:56:26".to_owned()),
            ..crate::Entry::default()
        };
        let expected = FsEntry {
            archive: Some(ArchiveMeta {
                attributes: Some("D".to_owned()),
                ..ArchiveMeta::default()
            }),
            ..entry("dir", true, Some(0), slt_timestamp("2026-12-08 10:56:26"))
        };
        assert_eq!(archive_entry_to_fs(&source), expected);
    }

    #[test]
    fn path_helpers_join_parent_and_list_ancestors() {
        assert_eq!(
            child_path("/fake/root", "sub/file.txt"),
            Path::new("/fake/root")
                .join("sub/file.txt")
                .display()
                .to_string()
        );
        assert_eq!(parent_path("/fake/root/sub"), Some("/fake/root".to_owned()));
        assert_eq!(parent_path("/"), None);
        assert_eq!(ancestor_paths("/fake/root"), ["/", "/fake", "/fake/root"]);
    }

    #[test]
    fn tree_node_name_and_virtual_display_handle_roots_and_empty_inner() {
        assert_eq!(tree_node_name("/fake/root"), "root");
        assert_eq!(tree_node_name("/"), "/");
        assert_eq!(virtual_display("/fake/a.7z", ""), "/fake/a.7z");
        assert_eq!(
            virtual_display("/fake/a.7z", "sub/dir"),
            "/fake/a.7z/sub/dir"
        );
    }

    #[test]
    fn copy_info_counts_folders_files_and_known_sizes() {
        let entries = [
            entry("sub", true, None, None),
            entry("a.txt", false, Some(10), None),
        ];
        assert_eq!(
            copy_info(
                &entries,
                "/fake/root",
                &["sub".to_owned(), "a.txt".to_owned()]
            ),
            CopyInfo {
                folders: 1,
                files: 1,
                size: Some(10),
                path: "/fake/root".to_owned(),
                names: vec!["sub/".to_owned(), "a.txt".to_owned()],
            }
        );
    }

    #[test]
    fn copy_info_omits_the_size_line_when_a_file_size_is_unknown() {
        let entries = [
            entry("sub", true, None, None),
            entry("a.txt", false, None, None),
        ];
        assert_eq!(
            copy_info(
                &entries,
                "/fake/root",
                &["sub".to_owned(), "a.txt".to_owned(), "missing".to_owned()]
            ),
            CopyInfo {
                folders: 1,
                files: 1,
                size: None,
                path: "/fake/root".to_owned(),
                names: vec!["sub/".to_owned(), "a.txt".to_owned(), "missing".to_owned()],
            }
        );
    }

    #[test]
    fn validate_folder_name_accepts_a_plain_name_and_rejects_separators() {
        assert_eq!(validate_folder_name("New Folder"), Ok(()));
        assert_eq!(validate_folder_name(""), Err(Str::EnterFolderName));
        assert_eq!(validate_folder_name("."), Err(Str::InvalidFolderName));
        assert_eq!(validate_folder_name(".."), Err(Str::InvalidFolderName));
        assert_eq!(validate_folder_name("a/b"), Err(Str::InvalidFolderName));
        assert_eq!(validate_folder_name("a\\b"), Err(Str::InvalidFolderName));
    }

    #[test]
    fn archive_info_rows_carry_the_listing_metadata() {
        let entry = crate::Entry {
            path: "sub/a.txt".to_owned(),
            size: Some(23),
            packed_size: Some(12),
            attributes: Some("A".to_owned()),
            modified: Some("2026-12-08 10:56:26".to_owned()),
            ..crate::Entry::default()
        };
        assert_eq!(
            archive_info_rows("/fake/a.7z/sub/a.txt", "a.txt", &entry),
            vec![
                (Str::RowName, InfoValue::Text("a.txt".to_owned())),
                (
                    Str::RowPath,
                    InfoValue::Text("/fake/a.7z/sub/a.txt".to_owned()),
                ),
                (Str::RowSize, InfoValue::Text("23".to_owned())),
                (Str::RowPackedSize, InfoValue::Text("12".to_owned())),
                (Str::RowAttributes, InfoValue::Text("A".to_owned())),
                (
                    Str::RowModified,
                    InfoValue::Text("2026-12-08 10:56:26".to_owned()),
                ),
            ]
        );
    }

    #[test]
    fn file_info_rows_carry_the_filesystem_metadata() {
        let info = FileInfo {
            name: "a.txt".to_owned(),
            path: "/fake/root/a.txt".to_owned(),
            is_dir: false,
            size: Some(23),
            modified: Some(slt_timestamp("2026-12-08 10:56:26").expect("timestamp")),
            created: None,
            accessed: Some(slt_timestamp("2026-12-08 10:57:26").expect("timestamp")),
            attributes: "A".to_owned(),
        };
        assert_eq!(
            file_info_rows(&info),
            vec![
                (Str::RowName, InfoValue::Text("a.txt".to_owned())),
                (Str::RowPath, InfoValue::Text("/fake/root/a.txt".to_owned()),),
                (Str::RowType, InfoValue::Key(Str::TypeFile)),
                (Str::RowSize, InfoValue::Text("23".to_owned())),
                (
                    Str::RowModified,
                    InfoValue::Text("2026-12-08 10:56".to_owned()),
                ),
                (
                    Str::RowAccessed,
                    InfoValue::Text("2026-12-08 10:57".to_owned()),
                ),
                (Str::RowAttributes, InfoValue::Text("A".to_owned())),
            ]
        );
    }

    #[test]
    fn sort_key_headers_name_the_visible_columns() {
        assert_eq!(SortKey::Name.header(), Str::ColumnName);
        assert_eq!(SortKey::Size.header(), Str::ColumnSize);
        assert_eq!(SortKey::Modified.header(), Str::ColumnModified);
    }

    #[test]
    fn selection_clear_drops_names_anchor_and_focus() {
        let mut selection = Selection::default();
        selection.selected.insert("a".to_owned());
        selection.anchor = Some("a".to_owned());
        selection.focused_row = Some("a".to_owned());
        selection.clear();
        assert_eq!(selection, Selection::default());
    }

    #[test]
    fn wildcard_masks_match_names_case_insensitively() {
        assert!(wildcard_matches("*.TXT", "Alpha.txt"));
        assert!(wildcard_matches("a?c.txt", "ABC.TXT"));
        assert!(!wildcard_matches("*.txt", "alpha.md"));
        assert!(wildcard_matches("*", "anything.at.all"));
    }

    #[test]
    fn selecting_by_mask_changes_only_matching_names() {
        let entries = [
            entry("sub", true, None, None),
            entry("alpha.txt", false, Some(1), None),
            entry("beta.md", false, Some(2), None),
        ];
        let mut selection = Selection::default();
        select_by_mask(&entries, "*.txt", true, &mut selection);
        assert_eq!(
            selection.selected,
            ["alpha.txt"].into_iter().map(str::to_owned).collect()
        );
        select_by_mask(&entries, "*.txt", false, &mut selection);
        assert!(selection.selected.is_empty());
    }

    #[test]
    fn selecting_by_type_uses_the_focused_extension_or_folder_kind() {
        let entries = [
            entry("sub", true, None, None),
            entry("other", true, None, None),
            entry("alpha.txt", false, Some(1), None),
            entry("beta.txt", false, Some(2), None),
            entry("notes", false, Some(3), None),
        ];
        let mut selection = Selection::default();
        select_by_type(&entries, "alpha.txt", true, &mut selection);
        assert_eq!(
            selection.selected,
            ["alpha.txt", "beta.txt"]
                .into_iter()
                .map(str::to_owned)
                .collect()
        );
        select_by_type(&entries, "beta.txt", false, &mut selection);
        assert!(selection.selected.is_empty());
        select_by_type(&entries, "sub", true, &mut selection);
        assert_eq!(
            selection.selected,
            ["sub", "other"].into_iter().map(str::to_owned).collect()
        );
        select_by_type(&entries, "sub", false, &mut selection);
        select_by_type(&entries, "notes", true, &mut selection);
        assert_eq!(
            selection.selected,
            ["notes"].into_iter().map(str::to_owned).collect()
        );
    }

    #[test]
    fn arrow_keys_move_focus_and_shift_extends_the_selection() {
        let rows = [
            entry("..", true, None, None),
            entry("a", false, Some(1), None),
            entry("b", false, Some(2), None),
        ];
        let mut selection = Selection {
            focused_row: Some("a".to_owned()),
            ..Default::default()
        };
        move_focus(&rows, 1, false, &mut selection);
        assert_eq!(selection.focused_row.as_deref(), Some("b"));
        assert!(selection.selected.is_empty());
        move_focus(&rows, -1, true, &mut selection);
        assert_eq!(selection.focused_row.as_deref(), Some("a"));
        assert!(selection.selected.contains("a"));
        move_focus(&rows, -1, true, &mut selection);
        assert_eq!(selection.focused_row.as_deref(), Some(".."));
        assert!(!selection.selected.contains(".."));
    }

    #[test]
    fn added_column_headers_use_the_upstream_property_captions() {
        assert_eq!(Column::Created.header(), Str::ColumnCreated);
        assert_eq!(Column::Comment.header(), Str::ColumnComment);
        assert_eq!(Column::Folders.header(), Str::ColumnFolders);
        assert_eq!(Column::Files.header(), Str::ColumnFiles);
        assert_eq!(Str::ColumnCreated.text(crate::Locale::En), "Created");
        assert_eq!(Str::ColumnComment.text(crate::Locale::En), "Comment");
        assert_eq!(Str::ColumnFolders.text(crate::Locale::En), "Folders");
        assert_eq!(Str::ColumnFiles.text(crate::Locale::En), "Files");
    }

    #[test]
    fn added_column_cells_show_only_values_carried_by_the_row() {
        let stamp = slt_timestamp("2026-12-08 10:56:26").expect("fixture timestamp");
        let folder = FsEntry {
            created: Some(stamp),
            folders: Some(2),
            files: Some(3),
            ..entry("sub", true, None, Some(stamp))
        };
        assert_eq!(
            column_value(&folder, Column::Created, TimeDisplay::Minute),
            "2026-12-08 10:56"
        );
        assert_eq!(
            column_value(&folder, Column::Created, TimeDisplay::Day),
            "2026-12-08"
        );
        assert_eq!(
            column_value(&folder, Column::Comment, TimeDisplay::Second),
            ""
        );
        assert_eq!(
            column_value(&folder, Column::Folders, TimeDisplay::Second),
            "2"
        );
        assert_eq!(
            column_value(&folder, Column::Files, TimeDisplay::Second),
            "3"
        );
        let unknown = entry("hello.txt", false, None, None);
        assert_eq!(
            column_value(&unknown, Column::Created, TimeDisplay::Second),
            ""
        );
        assert_eq!(
            column_value(&unknown, Column::Comment, TimeDisplay::Second),
            ""
        );
        assert_eq!(
            column_value(&unknown, Column::Folders, TimeDisplay::Second),
            ""
        );
        assert_eq!(
            column_value(&unknown, Column::Files, TimeDisplay::Second),
            ""
        );
    }

    #[test]
    fn archive_child_counts_use_immediate_paths_and_entry_kinds() {
        let entries = parse_slt(FIXTURE);
        assert_eq!(archive_child_counts(&entries, ""), (Some(2), Some(4)));
        assert_eq!(archive_child_counts(&entries, "dir"), (Some(0), Some(1)));
        assert_eq!(archive_child_counts(&entries, "empty"), (Some(0), Some(0)));
    }

    #[test]
    fn archive_entry_mapping_leaves_unavailable_columns_unset() {
        let source = crate::Entry {
            path: "dir".to_owned(),
            size: Some(0),
            packed_size: None,
            attributes: Some("D".to_owned()),
            modified: Some("2026-12-08 10:56:26".to_owned()),
            ..crate::Entry::default()
        };
        let mapped = archive_entry_to_fs(&source);
        assert_eq!(mapped.created, None);
        assert_eq!(mapped.folders, None);
        assert_eq!(mapped.files, None);
    }
}
