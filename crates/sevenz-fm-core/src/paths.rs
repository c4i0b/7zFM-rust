use crate::{FsEntry, child_path};
use std::io;
use std::path::{Component, Path, PathBuf};

const ARCHIVE_EXTENSIONS: &[&str] = &[
    "7z", "zip", "rar", "tar", "gz", "tgz", "bz2", "tbz2", "xz", "txz", "lzma", "cab", "iso",
    "wim", "swm", "esd", "arj", "lzh", "lha", "z", "cpio", "rpm", "deb", "apk", "jar", "war",
    "ear", "xpi", "001",
];

pub fn is_archive_candidate(name: &str) -> bool {
    Path::new(name)
        .extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|extension| ARCHIVE_EXTENSIONS.contains(&extension.as_str()))
}

pub fn mount_join(base: &Path, entry: &str) -> PathBuf {
    let mut path = base.to_path_buf();
    for component in Path::new(entry).components() {
        if let Component::Normal(part) = component {
            path.push(part);
        }
    }
    path
}

fn normalize_inner(inner: &Path) -> String {
    inner
        .display()
        .to_string()
        .replace('\\', "/")
        .trim_start_matches('/')
        .to_owned()
}

pub fn archive_member_path(inner: &str, name: &str) -> String {
    normalize_inner(&mount_join(Path::new(inner), name))
}

pub fn strip_archive_prefix<'a>(path: &'a str, archive: &str) -> Option<&'a str> {
    let rest = path.strip_prefix(archive)?;
    if rest.is_empty() {
        return Some(rest);
    }
    rest.strip_prefix('/')
        .or_else(|| rest.strip_prefix(std::path::MAIN_SEPARATOR))
}

pub fn split_archive_target(path: &str) -> Option<(String, String)> {
    let target = Path::new(path);
    for ancestor in target.ancestors() {
        if ancestor.as_os_str().is_empty() {
            break;
        }
        if !ancestor.is_file() {
            continue;
        }
        let archive = ancestor.display().to_string();
        if !is_archive_candidate(&archive) {
            continue;
        }
        let inner = normalize_inner(target.strip_prefix(ancestor).ok()?);
        return Some((archive, inner));
    }
    None
}

pub fn add_archive_name(paths: &[String], extension: &str) -> String {
    let stem = match paths {
        [single] => Path::new(single)
            .file_stem()
            .or_else(|| Path::new(single).file_name())
            .map(|part| part.to_string_lossy().into_owned()),
        [first, ..] => Path::new(first)
            .parent()
            .and_then(Path::file_name)
            .map(|part| part.to_string_lossy().into_owned()),
        _ => None,
    };
    let base = stem
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Archive".to_owned());
    format!("{base}.{extension}")
}

pub fn extract_destination_name(archive_name: &str) -> String {
    let name = Path::new(archive_name)
        .file_name()
        .map(|part| part.to_string_lossy().into_owned())
        .unwrap_or_default();
    if name.is_empty() {
        return "Archive".to_owned();
    }
    let Some(dot) = name.rfind('.') else {
        return format!("{name}~");
    };
    let mut base = name[..dot].to_owned();
    if name[dot + 1..].eq_ignore_ascii_case("001")
        && is_archive_candidate(&base)
        && let Some(second) = base.rfind('.')
    {
        base.truncate(second);
    }
    base
}

pub fn flat_entries<F>(base: &str, lister: F) -> io::Result<Vec<FsEntry>>
where
    F: Fn(&str) -> io::Result<Vec<FsEntry>>,
{
    let mut files = Vec::new();
    walk_flat(base, "", 0, &lister, &mut files)?;
    files.sort_by_key(|entry| entry.name.to_lowercase());
    Ok(files)
}

