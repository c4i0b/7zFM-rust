mod common;

use sevenz_fm_core::{AddOptions, ExtractOptions, PathMode};
use std::fs;
use std::path::Path;

fn archive_with_nested_entry(root: &Path) -> std::path::PathBuf {
    let src = root.join("src");
    fs::create_dir_all(src.join("nested")).expect("nested source dir");
    fs::write(src.join("nested/file.txt"), "payload\n").expect("write source");
    fs::write(src.join("-adversarial.txt"), "literal\n").expect("write adversarial source");
    let archive = root.join("arc.7z");
    sevenz_fm_core::add(&AddOptions {
        archive: archive.display().to_string(),
        paths: vec![src.display().to_string()],
        ..AddOptions::default()
    })
    .expect("create archive");
    archive
}

fn collect_files(dir: &Path, base: &Path, found: &mut Vec<String>) {
    for entry in fs::read_dir(dir).expect("read dir") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            collect_files(&path, base, found);
        } else {
            found.push(
                path.strip_prefix(base)
                    .expect("under base")
                    .display()
                    .to_string(),
            );
        }
    }
}

fn extract_to(archive: &Path, dest: &Path, path_mode: PathMode) -> Vec<String> {
    fs::create_dir_all(dest).expect("create dest");
    sevenz_fm_core::extract(&ExtractOptions {
        archive: archive.to_path_buf(),
        dest: dest.to_path_buf(),
        path_mode,
        ..ExtractOptions::default()
    })
    .expect("extract");
    let mut found = Vec::new();
    collect_files(dest, dest, &mut found);
    found.sort();
    found
}

#[test]
fn full_paths_and_no_paths_extraction_have_distinct_effects_parity_cli_e() {
    let root = common::TempDir::new("path-mode");
    let archive = archive_with_nested_entry(root.as_ref());
    let full = root.join("full");
    let flat = root.join("flat");
    let full_files = extract_to(&archive, &full, PathMode::Full);
    let flat_files = extract_to(&archive, &flat, PathMode::NoPaths);
    assert!(
        full_files
            .iter()
            .any(|path| Path::new(path).ends_with("nested/file.txt")),
        "full paths must preserve the stored subfolder: {full_files:?}"
    );
    assert!(
        full_files
            .iter()
            .any(|path| path.ends_with("-adversarial.txt")),
        "a leading dash must be a literal entry name: {full_files:?}"
    );
    assert!(
        !flat_files
            .iter()
            .any(|path| Path::new(path).components().count() > 1),
        "no paths must flatten every entry: {flat_files:?}"
    );
    assert!(
        flat_files.iter().any(|path| path == "file.txt"),
        "flattened extraction must still write the entry: {flat_files:?}"
    );
    assert_eq!(
        fs::read_to_string(flat.join("file.txt")).expect("read flat file"),
        "payload\n"
    );
}
