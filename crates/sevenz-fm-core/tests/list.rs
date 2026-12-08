use sevenz_fm_core::{Entry, ExtractOptions};
use std::path::Path;

#[test]
fn lists_fixture_archive_with_real_7zz() {
    let archive = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/sample.7z");
    let entries: Vec<Entry> = sevenz_fm_core::list_entries(&archive).expect("7zz list");
    let paths: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
    assert!(paths.contains(&"hello.txt"));
    assert!(paths.contains(&"dir/nested.txt"));
}

#[test]
fn the_committed_slt_fixture_agrees_with_real_7zz() {
    let archive = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/sample.7z");
    let live = sevenz_fm_core::list_archive(&archive).expect("7zz list");
    let committed = include_str!("../../../tests/fixtures/sample.slt.txt");
    assert_eq!(
        sevenz_fm_core::parse_slt(&live),
        sevenz_fm_core::parse_slt(committed),
        "the committed fixture must match the real 7zz listing of the committed archive"
    );
}

#[test]
fn extracts_selected_paths_with_real_7zz() {
    let archive = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/sample.7z");
    let dest = std::env::temp_dir().join("sevenz-fm-extract-test");
    let _ = std::fs::remove_dir_all(&dest);
    sevenz_fm_core::extract(&ExtractOptions {
        archive: archive.to_path_buf(),
        paths: vec!["hello.txt".to_owned()],
        dest: dest.to_path_buf(),
        ..ExtractOptions::default()
    })
    .expect("7zz extract");
    let extracted = std::fs::read_to_string(dest.join("hello.txt")).expect("hello.txt");
    assert_eq!(extracted, "hello from the fixture\n");
}

#[test]
fn real_7zz_lists_explicit_directory_entries() {
    let archive = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/sample.7z");
    let entries = sevenz_fm_core::list_entries(&archive).expect("7zz list");
    assert!(
        entries
            .iter()
            .any(|entry| entry.path == "dir" && entry.is_dir()),
        "7zz 26.06 lists the directory itself: {entries:?}"
    );
    assert!(
        entries
            .iter()
            .any(|entry| entry.path == "empty" && entry.is_dir()),
        "even an empty directory is an explicit entry: {entries:?}"
    );
    assert!(
        entries.iter().any(|entry| entry.path == "dir/nested.txt"),
        "the file inside it is listed separately: {entries:?}"
    );
}

#[test]
fn nested_archives_mount_through_extraction_with_real_7zz() {
    let root = std::env::temp_dir().join("sevenz-fm-nested-test");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("root dir");
    std::fs::write(root.join("inner.txt"), "nested content").expect("inner file");
    let inner = root.join("inner.7z");
    sevenz_fm_core::add(&sevenz_fm_core::AddOptions {
        archive: inner.display().to_string(),
        paths: vec![root.join("inner.txt").display().to_string()],
        ..sevenz_fm_core::AddOptions::default()
    })
    .expect("create inner archive");
    let outer = root.join("outer.7z");
    sevenz_fm_core::add(&sevenz_fm_core::AddOptions {
        archive: outer.display().to_string(),
        paths: vec![inner.display().to_string()],
        ..sevenz_fm_core::AddOptions::default()
    })
    .expect("create outer archive");

    let outer_entries = sevenz_fm_core::list_entries(&outer).expect("list outer");
    assert!(
        outer_entries.iter().any(|entry| entry.path == "inner.7z"),
        "7zz 26.06 stores the nested archive as an entry: {outer_entries:?}"
    );

    let extracted_dir = root.join("extracted");
    sevenz_fm_core::extract(&ExtractOptions {
        archive: outer.clone(),
        paths: vec!["inner.7z".to_owned()],
        dest: extracted_dir.clone(),
        ..ExtractOptions::default()
    })
    .expect("7zz extracts the nested archive entry");
    let extracted = extracted_dir.join("inner.7z");
    let nested = sevenz_fm_core::list_entries(&extracted).expect("list extracted nested archive");
    let names: Vec<&str> = nested.iter().map(|entry| entry.path.as_str()).collect();
    assert!(names.contains(&"inner.txt"), "{names:?}");
}
