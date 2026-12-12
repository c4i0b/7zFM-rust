use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sevenz_fm_core::{Entry, ExtractOptions, FsEntry, OverwriteMode, PathMode};
use sevenz_fm_next::{
    App, ArchiveLister, Command, OperationKind, OperationOutcome, OperationRunner, render,
    setup_test,
};

const FOLDER: &str = "/home/caio/Downloads";
const ARCHIVE: &str = "/tmp/a.7z";
const EXTRACTED: &str = "/home/caio/Downloads/sample";

fn entry(name: &str, is_dir: bool) -> FsEntry {
    FsEntry {
        name: name.into(),
        is_dir,
        size: Some(1),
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
        vec![entry("sample.7z", false), entry("notes.txt", false)],
    );
    app.table.selection.select(0);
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

fn dialog_text<'a>(node: egui_kittest::Node<'a>) -> Vec<String> {
    node.query_all_by(|node| {
        matches!(
            node.role(),
            Role::Label | Role::Button | Role::CheckBox | Role::RadioButton | Role::TextInput
        )
    })
    .filter_map(|node| {
        let node = node.accesskit_node();
        if node.role() == Role::Label {
            node.value()
        } else {
            node.label()
        }
    })
    .collect()
}

#[test]
fn toolbar_extract_prefills_the_archive_destination_and_selection() {
    let mut harness = harness(folder_app());
    harness.run();
    harness.get_by_label("Extract").click();
    harness.run();
    let title = format!("Extract : {FOLDER}/sample.7z");
    let dialog = window(&harness, &title);
    assert!(dialog.query_by_label("Extract to:").is_some());
    assert!(dialog.query_by_label("Destination").is_some());
    assert!(dialog.query_by_label("Full pathnames").is_some());
    assert!(dialog.query_by_label("No pathnames").is_some());
    assert!(
        dialog
            .query_by_label("Eliminate duplication of root folder")
            .is_some()
    );
    assert!(dialog.query_by_label("Ask before overwrite").is_some());
    assert!(dialog.query_by_label("Extract password").is_some());
    assert!(dialog.query_by_label("Show Password").is_some());
    assert!(dialog.query_by_label("OK").is_some());
    assert!(dialog.query_by_label("Cancel").is_some());
    insta::assert_snapshot!(dialog_text(dialog).join("\n"));
    let state = &harness.state().extract_dialog;
    assert!(state.open);
    assert_eq!(state.archive, PathBuf::from(format!("{FOLDER}/sample.7z")));
    assert_eq!(state.items, ["sample.7z"]);
    assert!(state.paths.is_empty());
    assert_eq!(state.dest, EXTRACTED);
    assert_eq!(state.path_mode, PathMode::Full);
    assert_eq!(state.overwrite, None);
    assert!(state.password.is_empty());
}

#[test]
fn extract_from_a_mounted_archive_folder_uses_the_member_paths() {
    let lister: ArchiveLister = Arc::new(|_, _| {
        Ok(vec![
            Entry {
                path: "dir/one.txt".into(),
                size: Some(1),
                ..Entry::default()
            },
            Entry {
                path: "two.txt".into(),
                size: Some(2),
                ..Entry::default()
            },
        ])
    });
    let app = App::with_entries(PathBuf::from("/tmp"), Vec::new()).with_archive_lister(lister);
    let mut harness = harness(app);
    harness
        .state_mut()
        .dispatch(Command::OpenArchive(PathBuf::from(ARCHIVE), None));
    wait_until(&mut harness, |harness| {
        harness.state().archive_path() == Some(Path::new(ARCHIVE))
    });
    harness.state_mut().dispatch(Command::Activate(1));
    harness.state_mut().dispatch(Command::SelectAll);
    harness.state_mut().dispatch(Command::RequestExtract);
    harness.step();
    let state = &harness.state().extract_dialog;
    assert!(state.open);
    assert_eq!(state.archive, PathBuf::from(ARCHIVE));
    assert_eq!(state.paths, ["dir/one.txt"]);
    assert_eq!(state.items, ["one.txt"]);
    assert_eq!(state.dest, "/tmp/a");
}

