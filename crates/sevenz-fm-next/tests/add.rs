use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sevenz_fm_core::{AddOptions, Entry, Format, FsEntry, Level, UpdateMode, add_command};
use sevenz_fm_next::{
    App, ArchiveLister, Command, OperationKind, OperationOutcome, OperationRunner, render,
    setup_test,
};

const FOLDER: &str = "/home/caio/Downloads";
const ARCHIVE: &str = "/tmp/a.7z";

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
        vec![
            entry("Documentos", true),
            entry("sample.7z", false),
            entry("notes.txt", false),
        ],
    );
    app.table.selection.select(2);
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

fn expected_options() -> AddOptions {
    AddOptions {
        archive: format!("{FOLDER}/notes.7z"),
        paths: vec![format!("{FOLDER}/notes.txt")],
        ..AddOptions::default()
    }
}

#[test]
fn toolbar_add_prefills_the_archive_path_and_selection() {
    let mut harness = harness(folder_app());
    harness.run();
    harness.get_by_label("Add").click();
    harness.run();
    let dialog = window(&harness, "Add to Archive");
    for label in [
        "Archive",
        "Archive format:",
        "7z",
        "zip",
        "Compression level:",
        "Store",
        "Fastest",
        "Fast",
        "Normal",
        "Maximum",
        "Ultra",
        "Compression method:",
        "Default",
        "LZMA2",
        "LZMA",
        "Solid block",
        "Dictionary",
        "Threads",
        "Split",
        "Parameters",
        "Update mode:",
        "Add and replace files",
        "Update and add files",
        "Freshen existing files",
        "Synchronize files",
        "Compress shared files",
        "Delete files after compression",
        "Enter password:",
        "Add password",
        "Reenter password:",
        "Repeat password",
        "Show Password",
        "Encrypt file names",
        "Files:",
        "OK",
        "Cancel",
    ] {
        assert!(
            dialog.query_by_label(label).is_some(),
            "no widget {label:?}"
        );
    }
    insta::assert_snapshot!(dialog_text(dialog).join("\n"));
    let state = &harness.state().add_dialog;
    assert!(state.open);
    assert_eq!(state.archive, format!("{FOLDER}/notes.7z"));
    assert_eq!(state.paths, [format!("{FOLDER}/notes.txt")]);
    assert_eq!(harness.state().add_options(), expected_options());
}

#[test]
fn add_derives_the_parent_folder_name_for_a_multiple_selection() {
    let mut app = folder_app();
    app.table.selection.set(0..3);
    app.dispatch(Command::RequestAdd);
    let state = &app.add_dialog;
    assert!(state.open);
    assert_eq!(state.archive, format!("{FOLDER}/Downloads.7z"));
    assert_eq!(
        state.paths,
        [
            format!("{FOLDER}/Documentos"),
            format!("{FOLDER}/sample.7z"),
            format!("{FOLDER}/notes.txt")
        ]
    );
    let options = app.add_options();
    assert_eq!(options.paths.len(), 3);
    assert_eq!(options.archive, format!("{FOLDER}/Downloads.7z"));
}

