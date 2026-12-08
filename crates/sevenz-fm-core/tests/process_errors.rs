use sevenz_fm_core::{AddOptions, UpdateMode};
use std::fs;
use std::path::{Path, PathBuf};

fn tmp(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("sevenz-fm-errs-{name}"));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create temp dir");
    root
}

fn add_archive(root: &Path, name: &str, password: Option<&str>) -> PathBuf {
    let src = root.join("src");
    fs::create_dir_all(&src).expect("src dir");
    fs::write(src.join("file.txt"), "content").expect("write file");
    let archive = root.join(name);
    sevenz_fm_core::add(&AddOptions {
        archive: archive.display().to_string(),
        paths: vec![src.display().to_string()],
        password: password.map(str::to_owned),
        encrypt_filenames: password.is_some(),
        update: UpdateMode::AddAndReplace,
        ..AddOptions::default()
    })
    .expect("create archive");
    archive
}

#[test]
fn listing_a_header_encrypted_archive_without_a_password_reports_password_required() {
    let root = tmp("password");
    let archive = add_archive(&root, "enc.7z", Some("open-sesame"));
    let err = sevenz_fm_core::list_entries(&archive).expect_err("7zz l must fail");
    assert!(
        err.to_string().to_lowercase().contains("password required"),
        "error must name the cause: {err}"
    );
}

#[test]
fn extracting_over_an_existing_file_reports_destination_already_exists() {
    let root = tmp("overwrite");
    let archive = add_archive(&root, "plain.7z", None);
    let dest = root.join("out");
    fs::create_dir_all(dest.join("src")).expect("dest dir");
    fs::write(dest.join("src/file.txt"), "old content").expect("seed existing file");
    let err = sevenz_fm_core::extract(&archive, &[], &dest).expect_err("7zz x must fail");
    assert!(
        err.to_string()
            .to_lowercase()
            .contains("destination file already exists"),
        "error must name the cause: {err}"
    );
}