#[test]
fn submitting_the_dialog_runs_one_operation_with_the_core_options() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let seen = calls.clone();
    let runner: OperationRunner = Arc::new(move |args, mut control| {
        seen.lock().unwrap().push(args);
        control.wait_for_cancel();
        Ok(OperationOutcome::Cancelled)
    });
    let mut harness = harness(folder_app().with_operation_runner(runner));
    harness.run();
    harness.get_by_label("Extract").click();
    harness.run();
    harness.get_by_label("No pathnames").click();
    harness.get_by_label("Skip existing files").click();
    harness.state_mut().extract_dialog.dest = "/tmp/out".into();
    harness.state_mut().extract_dialog.password = "secret".into();
    harness.get_by_label("OK").click();
    harness.run();
    assert_eq!(calls.lock().unwrap().len(), 1);
    assert!(!harness.state().extract_dialog.open);
    assert!(harness.state().is_operation_running(OperationKind::Extract));
    assert_eq!(harness.state().status().as_deref(), Some("Extracting"));
    let options: ExtractOptions = harness.state().extract_options();
    assert_eq!(
        options.archive,
        PathBuf::from(format!("{FOLDER}/sample.7z"))
    );
    assert!(options.paths.is_empty());
    assert_eq!(options.dest, PathBuf::from("/tmp/out"));
    assert_eq!(options.password.as_deref(), Some("secret"));
    assert_eq!(options.overwrite, Some(OverwriteMode::Skip));
    assert_eq!(options.path_mode, PathMode::NoPaths);
}

#[test]
fn extract_retries_after_password_and_overwrite_answers() {
    let results = Arc::new(Mutex::new(VecDeque::from([
        Err(io::Error::other(
            "password required: 7zz prompted for a password",
        )),
        Err(io::Error::other(
            "destination file already exists: 7zz asked whether to overwrite",
        )),
        Ok(OperationOutcome::Completed),
    ])));
    let calls = Arc::new(Mutex::new(0));
    let seen = calls.clone();
    let runner: OperationRunner = Arc::new(move |_, _| {
        *seen.lock().unwrap() += 1;
        results.lock().unwrap().pop_front().unwrap()
    });
    let mut harness = harness(folder_app().with_operation_runner(runner));
    harness.run();
    harness.get_by_label("Extract").click();
    harness.run();
    harness.get_by_label("OK").click();
    wait_until(&mut harness, |harness| {
        harness.root().query_by_label("Enter password").is_some()
    });
    harness.state_mut().password_prompt.as_mut().unwrap().value = "open-sesame".into();
    harness.get_by_label("OK").click();
    wait_until(&mut harness, |harness| {
        harness
            .root()
            .query_by_label("Confirm File Replace")
            .is_some()
    });
    window(&harness, "Confirm File Replace")
        .get_by_label("Auto Rename")
        .click();
    wait_until(&mut harness, |harness| {
        harness.state().status().as_deref() == Some("extracted")
    });
    assert_eq!(*calls.lock().unwrap(), 3);
    let options = harness.state().extract_options();
    assert_eq!(options.password.as_deref(), Some("open-sesame"));
    assert_eq!(options.overwrite, Some(OverwriteMode::RenameNew));
    assert_eq!(
        harness
            .state()
            .remembered_password(Path::new(&format!("{FOLDER}/sample.7z"))),
        Some("open-sesame")
    );
    assert!(!harness.state().is_operation_running(OperationKind::Extract));
}

#[test]
fn extract_without_a_selection_reports_the_upstream_error() {
    let mut app = folder_app();
    app.table.selection.clear();
    app.dispatch(Command::RequestExtract);
    assert!(
        app.error()
            .is_some_and(|error| error.contains("You must select one or more files"))
    );
    assert!(!app.extract_dialog.open);
}

#[test]
fn an_empty_destination_is_refused_before_starting_7zz() {
    let calls = Arc::new(Mutex::new(0));
    let seen = calls.clone();
    let runner: OperationRunner = Arc::new(move |_, _| {
        *seen.lock().unwrap() += 1;
        Ok(OperationOutcome::Completed)
    });
    let mut harness = harness(folder_app().with_operation_runner(runner));
    harness.run();
    harness.get_by_label("Extract").click();
    harness.run();
    harness.state_mut().extract_dialog.dest.clear();
    harness.get_by_label("OK").click();
    harness.run();
    assert_eq!(*calls.lock().unwrap(), 0);
    assert!(harness.state().extract_dialog.open);
    assert!(
        harness
            .state()
            .error()
            .is_some_and(|error| error.contains("choose a destination first"))
    );
    assert!(!harness.state().is_operation_running(OperationKind::Extract));
}
