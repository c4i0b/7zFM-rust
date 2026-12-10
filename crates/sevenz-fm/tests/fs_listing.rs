use sevenz_fm::{App, FsEntry};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

static SEQUENCE: AtomicU64 = AtomicU64::new(0);

struct FixtureDir(PathBuf);

impl FixtureDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "7zfm-rust-listing-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create listing fixture");
        Self(path)
    }
}

impl Drop for FixtureDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn names(entries: &[FsEntry]) -> Vec<&str> {
    let mut names: Vec<_> = entries.iter().map(|entry| entry.name.as_str()).collect();
    names.sort_unstable();
    names
}

#[cfg(unix)]
#[test]
fn one_broken_symlink_does_not_erase_the_rest_of_a_real_directory_listing() {
    use std::os::unix::fs::symlink;

    let dir = FixtureDir::new();
    std::fs::write(dir.0.join("alpha.txt"), b"alpha").expect("write file");
    std::fs::write(dir.0.join("beta.md"), b"beta").expect("write file");
    std::fs::create_dir(dir.0.join("subdir")).expect("create folder");
    std::fs::write(dir.0.join("subdir/nested.txt"), b"nested").expect("write nested file");
    symlink("missing-target", dir.0.join("broken")).expect("create broken symlink");
    symlink("subdir", dir.0.join("to-subdir")).expect("create symlink to folder");

    let app = App::from_entries(None, Vec::new());
    let entries = (app.fs_lister)(dir.0.to_string_lossy().into_owned())
        .expect("a dangling symlink must not fail the whole listing");

    assert_eq!(
        names(&entries),
        ["alpha.txt", "beta.md", "broken", "subdir", "to-subdir"],
        "every entry stays listed, including both symlinks"
    );
    let subdir = entries
        .iter()
        .find(|entry| entry.name == "subdir")
        .expect("real folder");
    assert!(subdir.is_dir);
    assert_eq!(subdir.files, Some(1));
    let broken = entries
        .iter()
        .find(|entry| entry.name == "broken")
        .expect("broken symlink");
    assert!(!broken.is_dir);
    assert_eq!(broken.size, None);
    assert!(
        broken.modified.is_some(),
        "the symlink itself still has timestamps"
    );
    let linked = entries
        .iter()
        .find(|entry| entry.name == "to-subdir")
        .expect("symlink to folder");
    assert!(
        !linked.is_dir,
        "a symlink must not be followed into a folder"
    );
    assert_eq!(
        linked.size, None,
        "a symlink must not borrow its target size"
    );
}

#[test]
fn a_deep_folder_does_not_hold_up_the_top_level_real_fs_listing() {
    let dir = FixtureDir::new();
    std::fs::write(dir.0.join("readme.txt"), b"top").expect("write top-level file");
    let large = dir.0.join("large");
    for branch in 0..32 {
        let mut path = large.join(format!("b{branch}"));
        for depth in 0..70 {
            path.push(format!("d{depth}"));
            std::fs::create_dir_all(&path).expect("create deep folder");
        }
    }
    std::fs::create_dir(dir.0.join("small")).expect("create small folder");
    std::fs::write(dir.0.join("small/nested.txt"), b"x").expect("write nested file");

    let app = App::from_entries(None, Vec::new());
    let started = Instant::now();
    let entries = (app.fs_lister)(dir.0.to_string_lossy().into_owned()).expect("list folder");
    let elapsed = started.elapsed();
    eprintln!("deep folder listing took {elapsed:?}");
    assert!(
        elapsed < Duration::from_millis(300),
        "the listing must not wait for a recursive folder walk: {elapsed:?}"
    );
    assert_eq!(
        names(&entries),
        ["large", "readme.txt", "small"],
        "every top-level entry must be present"
    );
    let large = entries
        .iter()
        .find(|entry| entry.name == "large")
        .expect("large folder");
    assert_eq!(
        (large.size, large.folders, large.files),
        (None, None, None),
        "a folder beyond the stat budget reports unknown totals"
    );
}

#[test]
fn small_folders_keep_their_recursive_counts_in_a_real_fs_listing() {
    let dir = FixtureDir::new();
    std::fs::create_dir_all(dir.0.join("small/inner")).expect("create nested folders");
    std::fs::write(dir.0.join("small/a.txt"), b"aaa").expect("write file");
    std::fs::write(dir.0.join("small/inner/b.txt"), b"bb").expect("write nested file");

    let app = App::from_entries(None, Vec::new());
    let entries = (app.fs_lister)(dir.0.to_string_lossy().into_owned()).expect("list folder");
    let small = entries
        .iter()
        .find(|entry| entry.name == "small")
        .expect("small folder");
    assert_eq!(small.size, Some(5));
    assert_eq!(small.folders, Some(1));
    assert_eq!(small.files, Some(2));
}
