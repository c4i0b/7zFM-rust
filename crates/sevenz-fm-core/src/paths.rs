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
}
