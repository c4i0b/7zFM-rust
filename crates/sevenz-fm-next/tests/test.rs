use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sevenz_fm_core::{Entry, FsEntry, archive_member_path, test_command_with_paths};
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
            entry("one.7z", false),
            entry("notes.txt", false),
            entry("two.zip", false),
        ],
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

fn labels<'a>(nodes: impl Iterator<Item = egui_kittest::Node<'a>>) -> Vec<String> {
    nodes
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

fn completing_runner(calls: Arc<Mutex<Vec<Vec<String>>>>) -> OperationRunner {
    Arc::new(move |args, _| {
        calls.lock().unwrap().push(args);
        Ok(OperationOutcome::Completed)
    })
}

fn blocking_runner(calls: Arc<Mutex<Vec<Vec<String>>>>) -> OperationRunner {
    Arc::new(move |args, mut control| {
        calls.lock().unwrap().push(args);
        control.wait_for_cancel();
        Ok(OperationOutcome::Cancelled)
    })
}

#[test]
fn toolbar_tests_the_focused_archive_when_nothing_is_selected() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let mut app = folder_app().with_operation_runner(blocking_runner(calls.clone()));
    app.table.selection.toggle(0);
    assert!(app.table.selection.is_empty());
    let mut harness = harness(app);
    harness.run();
    harness.get_by_label("Test").click();
    harness.run();
    let seen = calls.lock().unwrap();
    assert_eq!(seen.len(), 1);
    assert_eq!(
        seen[0],
        test_command_with_paths(Path::new(&format!("{FOLDER}/one.7z")), &[], None)
    );
    assert!(harness.state().is_operation_running(OperationKind::Test));
    assert_eq!(harness.state().status().as_deref(), Some("Testing"));
    assert!(
        harness
            .root()
            .query_by_role_and_label(Role::Window, "Testing")
            .is_some()
    );
}

#[test]
fn toolbar_tests_every_selected_archive_candidate_in_a_folder() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let mut app = folder_app().with_operation_runner(completing_runner(calls.clone()));
    app.table.selection.set([0u64, 2]);
    let mut harness = harness(app);
    harness.run();
    harness.get_by_label("Test").click();
    wait_until(&mut harness, |_| calls.lock().unwrap().len() == 2);
    let seen = calls.lock().unwrap();
    assert_eq!(
        seen.as_slice(),
        [
            test_command_with_paths(Path::new(&format!("{FOLDER}/one.7z")), &[], None),
            test_command_with_paths(Path::new(&format!("{FOLDER}/two.zip")), &[], None),
        ]
    );
}

#[test]
fn a_successful_test_sets_the_upstream_ok_status() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let mut harness = harness(folder_app().with_operation_runner(completing_runner(calls)));
    harness.run();
    harness.get_by_label("Test").click();
    wait_until(&mut harness, |harness| {
        harness.state().status().as_deref() == Some("tested OK")
    });
    assert_eq!(harness.state().error().as_deref(), None);
    assert!(!harness.state().is_operation_running(OperationKind::Test));
    insta::assert_snapshot!(
        labels(harness.root().query_all_by_label_contains("tested OK")).join("\n")
    );
}

