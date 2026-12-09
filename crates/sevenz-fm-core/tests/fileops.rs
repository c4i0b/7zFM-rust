mod common;

use sevenz_fm_core::{
    ConflictInfo, CopyRequest, FileOpOutcome, FileOverwrite, copy_items, create_file,
    create_folder, delete_items, file_info, rename_item,
};
use std::fs;
use std::path::Path;

fn tmp(name: &str) -> common::TempDir {
    common::TempDir::new(name)
}

fn write(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::write(path, content).expect("write file");
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).expect("read file")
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

fn copy(request: &CopyRequest) -> std::io::Result<FileOpOutcome> {
    copy_items(
        request,
        &mut |_| {},
        &mut |_| FileOverwrite::Yes,
        &mut || false,
    )
}

#[test]
fn copy_file_lands_in_the_destination_and_keeps_the_source_parity_m_copy_to_parity_tb_copy_to_parity_ctx_copy_to_parity_k_f5()
 {
    let root = tmp("copy-file");
    let src = root.join("src");
    let dest = root.join("dest");
    write(&src.join("a.txt"), "new-a\n");
    fs::create_dir_all(&dest).unwrap();
    let outcome = copy(&CopyRequest {
        sources: vec![src.join("a.txt")],
        dest: dest.clone(),
        move_mode: false,
    })
    .expect("copy");
    assert_eq!(outcome, FileOpOutcome::Completed);
    assert_eq!(read(&dest.join("a.txt")), "new-a\n");
    assert_eq!(read(&src.join("a.txt")), "new-a\n");
}

#[test]
fn copy_directory_copies_the_whole_tree() {
    let root = tmp("copy-tree");
    let src = root.join("src");
    let dest = root.join("dest");
    write(&src.join("folder/a.txt"), "a\n");
    write(&src.join("folder/nested/b.txt"), "b\n");
    write(&src.join("folder/empty/.keep"), "");
    fs::remove_file(src.join("folder/empty/.keep")).unwrap();
    fs::create_dir_all(&dest).unwrap();
    copy(&CopyRequest {
        sources: vec![src.join("folder")],
        dest: dest.clone(),
        move_mode: false,
    })
    .expect("copy tree");
    assert_eq!(read(&dest.join("folder/a.txt")), "a\n");
    assert_eq!(read(&dest.join("folder/nested/b.txt")), "b\n");
    assert!(dest.join("folder/empty").is_dir());
    assert!(src.join("folder/a.txt").is_file());
}

#[test]
fn overwrite_yes_replaces_the_existing_file() {
    let root = tmp("overwrite-yes");
    let src = root.join("src");
    let dest = root.join("dest");
    write(&src.join("a.txt"), "new\n");
    write(&dest.join("a.txt"), "old\n");
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::<FileOverwrite>::new()));
    let recorded = seen.clone();
    let outcome = copy_items(
        &CopyRequest {
            sources: vec![src.join("a.txt")],
            dest: dest.clone(),
            move_mode: false,
        },
        &mut |_| {},
        &mut |_info| {
            recorded.lock().unwrap().push(FileOverwrite::Yes);
            FileOverwrite::Yes
        },
        &mut || false,
    )
    .expect("copy");
    assert_eq!(outcome, FileOpOutcome::Completed);
    assert_eq!(read(&dest.join("a.txt")), "new\n");
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[test]
fn overwrite_no_keeps_the_existing_file() {
    let root = tmp("overwrite-no");
    let src = root.join("src");
    let dest = root.join("dest");
    write(&src.join("a.txt"), "new\n");
    write(&dest.join("a.txt"), "old\n");
    copy_items(
        &CopyRequest {
            sources: vec![src.join("a.txt")],
            dest: dest.clone(),
            move_mode: false,
        },
        &mut |_| {},
        &mut |_| FileOverwrite::No,
        &mut || false,
    )
    .expect("copy");
    assert_eq!(read(&dest.join("a.txt")), "old\n");
}

