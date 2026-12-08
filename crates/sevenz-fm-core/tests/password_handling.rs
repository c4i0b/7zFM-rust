use sevenz_fm_core::{AddOptions, UpdateMode};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn tmp(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("sevenz-fm-pw-{name}"));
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

fn run_add(archive: &Path, source: &Path, password: Option<&str>) -> Result<(), std::io::Error> {
    sevenz_fm_core::add(&AddOptions {
        archive: archive.display().to_string(),
        paths: vec![source.display().to_string()],
        password: password.map(str::to_owned),
        update: UpdateMode::AddAndReplace,
        ..AddOptions::default()
    })
}

fn sevenz_ok(args: &[&str]) -> bool {
    Command::new(sevenz_fm_core::sevenz_binary())
        .args(args)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[test]
fn add_with_password_and_encrypted_names_rejects_wrong_password() {
    let root = tmp("encrypted");
    let src = root.join("src");
    write(&src.join("f.txt"), "secret data");
    let archive = root.join("arc.7z");
    run_add(&archive, &src, Some("secret")).expect("add with password");

    let arc = archive.display().to_string();
    assert!(
        sevenz_ok(&["t", "-psecret", &arc]),
        "right password must test clean"
    );
    assert!(
        !sevenz_ok(&["t", "-pwrong", &arc]),
        "wrong password must fail: proves the archive is really encrypted"
    );
}

#[test]
fn add_without_password_creates_an_unencrypted_archive() {
    let root = tmp("plain");
    let src = root.join("src");
    write(&src.join("f.txt"), "data");
    let archive = root.join("arc.7z");
    run_add(&archive, &src, None).expect("add without password");

    let arc = archive.display().to_string();
    assert!(
        sevenz_ok(&["t", &arc]),
        "no password: 7zz tests the archive clean (plaintext, verified on 26.06)"
    );
}

#[test]
fn add_refuses_encrypt_filenames_without_a_password() {
    let root = tmp("guard");
    let src = root.join("src");
    write(&src.join("f.txt"), "data");
    let archive = root.join("arc.7z");
    let result = sevenz_fm_core::add(&AddOptions {
        archive: archive.display().to_string(),
        paths: vec![src.display().to_string()],
        password: None,
        encrypt_filenames: true,
        update: UpdateMode::AddAndReplace,
        ..AddOptions::default()
    });
    let err = result.expect_err("must refuse instead of silently archiving in plaintext");
    assert!(
        err.to_string().to_lowercase().contains("password"),
        "error must say what is missing: {err}"
    );
    assert!(
        !archive.exists(),
        "no archive may be created by the refused operation"
    );
}

#[test]
fn add_refuses_encrypt_filenames_with_an_empty_password() {
    let root = tmp("guard-empty");
    let src = root.join("src");
    write(&src.join("f.txt"), "data");
    let archive = root.join("arc.7z");
    let result = sevenz_fm_core::add(&AddOptions {
        archive: archive.display().to_string(),
        paths: vec![src.display().to_string()],
        password: Some(String::new()),
        encrypt_filenames: true,
        update: UpdateMode::AddAndReplace,
        ..AddOptions::default()
    });
    result.expect_err("empty password: 7zz -p would wait on a TTY prompt");
    assert!(!archive.exists());
}
