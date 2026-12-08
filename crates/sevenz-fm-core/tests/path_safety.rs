use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn tmp(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("sevenz-fm-path-{name}"));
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

fn add_file(archive: &Path, dir: &Path, name: &str, content: &str) {
    let file = dir.join(name);
    write(&file, content);
    let status = Command::new(sevenz_fm_core::sevenz_binary())
        .arg("a")
        .arg(archive)
        .arg("--")
        .arg(&file)
        .current_dir(dir)
        .output()
        .expect("run 7zz add");
    assert!(
        status.status.success(),
        "add {name}: {}",
        String::from_utf8_lossy(&status.stderr)
    );
}

fn add_dir(archive: &Path, dir: &Path) {
    let status = Command::new(sevenz_fm_core::sevenz_binary())
        .arg("a")
        .arg(archive)
        .arg(".")
        .current_dir(dir)
        .output()
        .expect("run 7zz add dir");
    assert!(
        status.status.success(),
        "add dir: {}",
        String::from_utf8_lossy(&status.stderr)
    );
}

fn extracted_names(root: &Path) -> Vec<String> {
    let mut names = Vec::new();
    collect_files(root, root, &mut names);
    names.sort();
    names
}

fn collect_files(base: &Path, dir: &Path, out: &mut Vec<String>) {
    for entry in fs::read_dir(dir).expect("read dir") {
        let entry = entry.expect("entry");
        let path = entry.path();
        if path.is_dir() {
            collect_files(base, &path, out);
        } else {
            out.push(
                path.strip_prefix(base)
                    .expect("strip")
                    .to_string_lossy()
                    .replace('\\', "/"),
            );
        }
    }
}

#[test]
fn extract_does_not_treat_dash_prefixed_entry_as_option() {
    let root = tmp("dash");
    let src = root.join("src");
    let archive = root.join("arc.7z");
    add_file(&archive, &src, "-aoa", "OWNED");
    add_file(&archive, &src, "safe.txt", "SAFE");
    let out = root.join("out");
    fs::create_dir_all(&out).expect("out");
    sevenz_fm_core::extract(&archive, &["-aoa".to_owned()], &out).expect("extract");
    assert_eq!(extracted_names(&out), vec!["-aoa".to_owned()]);
}

#[test]
fn extract_does_not_treat_at_prefixed_entry_as_listfile() {
    let root = tmp("at");
    let src = root.join("src");
    let archive = root.join("arc.7z");
    add_file(&archive, &src, "@list.txt", "OWNED");
    add_file(&archive, &src, "safe.txt", "SAFE");
    let out = root.join("out");
    fs::create_dir_all(&out).expect("out");
    sevenz_fm_core::extract(&archive, &["@list.txt".to_owned()], &out).expect("extract");
    assert_eq!(extracted_names(&out), vec!["@list.txt".to_owned()]);
}

#[test]
fn extract_does_not_expand_wildcards() {
    let root = tmp("wild");
    let src = root.join("src");
    let archive = root.join("arc.7z");
    add_file(&archive, &src, "*", "STAR");
    add_file(&archive, &src, "a?b", "Q");
    add_file(&archive, &src, "safe.txt", "SAFE");
    let out = root.join("out");
    fs::create_dir_all(&out).expect("out");
    sevenz_fm_core::extract(&archive, &["*".to_owned()], &out).expect("extract");
    assert_eq!(extracted_names(&out), vec!["*".to_owned()]);
}

#[test]
fn extract_does_not_treat_wildcard_metacharacters_as_patterns() {
    let root = tmp("qmark");
    let src = root.join("src");
    let archive = root.join("arc.7z");
    add_file(&archive, &src, "a?b", "Q");
    add_file(&archive, &src, "axb", "X");
    let out = root.join("out");
    fs::create_dir_all(&out).expect("out");
    sevenz_fm_core::extract(&archive, &["a?b".to_owned()], &out).expect("extract");
    assert_eq!(extracted_names(&out), vec!["a?b".to_owned()]);
}

#[test]
fn extract_keeps_space_names_and_directory_children() {
    let root = tmp("dir");
    let src = root.join("src");
    fs::create_dir_all(src.join("dir/sub")).expect("dir");
    write(&src.join("dir/sub/file.txt"), "CHILD");
    write(&src.join("space name.txt"), "SPACE");
    let archive = root.join("arc.7z");
    add_dir(&archive, &src);
    let out = root.join("out");
    fs::create_dir_all(&out).expect("out");
    sevenz_fm_core::extract(
        &archive,
        &["dir".to_owned(), "space name.txt".to_owned()],
        &out,
    )
    .expect("extract");
    assert_eq!(
        extracted_names(&out),
        vec!["dir/sub/file.txt".to_owned(), "space name.txt".to_owned()]
    );
}
