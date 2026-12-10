use super::{ArchiveMeta, FsEntry, SortKey, SortState};
use std::cmp::Ordering;

fn upper(value: char) -> char {
    value.to_uppercase().next().unwrap_or(value)
}

fn compare_no_case(left: &str, right: &str) -> Ordering {
    let mut left = left.chars();
    let mut right = right.chars();
    loop {
        match (left.next(), right.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(a), Some(b)) if a == b => {}
            (Some(a), Some(b)) => {
                let order = upper(a).cmp(&upper(b));
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

fn natural_name(left: &str, right: &str) -> Ordering {
    let left: Vec<char> = left.chars().collect();
    let right: Vec<char> = right.chars().collect();
    let (mut i, mut j) = (0usize, 0usize);
    loop {
        let mut a = left.get(i).copied().unwrap_or('\0');
        let mut b = right.get(j).copied().unwrap_or('\0');
        if a.is_ascii_digit() && b.is_ascii_digit() {
            while left.get(i) == Some(&'0') {
                i += 1;
            }
            while right.get(j) == Some(&'0') {
                j += 1;
            }
            let (start_a, start_b) = (i, j);
            while left.get(i).is_some_and(char::is_ascii_digit) {
                i += 1;
            }
            while right.get(j).is_some_and(char::is_ascii_digit) {
                j += 1;
            }
            let (len_a, len_b) = (i - start_a, j - start_b);
            if len_a != len_b {
                return len_a.cmp(&len_b);
            }
            for (x, y) in left[start_a..i].iter().zip(right[start_b..j].iter()) {
                if x != y {
                    return x.cmp(y);
                }
            }
            a = left.get(i).copied().unwrap_or('\0');
            b = right.get(j).copied().unwrap_or('\0');
        }
        i += 1;
        j += 1;
        if a != b {
            let order = upper(a).cmp(&upper(b));
            if order != Ordering::Equal {
                return order;
            }
        }
        if a == '\0' {
            return Ordering::Equal;
        }
    }
}

fn extension(name: &str) -> &str {
    name.rfind('.').map_or("", |index| &name[index..])
}

fn archive_text(entry: &FsEntry, key: SortKey) -> &str {
    let Some(meta): Option<&ArchiveMeta> = entry.archive.as_ref() else {
        return "";
    };
    match key {
        SortKey::Attributes => meta.attributes.as_deref().unwrap_or(""),
        SortKey::Crc => meta.crc.as_deref().unwrap_or(""),
        SortKey::Encrypted => meta.encrypted.as_deref().unwrap_or(""),
        SortKey::Method => meta.method.as_deref().unwrap_or(""),
        SortKey::Block => meta.block.as_deref().unwrap_or(""),
        _ => "",
    }
}

fn property(a: &FsEntry, b: &FsEntry, key: SortKey) -> Ordering {
    match key {
        SortKey::Name => natural_name(&a.name, &b.name),
        SortKey::Type => natural_name(extension(&a.name), extension(&b.name)),
        SortKey::Size => a.size.cmp(&b.size),
        SortKey::Modified => a.modified.cmp(&b.modified),
        SortKey::Created => a.created.cmp(&b.created),
        SortKey::PackedSize => a
            .archive
            .as_ref()
            .and_then(|meta| meta.packed_size)
            .cmp(&b.archive.as_ref().and_then(|meta| meta.packed_size)),
        SortKey::Folders => a.folders.cmp(&b.folders),
        SortKey::Files => a.files.cmp(&b.files),
        SortKey::Comment => Ordering::Equal,
        SortKey::Attributes
        | SortKey::Crc
        | SortKey::Encrypted
        | SortKey::Method
        | SortKey::Block => compare_no_case(archive_text(a, key), archive_text(b, key)),
        SortKey::Unsorted => Ordering::Equal,
    }
}

pub fn sorted_entries(entries: &[FsEntry], sort: SortState) -> Vec<FsEntry> {
    let mut sorted: Vec<(usize, FsEntry)> = entries.iter().cloned().enumerate().collect();
    sorted.sort_by(|(index_a, a), (index_b, b)| {
        let dirs_first = b.is_dir.cmp(&a.is_dir);
        let mut rest = if sort.key == SortKey::Unsorted {
            index_a.cmp(index_b)
        } else {
            let mut result = property(a, b, sort.key);
            if result == Ordering::Equal && sort.key != SortKey::Name {
                result = natural_name(&a.name, &b.name);
            }
            result.then(index_a.cmp(index_b))
        };
        if !sort.ascending {
            rest = rest.reverse();
        }
        dirs_first.then(rest)
    });
    sorted.into_iter().map(|(_, entry)| entry).collect()
}

pub fn apply_sort(sort: &mut SortState, key: SortKey) {
    if key == sort.key {
        sort.ascending = !sort.ascending;
    } else {
        sort.key = key;
        sort.ascending = !matches!(
            key,
            SortKey::Size | SortKey::PackedSize | SortKey::Created | SortKey::Modified
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Column;

    fn entry(name: &str, is_dir: bool, size: Option<u64>, modified: Option<u64>) -> FsEntry {
        FsEntry {
            name: name.to_owned(),
            is_dir,
            size,
            modified,
            ..FsEntry::default()
        }
    }

    fn names(entries: &[FsEntry]) -> Vec<&str> {
        entries.iter().map(|row| row.name.as_str()).collect()
    }

    #[test]
    fn natural_compare_handles_numeric_runs_and_leading_zeros_parity_sort_natural_name() {
        assert_eq!(natural_name("file2", "file10"), Ordering::Less);
        assert_eq!(natural_name("File2", "file10"), Ordering::Less);
        assert_eq!(natural_name("file02", "file2"), Ordering::Equal);
        assert_eq!(natural_name("file002", "file2"), Ordering::Equal);
        assert_eq!(natural_name("a1b2", "a1b10"), Ordering::Less);
        assert_eq!(natural_name("alpha", "ALPHA"), Ordering::Equal);
    }

    #[test]
    fn extension_starts_at_the_last_dot_parity_sort_natural_name() {
        assert_eq!(extension("a.tar.gz"), ".gz");
        assert_eq!(extension(".env"), ".env");
        assert_eq!(extension("readme"), "");
        assert_eq!(
            natural_name(extension(".env"), extension("a.txt")),
            Ordering::Less
        );
    }

    #[test]
    fn compare_no_case_ignores_ascii_case_parity_sort_all_columns() {
        assert_eq!(compare_no_case("LZMA2:12", "lzma2:12"), Ordering::Equal);
        assert_eq!(compare_no_case("bzip2", "LZMA2"), Ordering::Less);
    }

    #[test]
    fn every_visible_column_has_its_own_sort_key_parity_sort_all_columns() {
        let mut columns = Column::ALL.to_vec();
        columns.extend(Column::EXTRA);
        for column in &columns {
            assert!(column.sort_key().is_some(), "{column:?} must be sortable");
            assert_eq!(
                column.sort_key().unwrap().header(),
                column.header(),
                "{column:?} must sort by its own caption"
            );
        }
        let mut unique = Vec::new();
        for key in columns.iter().map(|column| column.sort_key().unwrap()) {
            if !unique.contains(&key) {
                unique.push(key);
            }
        }
        assert_eq!(unique.len(), columns.len());
    }

    #[test]
    fn sorted_entries_compare_numeric_runs_without_lexicographic_order_parity_sort_natural_name() {
        let entries = [
            entry("file10", false, None, None),
            entry("file02", false, None, None),
            entry("File2", false, None, None),
        ];
        assert_eq!(
            names(&sorted_entries(&entries, SortState::default())),
            ["file02", "File2", "file10"]
        );
    }

    #[test]
    fn sorted_entries_use_the_load_index_for_full_ties_even_descending_parity_sort_tie_chain() {
        let entries = [
            FsEntry {
                created: Some(1),
                ..entry("same", false, Some(10), Some(20))
            },
            FsEntry {
                created: Some(2),
                ..entry("same", false, Some(10), Some(20))
            },
            entry("dir", true, None, None),
        ];
        let sorted = sorted_entries(
            &entries,
            SortState {
                key: SortKey::Size,
                ascending: false,
            },
        );
        assert_eq!(
            sorted.iter().map(|row| row.created).collect::<Vec<_>>(),
            [None, Some(2), Some(1)]
        );
    }

    #[test]
    fn sorted_entries_keep_folders_first_for_every_key_in_both_directions_parity_sort_tie_chain() {
        for key in [
            SortKey::Name,
            SortKey::Type,
            SortKey::Size,
            SortKey::Modified,
            SortKey::Created,
            SortKey::PackedSize,
            SortKey::Folders,
            SortKey::Files,
            SortKey::Comment,
            SortKey::Attributes,
            SortKey::Crc,
            SortKey::Encrypted,
            SortKey::Method,
            SortKey::Block,
            SortKey::Unsorted,
        ] {
            for ascending in [true, false] {
                let sorted = sorted_entries(
                    &[
                        entry("z.txt", false, Some(100), Some(200)),
                        entry("a_dir", true, None, None),
                    ],
                    SortState { key, ascending },
                );
                assert_eq!(names(&sorted), ["a_dir", "z.txt"], "{key:?} {ascending}");
            }
        }
    }

    #[test]
    fn apply_sort_starts_created_and_packed_size_descending_parity_sort_all_columns() {
        let mut sort = SortState::default();
        apply_sort(&mut sort, SortKey::Created);
        assert!(!sort.ascending);
        let mut sort = SortState::default();
        apply_sort(&mut sort, SortKey::PackedSize);
        assert!(!sort.ascending);
        let mut sort = SortState::default();
        apply_sort(&mut sort, SortKey::Size);
        apply_sort(&mut sort, SortKey::Name);
        assert!(sort.ascending);
        apply_sort(&mut sort, SortKey::Name);
        assert!(!sort.ascending);
    }
}
