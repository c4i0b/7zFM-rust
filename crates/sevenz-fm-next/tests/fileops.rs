use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sevenz_fm_core::{ConflictInfo, Entry, FileInfo, FileOverwrite, FsEntry};
use sevenz_fm_next::{
    App, Command, FileInfoProvider, FsOperation, FsOperationRunner, OperationKind,
    OperationOutcome, render, setup_test,
};

const FOLDER: &str = "/home/caio/Downloads";

fn entry(name: &str, is_dir: bool, size: Option<u64>) -> FsEntry {
    FsEntry {
        name: name.into(),
        is_dir,
        size,
        modified: None,
        created: None,
        folders: None,
        files: None,
        archive: None,
    }
}

fn folder_app() -> App {
    let mut app = App::with_entries(
        PathBuf::from(FOLDER),
        vec![
            entry("Documents", true, None),
            entry("a.txt", false, Some(9)),
            entry("notes.txt", false, Some(4)),
        ],
    );
    app.table.selection.select(1);
    app
}

fn harness(app: App) -> Harness<'static, App> {
    Harness::builder()
        .with_size([1280.0, 800.0])
        .with_context_setup(setup_test)
        .build_ui_state(render, app)
}

fn wait_until(
    harness: &mut Harness<'static, App>,
    predicate: impl Fn(&Harness<'static, App>) -> bool,
) {
    for _ in 0..100 {
        harness.step();
        if predicate(harness) {
            return;
        }
        thread::sleep(Duration::from_millis(5));
    }
    panic!("condition did not become true");
}

fn window<'a>(harness: &'a Harness<'static, App>, title: &'a str) -> egui_kittest::Node<'a> {
    harness.root().get_by_role_and_label(Role::Window, title)
}

fn window_text(harness: &Harness<'static, App>, title: &str) -> Vec<String> {
    window(harness, title)
        .query_all_by(|node| {
            matches!(
                node.role(),
                Role::Label | Role::Button | Role::TextInput | Role::CheckBox | Role::RadioButton
            )
        })
        .filter_map(|node| {
            let node = node.accesskit_node();
            match node.role() {
                Role::Label => node.value().or_else(|| node.label()),
                _ => node.label().or_else(|| node.value()),
            }
        })
        .collect()
}

fn recording_runner(calls: Arc<Mutex<Vec<FsOperation>>>) -> FsOperationRunner {
    Arc::new(move |op, _| {
        calls.lock().unwrap().push(op);
        Ok(OperationOutcome::Completed)
    })
}

fn conflict_runner(answers: Arc<Mutex<Vec<FileOverwrite>>>) -> FsOperationRunner {
    Arc::new(move |_, control| {
        control.emit_line("copying a.txt");
        let info = ConflictInfo {
            source: format!("{FOLDER}/src/a.txt"),
            destination: format!("{FOLDER}/dest/a.txt"),
            existing_size: Some(4),
            existing_modified: None,
            new_size: Some(9),
        };
        let answer = control.ask(&info);
        answers.lock().unwrap().push(answer);
        Ok(OperationOutcome::Completed)
    })
}

fn blocking_runner() -> FsOperationRunner {
    Arc::new(|_, mut control| {
        control.wait_for_cancel();
        Ok(OperationOutcome::Cancelled)
    })
}

fn info_provider() -> FileInfoProvider {
    Arc::new(|path: &Path| {
        Ok(FileInfo {
            name: path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path: path.display().to_string(),
            is_dir: false,
            size: Some(5),
            modified: Some(1_762_000_000),
            created: None,
            accessed: None,
            attributes: "A".into(),
        })
    })
}

#[test]
fn toolbar_copy_prefills_the_destination_and_the_selection_summary() {
    let mut harness = harness(folder_app());
    harness.run();
    harness.get_by_label("Copy").click();
    harness.run();
    assert_eq!(harness.state().last_command, Some(Command::RequestCopy));
    let text = window_text(&harness, "Copy");
    let summary = text.join("\n");
    for part in [FOLDER, "Folders: 0", "Files: 1", "a.txt"] {
        assert!(summary.contains(part), "{part} missing from {text:?}");
    }
    insta::assert_snapshot!(text.join("\n"));
}

