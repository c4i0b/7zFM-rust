use sevenz_fm_core::{OverwriteMode, StreamItem};
use std::fs;
use std::path::{Path, PathBuf};

fn tmp(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("sevenz-fm-overwrite-{name}"));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create temp dir");
    root
}

fn conflict_archive(root: &Path) -> PathBuf {
    let src = root.join("src");
    fs::create_dir_all(&src).expect("src dir");
    fs::write(src.join("a.txt"), "new-a\n").expect("write a");
    fs::write(src.join("b.txt"), "new-b\n").expect("write b");
    fs::write(src.join("only.txt"), "new-only\n").expect("write only");
    let archive = root.join("arc.7z");
    sevenz_fm_core::add(&sevenz_fm_core::AddOptions {
        archive: archive.display().to_string(),
        paths: vec![
            src.join("a.txt").display().to_string(),
            src.join("b.txt").display().to_string(),
            src.join("only.txt").display().to_string(),
        ],
        ..sevenz_fm_core::AddOptions::default()
    })
    .expect("create archive");
    archive
}

fn seeded_dest(root: &Path) -> PathBuf {
    let dest = root.join("out");
    fs::create_dir_all(&dest).expect("dest dir");
    fs::write(dest.join("a.txt"), "old-a\n").expect("seed a");
    fs::write(dest.join("b.txt"), "old-b\n").expect("seed b");
    dest
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).expect("read")
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .expect("read dir")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

#[test]
fn overwrite_all_replaces_the_existing_files() {
    let root = tmp("all");
    let archive = conflict_archive(&root);
    let dest = seeded_dest(&root);
    sevenz_fm_core::extract_with_overwrite(&archive, &[], &dest, Some(OverwriteMode::Overwrite))
        .expect("extract with -aoa");
    assert_eq!(names(&dest), vec!["a.txt", "b.txt", "only.txt"]);
    assert_eq!(read(&dest.join("a.txt")), "new-a\n");
    assert_eq!(read(&dest.join("b.txt")), "new-b\n");
    assert_eq!(read(&dest.join("only.txt")), "new-only\n");
}

#[test]
fn skip_existing_leaves_the_existing_files_untouched() {
    let root = tmp("skip");
    let archive = conflict_archive(&root);
    let dest = seeded_dest(&root);
    sevenz_fm_core::extract_with_overwrite(&archive, &[], &dest, Some(OverwriteMode::Skip))
        .expect("extract with -aos");
    assert_eq!(names(&dest), vec!["a.txt", "b.txt", "only.txt"]);
    assert_eq!(read(&dest.join("a.txt")), "old-a\n");
    assert_eq!(read(&dest.join("b.txt")), "old-b\n");
    assert_eq!(
        read(&dest.join("only.txt")),
        "new-only\n",
        "non-conflicting entries are still extracted"
    );
}

#[test]
fn auto_rename_keeps_the_existing_file_and_renames_the_extracted_one() {
    let root = tmp("rename-new");
    let archive = conflict_archive(&root);
    let dest = seeded_dest(&root);
    sevenz_fm_core::extract_with_overwrite(&archive, &[], &dest, Some(OverwriteMode::RenameNew))
        .expect("extract with -aou");
    assert_eq!(
        names(&dest),
        vec!["a.txt", "a_1.txt", "b.txt", "b_1.txt", "only.txt"]
    );
    assert_eq!(read(&dest.join("a.txt")), "old-a\n");
    assert_eq!(read(&dest.join("a_1.txt")), "new-a\n");
    assert_eq!(read(&dest.join("b.txt")), "old-b\n");
    assert_eq!(read(&dest.join("b_1.txt")), "new-b\n");
}

