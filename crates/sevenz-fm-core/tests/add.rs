use sevenz_fm_core::AddOptions;
use std::path::Path;

#[test]
fn adds_files_to_a_new_archive_with_real_7zz() {
    let root = std::env::temp_dir().join("sevenz-fm-add-test");
    let _ = std::fs::remove_dir_all(&root);
    let src = root.join("src");
    std::fs::create_dir_all(src.join("inner")).expect("create src");
    std::fs::write(src.join("one.txt"), "one").expect("write one");
    std::fs::write(src.join("inner/two.txt"), "two").expect("write two");
    let archive = root.join("made.7z");

    sevenz_fm_core::add(&AddOptions {
        archive: archive.display().to_string(),
        paths: vec![src.join("one.txt").display().to_string()],
        ..AddOptions::default()
    })
    .expect("7zz add");

    let entries = sevenz_fm_core::list_entries(Path::new(&archive)).expect("7zz list");
    assert!(
        entries.iter().any(|e| e.path == "one.txt"),
        "one.txt in {entries:?}"
    );
}
