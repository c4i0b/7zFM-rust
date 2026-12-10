#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub size: Option<u64>,
    pub packed_size: Option<u64>,
    pub attributes: Option<String>,
    pub modified: Option<String>,
    pub crc: Option<String>,
    pub encrypted: Option<String>,
    pub method: Option<String>,
    pub block: Option<String>,
}

impl Entry {
    pub fn is_dir(&self) -> bool {
        self.attributes
            .as_deref()
            .is_some_and(|a| a.starts_with('D'))
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProgressCounts {
    pub files: Option<u64>,
    pub errors: Option<u64>,
}

impl ProgressCounts {
    pub fn observe(&mut self, line: &str) {
        if let Some(value) = count_before(line, " files,")
            .or_else(|| count_before(line, " file,"))
            .or_else(|| count_after(line, "Files:"))
        {
            self.files = Some(value);
        }
        for prefix in [
            "Errors:",
            "Can't open as archive:",
            "Archives with Errors:",
            "Open Errors:",
            "Sub items Errors:",
        ] {
            if let Some(value) = count_after(line, prefix) {
                self.errors = Some(self.errors.unwrap_or(0) + value);
            }
        }
    }
}

fn count_before(line: &str, suffix: &str) -> Option<u64> {
    let at = line.find(suffix)?;
    line[..at]
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .chars()
        .rev()
        .collect::<String>()
        .parse()
        .ok()
}

fn count_after(line: &str, prefix: &str) -> Option<u64> {
    line.trim()
        .strip_prefix(prefix)?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

fn field(line: &str) -> Option<(&str, &str)> {
    let (key, value) = line.split_once(" = ")?;
    Some((key.trim(), value))
}

fn normalized_entry_path(value: &str, windows: bool) -> String {
    if windows {
        value.replace('\\', "/")
    } else {
        value.to_owned()
    }
}

fn entry_from_block(block: &[&str]) -> Option<Entry> {
    let mut entry = Entry::default();
    for line in block {
        match field(line) {
            Some(("Type", _)) => return None,
            Some(("Path", value)) => entry.path = normalized_entry_path(value, cfg!(windows)),
            Some(("Size", value)) => entry.size = value.trim().parse().ok(),
            Some(("Packed Size", value)) => entry.packed_size = value.trim().parse().ok(),
            Some(("Attributes", value)) => entry.attributes = Some(value.trim().to_owned()),
            Some(("Modified", value)) => entry.modified = Some(value.trim().to_owned()),
            Some(("CRC", value)) => entry.crc = Some(value.trim().to_owned()),
            Some(("Encrypted", value)) => entry.encrypted = Some(value.trim().to_owned()),
            Some(("Method", value)) => entry.method = Some(value.trim().to_owned()),
            Some(("Block", value)) => entry.block = Some(value.trim().to_owned()),
            _ => {}
        }
    }
    if entry.path.is_empty() {
        None
    } else {
        Some(entry)
    }
}

pub fn parse_slt(text: &str) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut block: Vec<&str> = Vec::new();
    let flush = |block: &mut Vec<&str>, entries: &mut Vec<Entry>| {
        if let Some(entry) = entry_from_block(block) {
            entries.push(entry);
        }
        block.clear();
    };
    for line in text.lines() {
        if line.is_empty() {
            flush(&mut block, &mut entries);
        } else {
            block.push(line);
        }
    }
    flush(&mut block, &mut entries);
    entries
}

pub fn child_entries(entries: &[Entry], dir: &str) -> Vec<Entry> {
    let prefix = if dir.is_empty() {
        String::new()
    } else {
        format!("{dir}/")
    };
    let mut children: Vec<Entry> = Vec::new();
    for entry in entries {
        let Some(rest) = entry.path.strip_prefix(&prefix) else {
            continue;
        };
        if rest.is_empty() {
            continue;
        }
        let (name, deeper) = match rest.split_once('/') {
            Some((name, tail)) => (name, !tail.is_empty()),
            None => (rest, false),
        };
        if name.is_empty() {
            continue;
        }
        let is_dir = deeper || entry.is_dir();
        if let Some(existing) = children.iter_mut().find(|child| child.path == name) {
            if is_dir && !deeper && existing.is_dir() {
                existing.size = entry.size;
                existing.modified = entry.modified.clone();
            }
            continue;
        }
        if is_dir {
            children.push(Entry {
                path: name.to_owned(),
                size: if deeper { None } else { entry.size },
                packed_size: None,
                attributes: Some("D".to_owned()),
                modified: entry.modified.clone(),
                ..Entry::default()
            });
        } else {
            let mut child = entry.clone();
            child.path = name.to_owned();
            children.push(child);
        }
    }
    children
}

pub fn slt_timestamp(value: &str) -> Option<u64> {
    let (date, time) = value.trim().split_once(' ')?;
    let mut date_parts = date.split('-');
    let year: i64 = date_parts.next()?.parse().ok()?;
    let month: i64 = date_parts.next()?.parse().ok()?;
    let day: i64 = date_parts.next()?.parse().ok()?;
    if date_parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let mut time_parts = time.split(':');
    let hour: u64 = time_parts.next()?.parse().ok()?;
    let minute: u64 = time_parts.next()?.split('.').next()?.parse().ok()?;
    let second: u64 = time_parts.next()?.split('.').next()?.parse().ok()?;
    if time_parts.next().is_some() || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month_shifted = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month_shifted + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146097 + day_of_era - 719468;
    if days < 0 {
        return None;
    }
    Some(days as u64 * 86400 + hour * 3600 + minute * 60 + second)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../../../tests/fixtures/sample.slt.txt");
    const ADD_PROGRESS: &str = include_str!("../../../tests/fixtures/progress-add.txt");
    const TEST_PROGRESS: &str = include_str!("../../../tests/fixtures/progress-test.txt");
    const ERROR_PROGRESS: &str = include_str!("../../../tests/fixtures/progress-error.txt");

    fn observe_all(text: &str) -> ProgressCounts {
        let mut counts = ProgressCounts::default();
        for line in text.lines() {
            counts.observe(line);
        }
        counts
    }

    fn by_path(entries: &[Entry], path: &str) -> Entry {
        entries
            .iter()
            .find(|e| e.path == path)
            .cloned()
            .expect(path)
    }

    #[test]
    fn entry_paths_normalize_backslashes_only_windows_reports_them_as_separators() {
        assert_eq!(
            normalized_entry_path("dir\\nested.txt", true),
            "dir/nested.txt"
        );
        assert_eq!(
            normalized_entry_path("dir\\nested.txt", false),
            "dir\\nested.txt"
        );
    }

    #[test]
    fn parses_paths_sizes_and_flags() {
        let entries = parse_slt(FIXTURE);
        assert_eq!(by_path(&entries, "hello.txt").size, Some(23));
        assert_eq!(by_path(&entries, "dir/nested.txt").size, Some(7));
        assert!(by_path(&entries, "dir").is_dir());
        assert!(!by_path(&entries, "hello.txt").is_dir());
    }

    #[test]
    fn skips_header_and_summary_blocks() {
        let entries = parse_slt(FIXTURE);
        assert_eq!(entries.len(), 7);
        let paths: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(
            paths,
            vec![
                "dir",
                "empty",
                "Türkçe-şğ.txt",
                "dir/nested.txt",
                "hello.txt",
                "line1_line2.txt",
                "ünïcödé-Ω.txt"
            ]
        );
    }

    #[test]
    fn slt_carries_every_archive_list_column() {
        let entries = parse_slt(FIXTURE);
        let file = by_path(&entries, "hello.txt");
        assert_eq!(file.packed_size, None);
        assert_eq!(file.attributes.as_deref(), Some("A -rw-r--r--"));
        assert_eq!(file.crc.as_deref(), Some("DBF51FFF"));
        assert_eq!(file.encrypted.as_deref(), Some("-"));
        assert_eq!(file.method.as_deref(), Some("LZMA2:12"));
        assert_eq!(file.block.as_deref(), Some("0"));
        let dir = by_path(&entries, "dir");
        assert_eq!(dir.packed_size, Some(0));
        assert_eq!(dir.crc.as_deref(), Some(""));
        assert_eq!(dir.method.as_deref(), Some(""));
        assert_eq!(dir.block.as_deref(), Some(""));
    }

    #[test]
    fn parses_the_same_entries_from_crlf_output() {
        let crlf = FIXTURE.replace("\r\n", "\n").replace('\n', "\r\n");
        let entries = parse_slt(&crlf);
        assert_eq!(entries.len(), 7);
        assert_eq!(by_path(&entries, "hello.txt").size, Some(23));
        assert_eq!(by_path(&entries, "ünïcödé-Ω.txt").size, Some(8));
    }

    #[test]
    fn newline_and_unicode_names_parse_from_captured_output() {
        let entries = parse_slt(FIXTURE);
        assert_eq!(
            by_path(&entries, "line1_line2.txt").size,
            Some(8),
            "7zz 26.06 lists a filename containing a newline with the newline replaced by _"
        );
        assert_eq!(by_path(&entries, "ünïcödé-Ω.txt").size, Some(8));
        assert_eq!(by_path(&entries, "Türkçe-şğ.txt").size, Some(8));
    }

    #[test]
    fn empty_directories_parse_as_dirs_with_zero_size() {
        let entries = parse_slt(FIXTURE);
        let empty = by_path(&entries, "empty");
        assert!(empty.is_dir());
        assert_eq!(empty.size, Some(0));
    }

    #[test]
    fn empty_input_yields_no_entries() {
        assert!(parse_slt("").is_empty());
    }

    #[test]
    fn truncated_output_keeps_complete_blocks_and_drops_the_partial_one() {
        let cut = FIXTURE
            .split_once("Path = ünïcödé-Ω.txt")
            .expect("fixture must contain the last entry");
        let entries = parse_slt(&format!("{}Size = 9\nAttributes = A\n", cut.0));
        assert_eq!(entries.len(), 6);
        assert_eq!(by_path(&entries, "hello.txt").size, Some(23));
        assert_eq!(
            by_path(&entries, "Türkçe-şğ.txt").size,
            Some(8),
            "blocks before the cut are complete"
        );
    }

    #[test]
    fn header_only_output_yields_no_entries_and_optional_fields_stay_none() {
        let cut = FIXTURE
            .split_once("----------")
            .expect("fixture must contain the entry separator");
        assert!(parse_slt(cut.0).is_empty());
        let hello = by_path(&parse_slt(FIXTURE), "hello.txt");
        assert_eq!(
            hello.packed_size, None,
            "empty Packed Size value stays None"
        );
        assert!(hello.modified.is_some(), "Modified is optional metadata");
    }

    #[test]
    fn child_entries_of_the_root_show_directories_and_files_only() {
        let entries = parse_slt(FIXTURE);
        let children = child_entries(&entries, "");
        let names: Vec<&str> = children.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "dir",
                "empty",
                "Türkçe-şğ.txt",
                "hello.txt",
                "line1_line2.txt",
                "ünïcödé-Ω.txt"
            ]
        );
        assert!(by_path(&children, "dir").is_dir());
        assert_eq!(by_path(&children, "hello.txt").size, Some(23));
        assert_eq!(
            by_path(&children, "dir").modified,
            by_path(&entries, "dir").modified
        );
    }