#[test]
fn overwrite_auto_rename_renames_the_new_file_and_later_conflicts() {
    let root = tmp("overwrite-rename");
    let dest = root.join("dest");
    write(&root.join("s1/a.txt"), "new-a\n");
    write(&root.join("s2/b.txt"), "new-b\n");
    write(&dest.join("a.txt"), "old-a\n");
    write(&dest.join("b.txt"), "old-b\n");
    let mut calls = 0;
    copy_items(
        &CopyRequest {
            sources: vec![root.join("s1/a.txt"), root.join("s2/b.txt")],
            dest: dest.clone(),
            move_mode: false,
        },
        &mut |_| {},
        &mut |_| {
            calls += 1;
            FileOverwrite::AutoRename
        },
        &mut || false,
    )
    .expect("copy");
    assert_eq!(calls, 1, "auto rename applies to the rest of the run");
    assert_eq!(read(&dest.join("a.txt")), "old-a\n");
    assert_eq!(read(&dest.join("b.txt")), "old-b\n");
    assert_eq!(read(&dest.join("a_1.txt")), "new-a\n");
    assert_eq!(read(&dest.join("b_1.txt")), "new-b\n");
}

#[test]
fn yes_to_all_replaces_later_conflicts_without_asking_again() {
    let root = tmp("overwrite-yes-all");
    let dest = root.join("dest");
    write(&root.join("s1/a.txt"), "new-a\n");
    write(&root.join("s2/b.txt"), "new-b\n");
    write(&dest.join("a.txt"), "old-a\n");
    write(&dest.join("b.txt"), "old-b\n");
    let mut calls = 0;
    copy_items(
        &CopyRequest {
            sources: vec![root.join("s1/a.txt"), root.join("s2/b.txt")],
            dest: dest.clone(),
            move_mode: false,
        },
        &mut |_| {},
        &mut |_| {
            calls += 1;
            FileOverwrite::YesToAll
        },
        &mut || false,
    )
    .expect("copy");
    assert_eq!(calls, 1);
    assert_eq!(read(&dest.join("a.txt")), "new-a\n");
    assert_eq!(read(&dest.join("b.txt")), "new-b\n");
}

#[test]
fn no_to_all_skips_later_conflicts_without_asking_again() {
    let root = tmp("overwrite-no-all");
    let dest = root.join("dest");
    write(&root.join("s1/a.txt"), "new-a\n");
    write(&root.join("s2/b.txt"), "new-b\n");
    write(&dest.join("a.txt"), "old-a\n");
    write(&dest.join("b.txt"), "old-b\n");
    let mut calls = 0;
    copy_items(
        &CopyRequest {
            sources: vec![root.join("s1/a.txt"), root.join("s2/b.txt")],
            dest: dest.clone(),
            move_mode: false,
        },
        &mut |_| {},
        &mut |_| {
            calls += 1;
            FileOverwrite::NoToAll
        },
        &mut || false,
    )
    .expect("copy");
    assert_eq!(calls, 1);
    assert_eq!(read(&dest.join("a.txt")), "old-a\n");
    assert_eq!(names(&dest), vec!["a.txt", "b.txt"]);
}

#[test]
fn cancel_stops_the_run_after_the_files_already_copied() {
    let root = tmp("overwrite-cancel");
    let dest = root.join("dest");
    write(&root.join("s1/a.txt"), "new-a\n");
    write(&root.join("s2/b.txt"), "new-b\n");
    write(&dest.join("b.txt"), "old-b\n");
    let outcome = copy_items(
        &CopyRequest {
            sources: vec![root.join("s1/a.txt"), root.join("s2/b.txt")],
            dest: dest.clone(),
            move_mode: false,
        },
        &mut |_| {},
        &mut |_| FileOverwrite::Cancel,
        &mut || false,
    )
    .expect("copy");
    assert_eq!(outcome, FileOpOutcome::Cancelled);
    assert_eq!(read(&dest.join("a.txt")), "new-a\n");
    assert_eq!(read(&dest.join("b.txt")), "old-b\n");
}