#[test]
fn toolbar_tests_selected_entries_inside_a_mounted_archive_folder() {
    let lister: ArchiveLister = Arc::new(|_, _| {
        Ok(vec![
            Entry {
                path: "dir/one.txt".into(),
                attributes: Some("D".into()),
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
    let calls = Arc::new(Mutex::new(Vec::new()));
    let app = App::with_entries(PathBuf::from("/tmp"), Vec::new())
        .with_archive_lister(lister)
        .with_operation_runner(completing_runner(calls.clone()));
    let mut harness = harness(app);
    harness
        .state_mut()
        .dispatch(Command::OpenArchive(PathBuf::from(ARCHIVE), None));
    wait_until(&mut harness, |harness| {
        harness.state().archive_path() == Some(Path::new(ARCHIVE))
    });
    harness.state_mut().dispatch(Command::Activate(1));
    harness.state_mut().dispatch(Command::SelectAll);
    harness.get_by_label("Test").click();
    wait_until(&mut harness, |_| !calls.lock().unwrap().is_empty());
    let seen = calls.lock().unwrap();
    let paths = [archive_member_path("dir", "one.txt")];
    assert_eq!(
        seen[0],
        test_command_with_paths(Path::new(ARCHIVE), &paths, None)
    );
    assert!(seen[0].contains(&"-spd".to_owned()));
}

#[test]
fn no_target_shows_the_upstream_selection_error_without_starting_7zz() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let mut app = folder_app().with_operation_runner(completing_runner(calls.clone()));
    app.table.selection.clear();
    let mut harness = harness(app);
    harness.run();
    harness.get_by_label("Test").click();
    harness.run();
    assert!(calls.lock().unwrap().is_empty());
    assert!(!harness.state().is_operation_running(OperationKind::Test));
    assert!(
        harness
            .state()
            .error()
            .is_some_and(|error| { error == "You must select one or more files" })
    );
    insta::assert_snapshot!(
        labels(
            harness
                .root()
                .query_all_by_label_contains("You must select one or more files")
        )
        .join("\n")
    );
}

#[test]
fn a_second_test_request_is_rejected_visibly() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let mut harness = harness(folder_app().with_operation_runner(blocking_runner(calls.clone())));
    harness.run();
    harness.get_by_label("Test").click();
    wait_until(&mut harness, |harness| {
        harness.state().is_operation_running(OperationKind::Test)
    });
    harness.state_mut().dispatch(Command::RequestTest);
    harness.run();
    assert_eq!(
        harness.state().error().as_deref(),
        Some("a test is already running")
    );
    assert_eq!(calls.lock().unwrap().len(), 1);
    insta::assert_snapshot!(
        labels(
            harness
                .root()
                .query_all_by_label_contains("already running")
        )
        .join("\n")
    );
}

#[test]
fn a_password_failure_retries_the_same_target_with_the_core_builder() {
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
    harness.get_by_label("Test").click();
    wait_until(&mut harness, |harness| {
        harness.root().query_by_label("Enter password").is_some()
    });
    harness.state_mut().password_prompt.as_mut().unwrap().value = "open-sesame".into();
    harness.get_by_label("OK").click();
    wait_until(&mut harness, |harness| {
        harness.state().status().as_deref() == Some("tested OK")
    });
    let seen = calls.lock().unwrap();
    assert_eq!(seen.len(), 2);
    assert_eq!(
        seen[0],
        test_command_with_paths(Path::new(&format!("{FOLDER}/one.7z")), &[], None)
    );
    assert_eq!(
        seen[1],
        test_command_with_paths(
            Path::new(&format!("{FOLDER}/one.7z")),
            &[],
            Some("open-sesame")
        )
    );
    assert_eq!(
        harness
            .state()
            .remembered_password(Path::new(&format!("{FOLDER}/one.7z"))),
        Some("open-sesame")
    );
    assert!(harness.state().password_prompt.is_none());
    assert!(!harness.state().is_operation_running(OperationKind::Test));
}

#[test]
fn cancelling_a_test_stops_the_remaining_targets() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let mut app = folder_app().with_operation_runner(blocking_runner(calls.clone()));
    app.table.selection.set([0u64, 2]);
    let mut harness = harness(app);
    harness.run();
    harness.get_by_label("Test").click();
    wait_until(&mut harness, |harness| {
        harness.state().is_operation_running(OperationKind::Test)
    });
    harness.state_mut().dispatch(Command::RequestCancel);
    harness.run();
    harness.state_mut().dispatch(Command::ConfirmCancel);
    wait_until(&mut harness, |harness| {
        !harness.state().is_operation_running(OperationKind::Test)
    });
    harness.run_steps(5);
    assert_eq!(calls.lock().unwrap().len(), 1);
    assert_eq!(harness.state().status().as_deref(), Some("cancelled"));
}