fn walk_flat<F>(
    path: &str,
    prefix: &str,
    depth: usize,
    lister: &F,
    files: &mut Vec<FsEntry>,
) -> io::Result<()>
where
    F: Fn(&str) -> io::Result<Vec<FsEntry>>,
{
    if depth > 32 {
        return Ok(());
    }
    for entry in lister(path)? {
        let name = if prefix.is_empty() {
            entry.name.clone()
        } else {
            format!("{prefix}/{}", entry.name)
        };
        if entry.is_dir {
            walk_flat(
                &child_path(path, &entry.name),
                &name,
                depth + 1,
                lister,
                files,
            )?;
        } else {
            files.push(FsEntry { name, ..entry });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct TempRoot(PathBuf);

    impl TempRoot {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!(
                "sevenz-fm-paths-{name}-{}-{}",
                std::process::id(),
                COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).expect("create temp root");
            Self(root)
        }
    }

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    #[test]
    fn archive_candidates_are_recognized_by_extension_case_insensitively() {
        for name in ["a.7z", "A.7Z", "a.zip", "b.tar.gz", "c.7z.001"] {
            assert!(is_archive_candidate(name), "{name}");
        }
        for name in ["a.txt", "README", "dir", ".7z"] {
            assert!(!is_archive_candidate(name), "{name}");
        }
    }

    #[test]
    fn mount_join_collapses_parent_and_root_components_under_the_base() {
        let base = Path::new("/tmp/mount");
        assert_eq!(mount_join(base, "a/../b"), PathBuf::from("/tmp/mount/a/b"));
        assert_eq!(
            mount_join(base, "../outside.txt"),
            PathBuf::from("/tmp/mount/outside.txt")
        );
        assert_eq!(
            mount_join(base, "/etc/passwd"),
            PathBuf::from("/tmp/mount/etc/passwd")
        );
    }

    #[test]
    fn archive_inner_suffix_accepts_both_native_and_archive_separators() {
        let archive = child_path("/fake/root", "arc.7z");
        assert_eq!(
            strip_archive_prefix(&child_path(&archive, "dir"), &archive),
            Some("dir")
        );
        assert_eq!(
            strip_archive_prefix(&format!("{archive}/dir"), &archive),
            Some("dir")
        );
        assert_eq!(
            strip_archive_prefix("/fake/root/other.7z/dir", &archive),
            None
        );
        assert_eq!(strip_archive_prefix(&archive, &archive), Some(""));
    }

    #[test]
    fn archive_member_paths_keep_the_slash_separator_on_every_platform() {
        assert_eq!(archive_member_path("", "hello.txt"), "hello.txt");
        assert_eq!(archive_member_path("dir", "nested.txt"), "dir/nested.txt");
        let inner = child_path("dir", "sub");
        assert_eq!(archive_member_path(&inner, "file.txt"), "dir/sub/file.txt");
    }

    #[test]
    fn split_archive_target_normalizes_windows_separators_in_the_inner_suffix() {
        assert_eq!(normalize_inner(Path::new("sub\\inner.7z")), "sub/inner.7z");
        assert_eq!(normalize_inner(Path::new("/sub/file.txt")), "sub/file.txt");
    }

    #[cfg(windows)]
    #[test]
    fn mount_join_splits_backslash_components_windows_only_where_backslash_is_separator() {
        let base = Path::new(r"C:\mount");
        assert_eq!(mount_join(base, r"a\..\b"), PathBuf::from(r"C:\mount\a\b"));
        assert_eq!(
            mount_join(base, r"\etc\passwd"),
            PathBuf::from(r"C:\mount\etc\passwd")
        );
    }

    #[test]
    fn split_archive_target_finds_the_outer_archive_and_nested_suffix() {
        let root = TempRoot::new("nested");
        let outer = root.0.join("outer.7z");
        fs::write(&outer, "archive").expect("write outer");
        let path = outer.join("sub/inner.7z");
        let (archive, suffix) = split_archive_target(&path.to_string_lossy()).expect("prefix");
        assert_eq!(Path::new(&archive), outer);
        assert_eq!(suffix, "sub/inner.7z");
    }

    #[test]
    fn split_archive_target_stops_at_the_first_real_archive_prefix() {
        let root = TempRoot::new("first");
        let inner = root.0.join("inner.7z");
        fs::write(&inner, "inner").expect("write inner");
        let path = inner.join("sub/file.txt");
        let (archive, suffix) = split_archive_target(&path.to_string_lossy()).expect("prefix");
        assert_eq!(Path::new(&archive), inner);
        assert_eq!(suffix, "sub/file.txt");
    }

    #[test]
    fn split_archive_target_returns_none_for_non_archive_input() {
        let root = TempRoot::new("non-archive");
        let plain = root.0.join("notes.txt");
        fs::write(&plain, "text").expect("write plain");
        let path = plain.join("sub/file");
        assert_eq!(split_archive_target(&path.to_string_lossy()), None);
        assert_eq!(split_archive_target(""), None);
    }

    #[test]
    fn add_archive_name_uses_the_file_stem_or_the_parent_folder() {
        assert_eq!(
            add_archive_name(&["/fake/root/alpha.txt".to_owned()], "7z"),
            "alpha.7z"
        );
        assert_eq!(
            add_archive_name(&["/fake/root/a.tar.gz".to_owned()], "zip"),
            "a.tar.zip"
        );
        assert_eq!(
            add_archive_name(
                &[
                    "/fake/root/alpha.txt".to_owned(),
                    "/fake/root/beta.txt".to_owned()
                ],
                "7z"
            ),
            "root.7z"
        );
        assert_eq!(add_archive_name(&[], "7z"), "Archive.7z");
    }

    #[test]
    fn extract_destination_name_strips_the_archive_extension() {
        assert_eq!(extract_destination_name("sample.7z"), "sample");
        assert_eq!(extract_destination_name("notes.tar.gz"), "notes.tar");
        assert_eq!(extract_destination_name("arc.7z.001"), "arc");
        assert_eq!(extract_destination_name("README"), "README~");
    }

    #[test]
    fn flat_entries_lists_files_from_nested_folders_with_relative_names() {
        use crate::FsEntry;
        let files = flat_entries("/base", |path| {
            Ok(match path {
                "/base" => vec![
                    FsEntry {
                        name: "sub".into(),
                        is_dir: true,
                        size: None,
                        modified: None,
                        created: None,
                        folders: None,
                        files: None,
                        archive: None,
                    },
                    FsEntry {
                        name: "top.txt".into(),
                        is_dir: false,
                        size: Some(1),
                        modified: None,
                        created: None,
                        folders: None,
                        files: None,
                        archive: None,
                    },
                ],
                p if p == child_path("/base", "sub") => vec![
                    FsEntry {
                        name: "deep".into(),
                        is_dir: true,
                        size: None,
                        modified: None,
                        created: None,
                        folders: None,
                        files: None,
                        archive: None,
                    },
                    FsEntry {
                        name: "inner.txt".into(),
                        is_dir: false,
                        size: Some(2),
                        modified: None,
                        created: None,
                        folders: None,
                        files: None,
                        archive: None,
                    },
                ],
                p if p == child_path(&child_path("/base", "sub"), "deep") => vec![FsEntry {
                    name: "last.txt".into(),
                    is_dir: false,
                    size: Some(3),
                    modified: None,
                    created: None,
                    folders: None,
                    files: None,
                    archive: None,
                }],
                _ => panic!("unexpected path {path}"),
            })
        })
        .expect("flat listing");
        let names: Vec<&str> = files.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, ["sub/deep/last.txt", "sub/inner.txt", "top.txt"]);
    }
}