#[test]
fn move_removes_the_source_file_after_copying_parity_m_move_to_parity_tb_move_to_parity_ctx_move_to_parity_k_f6()
 {
    let root = tmp("move-file");
    let src = root.join("src");
    let dest = root.join("dest");
    write(&src.join("a.txt"), "data\n");
    fs::create_dir_all(&dest).unwrap();
    copy(&CopyRequest {
        sources: vec![src.join("a.txt")],
        dest: dest.clone(),
        move_mode: true,
    })
    .expect("move");
    assert!(!src.join("a.txt").exists());
    assert_eq!(read(&dest.join("a.txt")), "data\n");
}

#[test]
fn move_removes_the_source_directory_tree() {
    let root = tmp("move-tree");
    let src = root.join("src");
    let dest = root.join("dest");
    write(&src.join("folder/a.txt"), "a\n");
    write(&src.join("folder/nested/b.txt"), "b\n");
    fs::create_dir_all(&dest).unwrap();
    copy(&CopyRequest {
        sources: vec![src.join("folder")],
        dest: dest.clone(),
        move_mode: true,
    })
    .expect("move tree");
    assert!(!src.join("folder").exists());
    assert_eq!(read(&dest.join("folder/a.txt")), "a\n");
    assert_eq!(read(&dest.join("folder/nested/b.txt")), "b\n");
}

#[test]
fn copying_onto_itself_is_rejected() {
    let root = tmp("onto-itself");
    let src = root.join("src");
    write(&src.join("a.txt"), "data\n");
    let error = copy(&CopyRequest {
        sources: vec![src.join("a.txt")],
        dest: src.clone(),
        move_mode: false,
    })
    .expect_err("must reject");
    assert!(error.to_string().contains("onto itself"), "{error}");
}

#[test]
fn copying_a_folder_into_itself_is_rejected() {
    let root = tmp("folder-into-itself");
    let src = root.join("src");
    write(&src.join("folder/a.txt"), "data\n");
    let error = copy(&CopyRequest {
        sources: vec![src.join("folder")],
        dest: src.join("folder"),
        move_mode: false,
    })
    .expect_err("must reject");
    assert!(error.to_string().contains("into itself"), "{error}");
}

#[test]
fn file_and_folder_name_conflicts_report_the_upstream_error() {
    let root = tmp("type-conflict");
    let src = root.join("src");
    write(&src.join("a.txt"), "file\n");
    write(&src.join("folder/inner.txt"), "inner\n");
    let dest = root.join("dest");
    fs::create_dir_all(dest.join("a.txt")).unwrap();
    let error = copy(&CopyRequest {
        sources: vec![src.join("a.txt")],
        dest: dest.clone(),
        move_mode: false,
    })
    .expect_err("file into folder");
    assert!(
        error
            .to_string()
            .contains("cannot replace folder with file with same name"),
        "{error}"
    );
    write(&dest.join("folder"), "file\n");
    let error = copy(&CopyRequest {
        sources: vec![src.join("folder")],
        dest: dest.clone(),
        move_mode: false,
    })
    .expect_err("folder into file");
    assert!(
        error
            .to_string()
            .contains("cannot replace file with folder with same name"),
        "{error}"
    );
}

#[test]
fn delete_removes_a_file_and_a_directory_tree_parity_m_delete_parity_tb_delete_parity_ctx_delete() {
    let root = tmp("delete");
    write(&root.join("a.txt"), "data\n");
    write(&root.join("folder/nested/b.txt"), "b\n");
    let outcome = delete_items(
        &[root.join("a.txt"), root.join("folder")],
        &mut |_| {},
        &mut || false,
    )
    .expect("delete");
    assert_eq!(outcome, FileOpOutcome::Completed);
    assert_eq!(names(&root), Vec::<String>::new());
}

#[test]
fn delete_of_a_missing_source_lands_an_error_with_the_path() {
    let root = tmp("delete-missing");
    let missing = root.join("missing.txt");
    let error = delete_items(std::slice::from_ref(&missing), &mut |_| {}, &mut || false)
        .expect_err("must fail");
    assert!(error.to_string().contains("missing.txt"), "{error}");
}

