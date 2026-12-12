use crate::{CopyInfo, InfoValue, Locale, Str};

pub fn localized_info_rows(locale: Locale, rows: Vec<(Str, InfoValue)>) -> Vec<(String, String)> {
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

pub fn aggregated_info_rows(locale: Locale, info: &CopyInfo) -> Vec<(String, String)> {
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

pub fn copy_info_text(locale: Locale, info: &CopyInfo) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Entry, FileInfo};

    #[test]
    fn localized_info_rows_resolve_key_values_and_captions() {
        let rows = localized_info_rows(
            Locale::En,
            vec![
                (Str::RowName, InfoValue::Text("a.txt".into())),
                (Str::RowType, InfoValue::Key(Str::TypeFile)),
            ],
        );
        assert_eq!(
            rows,
            [
                ("Name".to_owned(), "a.txt".to_owned()),
                ("Type".to_owned(), "File".to_owned())
            ]
        );
    }

    #[test]
    fn aggregated_info_rows_use_the_upstream_grid_labels() {
        let info = CopyInfo {
            folders: 1,
            files: 2,
            size: Some(9),
            path: "/tmp".into(),
            names: vec!["dir/".into(), "a.txt".into(), "b.txt".into()],
        };
        assert_eq!(
            aggregated_info_rows(Locale::En, &info),
            [
                (String::new(), "3 object(s) selected".to_owned()),
                ("Folders".to_owned(), "1".to_owned()),
                ("Files".to_owned(), "2".to_owned()),
                ("Size".to_owned(), "9".to_owned()),
                ("Path".to_owned(), "/tmp".to_owned()),
            ]
        );
        let unknown = CopyInfo { size: None, ..info };
        assert!(
            !aggregated_info_rows(Locale::En, &unknown)
                .iter()
                .any(|(key, _)| key == "Size")
        );
    }

    #[test]
    fn copy_info_text_layouts_summary_and_names() {
        let info = CopyInfo {
            folders: 1,
            files: 1,
            size: Some(10),
            path: "/tmp".into(),
            names: vec!["dir/".into(), "a.txt".into()],
        };
        assert_eq!(
            copy_info_text(Locale::En, &info),
            "Folders: 1\nFiles: 1\nSize: 10\n\n/tmp\n  dir/\n  a.txt"
        );
    }

    #[test]
    fn file_and_archive_rows_localize_through_the_shared_helper() {
        let info = FileInfo {
            name: "a.txt".into(),
            path: "/tmp/a.txt".into(),
            is_dir: false,
            size: Some(3),
            modified: None,
            created: None,
            accessed: None,
            attributes: "A".into(),
        };
        let rows = localized_info_rows(Locale::En, crate::file_info_rows(&info));
        assert_eq!(rows.first(), Some(&("Name".to_owned(), "a.txt".to_owned())));
        assert!(rows.contains(&("Type".to_owned(), "File".to_owned())));
        let entry = Entry {
            path: "dir/a.txt".into(),
            packed_size: Some(2),
            ..Entry::default()
        };
        let rows = localized_info_rows(
            Locale::En,
            crate::archive_info_rows("/tmp/a.7z/dir/a.txt", "a.txt", &entry),
        );
        assert!(rows.contains(&("Packed Size".to_owned(), "2".to_owned())));
    }
}