#[test]
fn toolbar_move_opens_the_move_dialog_and_submits_a_move_worker() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let app = folder_app().with_fs_operation_runner(recording_runner(calls.clone()));
    let mut harness = harness(app);
    harness.run();
    harness.get_by_label("Move").click();
    harness.run();
    assert_eq!(harness.state().last_command, Some(Command::RequestMove));
    assert!(harness.root().query_by_label("Move to:").is_some());
    window(&harness, "Move").get_by_label("OK").click();
    wait_until(&mut harness, |_| !calls.lock().unwrap().is_empty());
    let seen = calls.lock().unwrap();
    assert_eq!(
        seen.as_slice(),
        [FsOperation::Copy {
            sources: vec![PathBuf::from(format!("{FOLDER}/a.txt"))],
            dest: PathBuf::from(FOLDER),
            move_mode: true,
        }]
    );
}

#[test]
fn copy_submits_one_worker_and_rejects_a_second_copy_visibly() {
    let mut harness = harness(folder_app().with_fs_operation_runner(blocking_runner()));
    harness.run();
    harness.get_by_label("Copy").click();
    harness.run();
    window(&harness, "Copy").get_by_label("OK").click();
    wait_until(&mut harness, |harness| {
        harness.state().is_operation_running(OperationKind::Copy)
    });
    assert_eq!(harness.state().status().as_deref(), Some("copying 1 items"));
    harness.state_mut().dispatch(Command::RequestCopy);
    harness.run();
    assert_eq!(
        harness.state().error().as_deref(),
        Some("a file operation is already running")
    );
    assert!(
        harness
            .root()
            .query_by_label_contains("already running")
            .is_some()
    );
}

#[test]
fn copy_conflict_choices_map_to_the_core_file_overwrite_variants() {
    for (button, expected) in [
        ("Yes", FileOverwrite::Yes),
        ("Yes to All", FileOverwrite::YesToAll),
        ("Auto Rename", FileOverwrite::AutoRename),
        ("No", FileOverwrite::No),
        ("No to All", FileOverwrite::NoToAll),
        ("Cancel", FileOverwrite::Cancel),
    ] {
        let answers = Arc::new(Mutex::new(Vec::new()));
        let app = folder_app().with_fs_operation_runner(conflict_runner(answers.clone()));
        let mut harness = harness(app);
        harness.run();
        harness.get_by_label("Copy").click();
        harness.run();
        window(&harness, "Copy").get_by_label("OK").click();
        wait_until(&mut harness, |harness| {
            harness
                .root()
                .query_by_label("Confirm File Replace")
                .is_some()
        });
        if button == "Yes" {
            insta::assert_snapshot!(window_text(&harness, "Confirm File Replace").join("\n"));
        }
        window(&harness, "Confirm File Replace")
            .get_by_label(button)
            .click();
        wait_until(&mut harness, |_| !answers.lock().unwrap().is_empty());
        assert_eq!(
            answers.lock().unwrap().as_slice(),
            [expected],
            "button {button}"
        );
    }
}

#[test]
fn toolbar_delete_shows_the_upstream_confirmation_and_starts_a_delete_worker() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let app = folder_app().with_fs_operation_runner(recording_runner(calls.clone()));
    let mut harness = harness(app);
    harness.run();
    harness.get_by_label("Delete").click();
    harness.run();
    assert_eq!(harness.state().last_command, Some(Command::RequestDelete));
    let text = window_text(&harness, "Confirm File Delete");
    assert!(
        text.iter().any(|label| label.contains("delete 'a.txt'")),
        "{text:?}"
    );
    insta::assert_snapshot!(text.join("\n"));
    window(&harness, "Confirm File Delete")
        .get_by_label("Yes")
        .click();
    wait_until(&mut harness, |_| !calls.lock().unwrap().is_empty());
    assert_eq!(
        calls.lock().unwrap().as_slice(),
        [FsOperation::Delete {
            paths: vec![PathBuf::from(format!("{FOLDER}/a.txt"))],
        }]
    );
    assert_eq!(
        harness.state().status().as_deref(),
        Some("deleting 1 items")
    );
}

