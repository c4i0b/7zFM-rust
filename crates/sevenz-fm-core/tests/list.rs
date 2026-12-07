use sevenz_fm_core::Entry;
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
fn extracts_selected_paths_with_real_7zz() {
    let archive = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/sample.7z");
    let dest = std::env::temp_dir().join("sevenz-fm-extract-test");
    let _ = std::fs::remove_dir_all(&dest);
    sevenz_fm_core::extract(&archive, &["hello.txt".to_owned()], &dest).expect("7zz extract");
    let extracted = std::fs::read_to_string(dest.join("hello.txt")).expect("hello.txt");
    assert_eq!(extracted, "hello from the fixture\n");
}