#[test]
fn auto_rename_existing_keeps_the_extracted_file_and_renames_the_existing_one() {
    let root = tmp("rename-existing");
    let archive = conflict_archive(&root);
    let dest = seeded_dest(&root);
    sevenz_fm_core::extract_with_overwrite(
        &archive,
        &[],
        &dest,
        Some(OverwriteMode::RenameExisting),
    )
    .expect("extract with -aot");
    assert_eq!(
        names(&dest),
        vec!["a.txt", "a_1.txt", "b.txt", "b_1.txt", "only.txt"]
    );
    assert_eq!(read(&dest.join("a.txt")), "new-a\n");
    assert_eq!(read(&dest.join("a_1.txt")), "old-a\n");
    assert_eq!(read(&dest.join("b.txt")), "new-b\n");
    assert_eq!(read(&dest.join("b_1.txt")), "old-b\n");
}

#[test]
fn the_ask_default_reports_the_overwrite_error_and_writes_nothing() {
    let root = tmp("ask");
    let archive = conflict_archive(&root);
    let dest = seeded_dest(&root);
    let err = sevenz_fm_core::extract_with_overwrite(&archive, &[], &dest, None)
        .expect_err("the ask default cannot be answered without a terminal");
    let text = err.to_string();
    assert!(
        text.contains("destination file already exists"),
        "error must name the cause: {text}"
    );
    assert!(sevenz_fm_core::is_overwrite_error(&text), "{text}");
    assert!(!sevenz_fm_core::is_password_error(&text), "{text}");
    assert_eq!(read(&dest.join("a.txt")), "old-a\n");
    assert!(
        !dest.join("only.txt").exists(),
        "an aborted extract must not write the remaining entries"
    );
}

#[test]
fn the_streaming_runner_reports_the_overwrite_error_instead_of_waiting_for_an_answer() {
    let root = tmp("stream");
    let archive = conflict_archive(&root);
    let dest = seeded_dest(&root);
    let args = sevenz_fm_core::extract_command(&archive, &[], &dest);
    let mut stream = sevenz_fm_core::sevenz_stream(&args).expect("spawn 7zz");
    loop {
        match stream.try_recv() {
            Some(StreamItem::Line(_)) => {}
            Some(StreamItem::Closed) => break,
            None => std::thread::sleep(std::time::Duration::from_millis(5)),
        }
    }
    let err = stream.finish().expect_err("the prompt cannot be answered");
    let text = err.to_string();
    assert!(
        text.contains("destination file already exists"),
        "the streaming runner must classify the prompt failure: {text}"
    );
    assert_eq!(read(&dest.join("a.txt")), "old-a\n");
}

#[test]
fn the_overwrite_switch_stays_a_switch_and_the_entry_name_literal() {
    let root = tmp("dash");
    let src = root.join("src");
    fs::create_dir_all(&src).expect("src dir");
    fs::write(src.join("-aoa"), "new\n").expect("write entry");
    let archive = root.join("arc.7z");
    sevenz_fm_core::add(&sevenz_fm_core::AddOptions {
        archive: archive.display().to_string(),
        paths: vec![src.join("-aoa").display().to_string()],
        ..sevenz_fm_core::AddOptions::default()
    })
    .expect("create archive");
    let dest = root.join("out");
    fs::create_dir_all(&dest).expect("dest dir");
    fs::write(dest.join("-aoa"), "old\n").expect("seed entry");
    sevenz_fm_core::extract_with_overwrite(
        &archive,
        &["-aoa".to_owned()],
        &dest,
        Some(OverwriteMode::Overwrite),
    )
    .expect("extract the literal dash-prefixed entry");
    assert_eq!(read(&dest.join("-aoa")), "new\n");
}

#[test]
fn overwrite_error_detection_does_not_match_unrelated_failures() {
    assert!(!sevenz_fm_core::is_overwrite_error(
        "7zz exited with 2: cannot open"
    ));
    assert!(!sevenz_fm_core::is_overwrite_error(
        "password required: 7zz prompted for a password, which cannot be answered without a terminal"
    ));
}