#[test]
fn declining_the_delete_confirmation_starts_no_worker() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let app = folder_app().with_fs_operation_runner(recording_runner(calls.clone()));
    let mut harness = harness(app);
    harness.run();
    harness.get_by_label("Delete").click();
    harness.run();
    window(&harness, "Confirm File Delete")
        .get_by_label("No")
        .click();
    harness.run();
    assert!(calls.lock().unwrap().is_empty());
    assert!(harness.state().error().is_none());
}

#[test]
fn rename_validates_the_name_before_dispatching() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let app = folder_app().with_fs_operation_runner(recording_runner(calls.clone()));
    let mut harness = harness(app);
    harness.run();
    harness.state_mut().dispatch(Command::RequestRename);
    harness.run();
    assert!(harness.root().query_by_label("Rename").is_some());
    harness.state_mut().name_dialog.value = "../escape.txt".into();
    harness.state_mut().dispatch(Command::SubmitName);
    harness.run();
    assert_eq!(harness.state().error().as_deref(), Some("invalid name"));
    assert!(calls.lock().unwrap().is_empty());
    harness.state_mut().name_dialog.value = "renamed.txt".into();
    harness.state_mut().dispatch(Command::SubmitName);
    wait_until(&mut harness, |_| !calls.lock().unwrap().is_empty());
    assert_eq!(
        calls.lock().unwrap().as_slice(),
        [FsOperation::Rename {
            path: PathBuf::from(format!("{FOLDER}/a.txt")),
            new_name: "renamed.txt".into(),
        }]
    );
}

#[test]
fn create_folder_and_create_file_validate_their_names_and_dispatch() {
    for (command, title, default, expected) in [
        (
            Command::RequestNewFolder,
            "Create Folder",
            "New Folder",
            FsOperation::CreateFolder {
                path: PathBuf::from(format!("{FOLDER}/New Folder")),
            },
        ),
        (
            Command::RequestCreateFile,
            "Create File",
            "New File",
            FsOperation::CreateFile {
                path: PathBuf::from(format!("{FOLDER}/New File")),
            },
        ),
    ] {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let app = folder_app().with_fs_operation_runner(recording_runner(calls.clone()));
        let mut harness = harness(app);
        harness.run();
        harness.state_mut().dispatch(command);
        harness.run();
        assert!(harness.root().query_by_label(title).is_some());
        assert_eq!(harness.state().name_dialog.value, default);
        harness.state_mut().name_dialog.value = "a/b".into();
        harness.state_mut().dispatch(Command::SubmitName);
        harness.run();
        assert_eq!(
            harness.state().error().as_deref(),
            Some("invalid folder name")
        );
        assert!(calls.lock().unwrap().is_empty());
        harness.state_mut().name_dialog.value = default.into();
        harness.state_mut().dispatch(Command::SubmitName);
        wait_until(&mut harness, |_| !calls.lock().unwrap().is_empty());
        assert_eq!(calls.lock().unwrap().as_slice(), [expected]);
    }
}

#[test]
fn properties_of_one_file_uses_the_info_worker_rows() {
    let app = folder_app().with_file_info_provider(info_provider());
    let mut harness = harness(app);
    harness.run();
    harness.get_by_label("Info").click();
    wait_until(&mut harness, |harness| {
        harness.root().query_by_label("Properties").is_some()
    });
    let text = window_text(&harness, "Properties");
    for value in ["a.txt", "File", "5", "A"] {
        assert!(
            text.iter().any(|label| label == value),
            "{value} missing from {text:?}"
        );
    }
    insta::assert_snapshot!(text.join("\n"));
}

#[test]
fn properties_of_a_multi_selection_shows_the_aggregated_rows() {
    let mut app = folder_app();
    app.table.selection.set([0u64, 1, 2]);
    let mut harness = harness(app);
    harness.run();
    harness.state_mut().dispatch(Command::RequestInfo);
    harness.run();
    let text = window_text(&harness, "Properties");
    for value in ["Folders", "Files", "Size", "Path"] {
        assert!(
            text.iter().any(|label| label == value),
            "{value} missing from {text:?}"
        );
    }
    insta::assert_snapshot!(text.join("\n"));
}