    #[test]
    fn child_entries_of_a_subfolder_show_its_children_with_short_names() {
        let entries = parse_slt(FIXTURE);
        let children = child_entries(&entries, "dir");
        assert_eq!(children.len(), 1);
        assert_eq!(children[0].path, "nested.txt");
        assert_eq!(children[0].size, Some(7));
        assert!(!children[0].is_dir());
        assert!(child_entries(&entries, "empty").is_empty());
        assert!(child_entries(&entries, "missing").is_empty());
    }

    #[test]
    fn child_entries_synthesize_directories_missing_from_the_listing() {
        let entries = vec![Entry {
            path: "a/b/file.txt".to_owned(),
            size: Some(1),
            packed_size: None,
            attributes: Some("A".to_owned()),
            modified: None,
            ..Entry::default()
        }];
        let root = child_entries(&entries, "");
        assert_eq!(root.len(), 1);
        assert_eq!(root[0].path, "a");
        assert!(root[0].is_dir());
        let a = child_entries(&entries, "a");
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].path, "b");
        assert!(a[0].is_dir());
        let b = child_entries(&entries, "a/b");
        assert_eq!(b[0].path, "file.txt");
        assert!(!b[0].is_dir());
    }

    #[test]
    fn child_entries_do_not_match_a_prefix_without_the_separator() {
        let entries = vec![Entry {
            path: "dirt/file.txt".to_owned(),
            size: Some(1),
            packed_size: None,
            attributes: Some("A".to_owned()),
            modified: None,
            ..Entry::default()
        }];
        assert!(child_entries(&entries, "dir").is_empty());
        assert_eq!(child_entries(&entries, "").len(), 1);
    }

    #[test]
    fn slt_timestamps_convert_civil_time_to_epoch_seconds() {
        assert_eq!(slt_timestamp("1970-01-01 00:00:00"), Some(0));
        assert_eq!(slt_timestamp("1970-01-02 00:00:00"), Some(86_400));
        assert_eq!(slt_timestamp("2000-03-01 00:00:00"), Some(951_868_800));
        assert_eq!(
            slt_timestamp("2026-12-08 10:56:26")
                .map(|secs| secs - slt_timestamp("2026-12-08 10:56:00").unwrap()),
            Some(26)
        );
        assert_eq!(
            slt_timestamp("2026-12-08 10:56:26.6364752"),
            slt_timestamp("2026-12-08 10:56:26"),
            "fractional seconds are accepted and ignored"
        );
        assert_eq!(slt_timestamp("not a date"), None);
        assert_eq!(slt_timestamp("2026-13-08 10:56:26"), None);
        assert_eq!(slt_timestamp("1960-01-01 00:00:00"), None);
    }

    #[test]
    fn add_progress_fixture_reports_the_scanned_file_count() {
        let counts = observe_all(ADD_PROGRESS);
        assert_eq!(counts.files, Some(2));
        assert_eq!(counts.errors, None);
    }

    #[test]
    fn test_progress_fixture_uses_the_final_file_summary() {
        let counts = observe_all(TEST_PROGRESS);
        assert_eq!(counts.files, Some(2));
        assert_eq!(counts.errors, None);
    }

    #[test]
    fn error_progress_fixture_reports_the_counted_open_error() {
        let counts = observe_all(ERROR_PROGRESS);
        assert_eq!(counts.errors, Some(1));
        assert_eq!(counts.files, Some(0));
    }

    #[test]
    fn unrecognized_lines_do_not_invent_progress_counts() {
        let mut counts = ProgressCounts::default();
        for line in ["Everything is Ok", "Size:       0", "Compressed: 224"] {
            counts.observe(line);
        }
        assert_eq!(counts, ProgressCounts::default());
    }
}
