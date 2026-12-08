use sevenz_fm_core::{AddOptions, UpdateMode};
use std::fs;
use std::path::{Path, PathBuf};

const PASSWORD: &str = "open-sesame";

fn tmp(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("sevenz-fm-pwprompt-{name}"));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create temp dir");
    root
}

fn encrypted_archive(root: &Path) -> PathBuf {
    let src = root.join("src");
    fs::create_dir_all(&src).expect("src dir");
    fs::write(src.join("file.txt"), "secret content").expect("write file");
    let archive = root.join("enc.7z");
    sevenz_fm_core::add(&AddOptions {
        archive: archive.display().to_string(),
        paths: vec![src.display().to_string()],
        password: Some(PASSWORD.to_owned()),
        encrypt_filenames: true,
        update: UpdateMode::AddAndReplace,
        ..AddOptions::default()
    })
    .expect("create header-encrypted archive");
    archive
}

fn find_named(dir: &Path, name: &str) -> Option<PathBuf> {
    for entry in fs::read_dir(dir).ok()? {
        let entry = entry.ok()?;
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_named(&path, name) {
                return Some(found);
            }
        } else if path.file_name().and_then(|n| n.to_str()) == Some(name) {
            return Some(path);
        }
    }
    None
}

#[test]
fn listing_with_the_right_password_reports_the_entries() {
    let root = tmp("list-right");
    let archive = encrypted_archive(&root);
    let entries = sevenz_fm_core::list_entries_with_password(&archive, Some(PASSWORD))
        .expect("right password must list");
    assert!(
        entries.iter().any(|entry| entry.path.ends_with("file.txt")),
        "entries must include the encrypted file: {entries:?}"
    );
}

#[test]
fn listing_without_a_password_reports_password_required() {
    let root = tmp("list-none");
    let archive = encrypted_archive(&root);
    let err = sevenz_fm_core::list_entries_with_password(&archive, None)
        .expect_err("no password must fail");
    let text = err.to_string();
    assert!(
        text.to_lowercase().contains("password required"),
        "error must name the cause: {text}"
    );
    assert!(sevenz_fm_core::is_password_error(&text), "{text}");
}

#[test]
fn listing_with_the_wrong_password_reports_wrong_password_without_echoing_it() {
    let root = tmp("list-wrong");
    let archive = encrypted_archive(&root);
    let err = sevenz_fm_core::list_entries_with_password(&archive, Some("not-the-password"))
        .expect_err("wrong password must fail");
    let text = err.to_string();
    assert!(sevenz_fm_core::is_password_error(&text), "{text}");
    assert!(
        text.contains("Wrong password?"),
        "the 7zz message must be surfaced: {text}"
    );
    assert!(
        !text.contains("not-the-password"),
        "the submitted password must never be echoed: {text}"
    );
    assert!(!format!("{err:?}").contains("not-the-password"));
}

#[test]
fn extracting_with_the_right_password_writes_the_files() {
    let root = tmp("extract-right");
    let archive = encrypted_archive(&root);
    let dest = root.join("out");
    sevenz_fm_core::extract_with_password(&archive, &[], &dest, Some(PASSWORD))
        .expect("right password must extract");
    let extracted = find_named(&dest, "file.txt").expect("extracted file");
    assert_eq!(
        fs::read_to_string(extracted).expect("read extracted file"),
        "secret content"
    );
}

#[test]
fn extracting_with_the_wrong_password_reports_wrong_password_and_writes_nothing() {
    let root = tmp("extract-wrong");
    let archive = encrypted_archive(&root);
    let dest = root.join("out");
    let err = sevenz_fm_core::extract_with_password(&archive, &[], &dest, Some("not-the-password"))
        .expect_err("wrong password must fail");
    let text = err.to_string();
    assert!(sevenz_fm_core::is_password_error(&text), "{text}");
    assert!(!text.contains("not-the-password"), "{text}");
    assert!(
        find_named(&dest, "file.txt").is_none(),
        "a wrong password must not write decrypted contents"
    );
}

#[test]
fn testing_with_the_right_password_succeeds() {
    let root = tmp("test-right");
    let archive = encrypted_archive(&root);
    sevenz_fm_core::test_archive_with_password(&archive, Some(PASSWORD))
        .expect("right password must test clean");
}

#[test]
fn testing_with_the_wrong_password_reports_wrong_password() {
    let root = tmp("test-wrong");
    let archive = encrypted_archive(&root);
    let err = sevenz_fm_core::test_archive_with_password(&archive, Some("not-the-password"))
        .expect_err("wrong password must fail");
    let text = err.to_string();
    assert!(sevenz_fm_core::is_password_error(&text), "{text}");
    assert!(text.contains("Wrong password?"), "{text}");
    assert!(!text.contains("not-the-password"), "{text}");
}

#[test]
fn password_error_detection_does_not_match_unrelated_failures() {
    assert!(!sevenz_fm_core::is_password_error(
        "7zz exited with 2: cannot open"
    ));
    assert!(!sevenz_fm_core::is_password_error(
        "destination file already exists: 7zz asked whether to overwrite, which cannot be answered without a terminal"
    ));
}