#[test]
fn submitting_add_runs_one_operation_with_the_core_options() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let seen = calls.clone();
    let runner: OperationRunner = Arc::new(move |args, mut control| {
        seen.lock().unwrap().push(args);
        control.wait_for_cancel();
        Ok(OperationOutcome::Cancelled)
    });
    let mut harness = harness(folder_app().with_operation_runner(runner));
    harness.run();
    harness.get_by_label("Add").click();
    harness.run();
    {
        let dialog = &mut harness.state_mut().add_dialog;
        dialog.format = Format::Zip;
        dialog.level = Level::Ultra;
        dialog.method = Some(sevenz_fm_core::Method::Lzma);
        dialog.dict_mb = "64".into();
        dialog.threads = "4".into();
        dialog.update = UpdateMode::Synchronize;
        dialog.solid = true;
        dialog.split = "100m".into();
        dialog.compress_shared = true;
        dialog.parameters = "d=64k".into();
        dialog.password = "secret".into();
        dialog.password_repeat = "secret".into();
    }
    harness.run();
    harness.get_by_label("OK").click();
    harness.run();
    let expected = AddOptions {
        archive: format!("{FOLDER}/notes.7z"),
        paths: vec![format!("{FOLDER}/notes.txt")],
        format: Format::Zip,
        level: Level::Ultra,
        method: Some(sevenz_fm_core::Method::Lzma),
        dict_mb: Some(64),
        threads: Some(4),
        update: UpdateMode::Synchronize,
        password: Some("secret".into()),
        encrypt_filenames: false,
        solid: true,
        split: Some("100m".into()),
        compress_shared: true,
        delete_after: false,
        parameters: Some("d=64k".into()),
    };
    assert_eq!(harness.state().add_options(), expected);
    assert_eq!(calls.lock().unwrap().as_slice(), [add_command(&expected)]);
    assert!(!harness.state().add_dialog.open);
    assert!(harness.state().add_dialog.password.is_empty());
    assert!(harness.state().add_dialog.password_repeat.is_empty());
    assert!(harness.state().is_operation_running(OperationKind::Add));
    assert_eq!(harness.state().status().as_deref(), Some("Adding"));
}

#[test]
fn add_retries_after_a_password_answer() {
    let results = Arc::new(Mutex::new(VecDeque::from([
        Err(io::Error::other(
            "password required: 7zz prompted for a password",
        )),
        Ok(OperationOutcome::Completed),
    ])));
    let calls = Arc::new(Mutex::new(Vec::new()));
    let seen = calls.clone();
    let runner: OperationRunner = Arc::new(move |args, _| {
        seen.lock().unwrap().push(args);
        results.lock().unwrap().pop_front().unwrap()
    });
    let mut harness = harness(folder_app().with_operation_runner(runner));
    harness.run();
    harness.get_by_label("Add").click();
    harness.run();
    let initial = harness.state().add_options();
    harness.get_by_label("OK").click();
    wait_until(&mut harness, |harness| {
        harness.root().query_by_label("Enter password").is_some()
    });
    harness.state_mut().password_prompt.as_mut().unwrap().value = "open-sesame".into();
    harness.get_by_label("OK").click();
    wait_until(&mut harness, |harness| {
        harness.state().status().as_deref() == Some("added")
    });
    let seen = calls.lock().unwrap();
    assert_eq!(seen.len(), 2);
    let retried = AddOptions {
        password: Some("open-sesame".into()),
        ..initial
    };
    assert_eq!(seen[1], add_command(&retried));
    assert_eq!(harness.state().add_options(), retried);
    assert_eq!(
        harness
            .state()
            .remembered_password(Path::new(&format!("{FOLDER}/notes.7z"))),
        Some("open-sesame")
    );
    assert!(!harness.state().is_operation_running(OperationKind::Add));
}

#[test]
fn add_without_a_selection_reports_the_upstream_error() {
    let mut app = folder_app();
    app.table.selection.clear();
    app.dispatch(Command::RequestAdd);
    assert!(
        app.error()
            .as_deref()
            .is_some_and(|error| error.contains("nothing selected"))
    );
    assert!(!app.add_dialog.open);
}

#[test]
fn add_inside_a_mounted_archive_is_refused() {
    let lister: ArchiveLister = Arc::new(|_, _| {
        Ok(vec![Entry {
            path: "one.txt".into(),
            ..Entry::default()
        }])
    });
    let app = App::with_entries(PathBuf::from(FOLDER), Vec::new()).with_archive_lister(lister);
    let mut harness = harness(app);
    harness
        .state_mut()
        .dispatch(Command::OpenArchive(PathBuf::from(ARCHIVE), None));
    wait_until(&mut harness, |harness| {
        harness.state().archive_path() == Some(Path::new(ARCHIVE))
    });
    harness.state_mut().dispatch(Command::RequestAdd);
    assert!(
        harness
            .state()
            .error()
            .is_some_and(|error| error.contains("add is not supported inside an archive"))
    );
    assert!(!harness.state().add_dialog.open);
}