#[test]
fn delete_cancels_between_items() {
    let root = tmp("delete-cancel");
    write(&root.join("a.txt"), "a\n");
    write(&root.join("b.txt"), "b\n");
    let mut checks = 0;
    let outcome = delete_items(
        &[root.join("a.txt"), root.join("b.txt")],
        &mut |_| {},
        &mut || {
            checks += 1;
            checks > 1
        },
    )
    .expect("delete");
    assert_eq!(outcome, FileOpOutcome::Cancelled);
    assert!(!root.join("a.txt").exists());
    assert!(root.join("b.txt").exists());
}

#[test]
fn create_folder_makes_a_single_directory_and_reports_existing_ones_parity_m_create_folder_parity_d_combodialog()
 {
    let root = tmp("mkdir");
    let folder = root.join("New Folder");
    create_folder(&folder).expect("create folder");
    assert!(folder.is_dir());
    let error = create_folder(&folder).expect_err("existing folder");
    assert!(error.to_string().contains("New Folder"), "{error}");
}

#[test]
fn create_file_makes_an_empty_file_and_refuses_to_replace_one_parity_m_create_file() {
    let root = tmp("create-file");
    let file = root.join("New File");
    create_file(&file).expect("create file");
    let metadata = fs::metadata(&file).expect("file metadata");
    assert!(metadata.is_file());
    assert_eq!(metadata.len(), 0);
    let error = create_file(&file).expect_err("upstream Create_NEW refuses an existing file");
    assert!(error.to_string().contains("New File"), "{error}");
}

#[test]
fn file_info_reports_name_path_size_and_dates_parity_m_properties_parity_tb_properties_parity_ctx_properties()
 {
    let root = tmp("info");
    let file = root.join("a.txt");
    write(&file, "12345");
    let info = file_info(&file).expect("info");
    assert_eq!(info.name, "a.txt");
    assert_eq!(info.path, file.display().to_string());
    assert!(!info.is_dir);
    assert_eq!(info.size, Some(5));
    assert!(info.modified.is_some());
    assert_eq!(info.attributes, "A");
    let folder = file_info(&root).expect("folder info");
    assert!(folder.is_dir);
    assert_eq!(folder.size, None);
    assert_eq!(folder.attributes, "D");
}

#[test]
fn auto_rename_skips_taken_candidates_and_keeps_the_extension() {
    let root = tmp("auto-rename");
    let target = root.join("a.txt");
    write(&target, "old\n");
    write(&root.join("a_1.txt"), "taken\n");
    assert_eq!(
        sevenz_fm_core::auto_rename_path(&target),
        root.join("a_2.txt")
    );
    assert_eq!(
        sevenz_fm_core::auto_rename_path(&root.join("README")),
        root.join("README_1")
    );
}

#[test]
fn renaming_an_item_keeps_its_content_and_removes_the_old_name_parity_m_rename_parity_k_f2() {
    let root = tmp("rename-item");
    let source = root.join("before.txt");
    write(&source, "kept\n");
    let target = root.join("after.txt");
    rename_item(&source, "after.txt").expect("rename");
    assert!(!source.exists());
    assert_eq!(read(&target), "kept\n");
    assert!(rename_item(&target, "../escape.txt").is_err());
    assert!(target.exists());
}

#[test]
fn conflict_info_carries_the_sizes_for_the_dialog() {
    let root = tmp("conflict-info");
    let src = root.join("src");
    let dest = root.join("dest");
    write(&src.join("a.txt"), "new-data\n");
    write(&dest.join("a.txt"), "old\n");
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::<ConflictInfo>::new()));
    let recorded = seen.clone();
    copy_items(
        &CopyRequest {
            sources: vec![src.join("a.txt")],
            dest,
            move_mode: false,
        },
        &mut |_| {},
        &mut |info| {
            recorded.lock().unwrap().push(info.clone());
            FileOverwrite::No
        },
        &mut || false,
    )
    .expect("copy");
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].new_size, Some(9));
    assert_eq!(seen[0].existing_size, Some(4));
    assert!(seen[0].source.ends_with("a.txt"));
    assert!(seen[0].destination.ends_with("a.txt"));
}