#[test]
fn properties_of_an_archive_entry_uses_the_listing_metadata() {
    let lister: sevenz_fm_next::ArchiveLister = Arc::new(|_, _| {
        Ok(vec![Entry {
            path: "a.txt".into(),
            size: Some(23),
            packed_size: Some(12),
            attributes: Some("A".into()),
            modified: Some("2026-12-08 10:56:26".into()),
            ..Entry::default()
        }])
    });
    let app = App::with_entries(PathBuf::from("/tmp"), Vec::new()).with_archive_lister(lister);
    let mut harness = harness(app);
    harness
        .state_mut()
        .dispatch(Command::OpenArchive(PathBuf::from("/tmp/a.7z"), None));
    wait_until(&mut harness, |harness| {
        harness.state().archive_path() == Some(Path::new("/tmp/a.7z"))
    });
    harness.state_mut().table.selection.select(1);
    harness.run();
    harness.state_mut().dispatch(Command::RequestInfo);
    harness.run();
    let text = window_text(&harness, "Properties");
    for value in ["Packed Size", "12", "Attributes", "Modified"] {
        assert!(
            text.iter().any(|label| label == value),
            "{value} missing from {text:?}"
        );
    }
    assert!(!text.iter().any(|label| label == "Accessed"), "{text:?}");
    insta::assert_snapshot!(text.join("\n"));
}

#[test]
fn file_operation_finish_and_error_route_to_the_status_and_error_cells() {
    let runner: FsOperationRunner = Arc::new(|_, _| Ok(OperationOutcome::Completed));
    let mut ok_harness = harness(folder_app().with_fs_operation_runner(runner));
    ok_harness.run();
    ok_harness.get_by_label("Copy").click();
    ok_harness.run();
    window(&ok_harness, "Copy").get_by_label("OK").click();
    wait_until(&mut ok_harness, |harness| {
        harness.state().status().as_deref() == Some("copied")
    });
    assert!(ok_harness.state().error().is_none());
    assert!(!ok_harness.state().is_operation_running(OperationKind::Copy));

    let runner: FsOperationRunner = Arc::new(|_, _| Err(std::io::Error::other("copy failed")));
    let mut error_harness = harness(folder_app().with_fs_operation_runner(runner));
    error_harness.run();
    error_harness.get_by_label("Copy").click();
    error_harness.run();
    window(&error_harness, "Copy").get_by_label("OK").click();
    wait_until(&mut error_harness, |harness| {
        harness.state().error().as_deref() == Some("copy failed")
    });
    assert!(error_harness.state().status().is_none());
    assert!(error_harness.root().query_by_label("copy failed").is_some());
}

#[test]
fn cancelling_a_file_operation_asks_then_signals_the_worker() {
    let mut harness = harness(folder_app().with_fs_operation_runner(blocking_runner()));
    harness.run();
    harness.get_by_label("Copy").click();
    harness.run();
    window(&harness, "Copy").get_by_label("OK").click();
    wait_until(&mut harness, |harness| {
        harness.state().is_operation_running(OperationKind::Copy)
    });
    harness.state_mut().dispatch(Command::RequestCancel);
    harness.run();
    harness.state_mut().dispatch(Command::ConfirmCancel);
    wait_until(&mut harness, |harness| {
        !harness.state().is_operation_running(OperationKind::Copy)
    });
    assert_eq!(harness.state().status().as_deref(), Some("cancelled"));
    assert_eq!(harness.state().error().as_deref(), None);
}

#[test]
fn file_operations_without_a_selection_are_rejected_before_starting_a_worker() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let mut app = folder_app().with_fs_operation_runner(recording_runner(calls.clone()));
    app.table.selection.clear();
    let mut harness = harness(app);
    harness.run();
    harness.get_by_label("Copy").click();
    harness.run();
    assert_eq!(harness.state().error().as_deref(), Some("nothing selected"));
    assert!(calls.lock().unwrap().is_empty());
}
