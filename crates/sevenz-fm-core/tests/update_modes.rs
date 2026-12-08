use sevenz_fm_core::{AddOptions, UpdateMode};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn tmp(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("sevenz-fm-update-{name}"));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create temp dir");
    root
}

fn write(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::write(path, content).expect("write file");
}

fn list_paths(archive: &Path) -> Vec<String> {
    let mut paths: Vec<String> = sevenz_fm_core::list_entries(archive)
        .expect("list archive")
        .into_iter()
        .map(|e| e.path)
        .collect();
    paths.sort();
    paths
}

fn extract_file(archive: &Path, name: &str, dest: &Path) -> String {
    let status = Command::new(sevenz_fm_core::sevenz_binary())
        .arg("x")
        .arg(archive)
        .arg(format!("-o{}", dest.display()))
        .arg(name)
        .arg("-y")
        .output()
        .expect("run 7zz");
    assert!(
        status.status.success(),
        "extract {name}: {}",
        String::from_utf8_lossy(&status.stderr)
    );
    fs::read_to_string(dest.join(name)).expect("read extracted file")
}

fn run_add(archive: &Path, source: &Path, mode: UpdateMode) {
    sevenz_fm_core::add(&AddOptions {
        archive: archive.display().to_string(),
        paths: vec![source.display().to_string()],
        update: mode,
        ..AddOptions::default()
    })
    .expect("add");
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .expect("read dir")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn add_and_replace_adds_new_and_replaces_changed() {
    let root = tmp("add-replace");
    let src = root.join("src");
    write(&src.join("a.txt"), "old");
    let archive = root.join("arc.7z");
    run_add(&archive, &src, UpdateMode::AddAndReplace);

    write(&src.join("a.txt"), "new");
    write(&src.join("b.txt"), "added");
    run_add(&archive, &src, UpdateMode::AddAndReplace);

    let paths = list_paths(&archive);
    assert!(paths.iter().any(|p| p.ends_with("a.txt")), "{paths:?}");
    assert!(paths.iter().any(|p| p.ends_with("b.txt")), "{paths:?}");
    let out = root.join("out");
    let content = extract_file(&archive, "src/a.txt", &out);
    assert_eq!(content, "new");
    assert_eq!(
        names_in(&root),
        vec!["arc.7z".to_owned(), "out".to_owned(), "src".to_owned()]
    );
}

#[test]
fn update_and_add_adds_new_replaces_changed_keeps_missing() {
    let root = tmp("update-add");
    let src = root.join("src");
    write(&src.join("a.txt"), "old");
    write(&src.join("gone.txt"), "keep");
    let archive = root.join("arc.7z");
    run_add(&archive, &src, UpdateMode::AddAndReplace);

    write(&src.join("a.txt"), "new");
    write(&src.join("b.txt"), "added");
    fs::remove_file(src.join("gone.txt")).expect("remove");
    run_add(&archive, &src, UpdateMode::UpdateAndAdd);

    let paths = list_paths(&archive);
    assert!(paths.iter().any(|p| p.ends_with("a.txt")), "{paths:?}");
    assert!(paths.iter().any(|p| p.ends_with("b.txt")), "{paths:?}");
    assert!(paths.iter().any(|p| p.ends_with("gone.txt")), "{paths:?}");
    let out = root.join("out");
    let content = extract_file(&archive, "src/a.txt", &out);
    assert_eq!(content, "new");
    assert_eq!(
        names_in(&root),
        vec!["arc.7z".to_owned(), "out".to_owned(), "src".to_owned()]
    );
}

#[test]
fn freshen_existing_replaces_changed_does_not_add_new_keeps_missing() {
    let root = tmp("freshen");
    let src = root.join("src");
    write(&src.join("a.txt"), "old");
    write(&src.join("gone.txt"), "keep");
    let archive = root.join("arc.7z");
    run_add(&archive, &src, UpdateMode::AddAndReplace);

    write(&src.join("a.txt"), "new");
    write(&src.join("b.txt"), "added");
    fs::remove_file(src.join("gone.txt")).expect("remove");
    run_add(&archive, &src, UpdateMode::FreshenExisting);

    let paths = list_paths(&archive);
    assert!(paths.iter().any(|p| p.ends_with("a.txt")), "{paths:?}");
    assert!(!paths.iter().any(|p| p.ends_with("b.txt")), "{paths:?}");
    assert!(paths.iter().any(|p| p.ends_with("gone.txt")), "{paths:?}");
    let out = root.join("out");
    let content = extract_file(&archive, "src/a.txt", &out);
    assert_eq!(content, "new");
    assert_eq!(
        names_in(&root),
        vec!["arc.7z".to_owned(), "out".to_owned(), "src".to_owned()]
    );
}

#[test]
fn synchronize_replaces_changed_adds_new_removes_missing() {
    let root = tmp("sync");
    let src = root.join("src");
    write(&src.join("a.txt"), "old");
    write(&src.join("gone.txt"), "remove-me");
    let archive = root.join("arc.7z");
    run_add(&archive, &src, UpdateMode::AddAndReplace);

    write(&src.join("a.txt"), "new");
    write(&src.join("b.txt"), "added");
    fs::remove_file(src.join("gone.txt")).expect("remove");
    run_add(&archive, &src, UpdateMode::Synchronize);

    let paths = list_paths(&archive);
    assert!(paths.iter().any(|p| p.ends_with("a.txt")), "{paths:?}");
    assert!(paths.iter().any(|p| p.ends_with("b.txt")), "{paths:?}");
    assert!(!paths.iter().any(|p| p.ends_with("gone.txt")), "{paths:?}");
    let out = root.join("out");
    let content = extract_file(&archive, "src/a.txt", &out);
    assert_eq!(content, "new");
    assert_eq!(
        names_in(&root),
        vec!["arc.7z".to_owned(), "out".to_owned(), "src".to_owned()]
    );
}