#[test]
fn an_empty_archive_path_or_mismatched_password_is_refused_before_starting_7zz() {
    let calls = Arc::new(Mutex::new(0));
    let seen = calls.clone();
    let runner: OperationRunner = Arc::new(move |_, _| {
        *seen.lock().unwrap() += 1;
        Ok(OperationOutcome::Completed)
    });
    let mut harness = harness(folder_app().with_operation_runner(runner));
    harness.run();
    harness.get_by_label("Add").click();
    harness.run();
    harness.state_mut().add_dialog.archive.clear();
    harness.get_by_label("OK").click();
    harness.run();
    assert!(
        harness
            .state()
            .error()
            .is_some_and(|error| error.contains("choose an archive path first"))
    );
    harness.state_mut().add_dialog.archive = format!("{FOLDER}/notes.7z");
    harness.state_mut().add_dialog.password = "secret".into();
    harness.get_by_label("OK").click();
    harness.run();
    assert!(
        harness
            .state()
            .error()
            .is_some_and(|error| error.contains("passwords do not match"))
    );
    assert_eq!(*calls.lock().unwrap(), 0);
    assert!(harness.state().add_dialog.open);
    assert!(!harness.state().is_operation_running(OperationKind::Add));
}

#[test]
fn encrypt_filenames_without_a_password_is_gated_by_core_validation() {
    let calls = Arc::new(Mutex::new(0));
    let seen = calls.clone();
    let runner: OperationRunner = Arc::new(move |_, _| {
        *seen.lock().unwrap() += 1;
        Ok(OperationOutcome::Completed)
    });
    let mut harness = harness(folder_app().with_operation_runner(runner));
    harness.run();
    harness.get_by_label("Add").click();
    harness.run();
    window(&harness, "Add to Archive")
        .get_by_label("Encrypt file names")
        .click();
    harness.get_by_label("OK").click();
    harness.run();
    assert_eq!(*calls.lock().unwrap(), 0);
    assert!(harness.state().add_dialog.open);
    assert!(
        harness
            .state()
            .error()
            .is_some_and(|error| error.contains("password"))
    );
    assert!(!harness.state().is_operation_running(OperationKind::Add));
}

#[test]
fn cancelling_add_clears_the_password_without_starting_7zz() {
    let calls = Arc::new(Mutex::new(0));
    let seen = calls.clone();
    let runner: OperationRunner = Arc::new(move |_, _| {
        *seen.lock().unwrap() += 1;
        Ok(OperationOutcome::Completed)
    });
    let mut harness = harness(folder_app().with_operation_runner(runner));
    harness.run();
    harness.get_by_label("Add").click();
    harness.run();
    harness.state_mut().add_dialog.password = "secret".into();
    harness.state_mut().add_dialog.password_repeat = "secret".into();
    window(&harness, "Add to Archive")
        .get_by_label("Cancel")
        .click();
    harness.run();
    assert!(!harness.state().add_dialog.open);
    assert!(harness.state().add_dialog.password.is_empty());
    assert!(harness.state().add_dialog.password_repeat.is_empty());
    assert_eq!(*calls.lock().unwrap(), 0);
}

#[test]
fn add_dialog_debug_redacts_both_password_fields() {
    let mut app = folder_app();
    app.dispatch(Command::RequestAdd);
    app.add_dialog.password = "secret".into();
    app.add_dialog.password_repeat = "secret".into();
    let debug = format!("{:?}", app.add_dialog);
    assert!(!debug.contains("secret"), "{debug}");
    assert_eq!(debug.matches("<redacted>").count(), 2, "{debug}");
}
