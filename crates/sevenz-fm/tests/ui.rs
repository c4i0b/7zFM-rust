use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use sevenz_fm::{App, Command, DialogKind, Op, OpOutcome};
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

const FIXTURE: &str = include_str!("../../../tests/fixtures/sample.slt.txt");

fn app() -> App {
    let entries = sevenz_fm_core::parse_slt(FIXTURE);
    App::from_entries(Some("sample.7z".to_owned()), entries)
}

fn harness(app: &mut App) -> Harness<'_, ()> {
    let builder = Harness::builder()
        .with_size([500.0, 400.0])
        .with_max_steps(16);
    builder.build_ui(move |ui| app.render(ui))
}

fn state_harness(app: App) -> Harness<'static, App> {
    let builder = Harness::builder()
        .with_size([500.0, 400.0])
        .with_max_steps(16);
    builder.build_ui_state(|ui, app: &mut App| app.render(ui), app)
}

fn wait_for(harness: &mut Harness<'static, App>, predicate: impl Fn(&App) -> bool) {
    for _ in 0..500 {
        harness.run();
        if predicate(harness.state()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("condition not met within 5s");
}

fn blocking_dialogs(release: mpsc::Receiver<()>) -> sevenz_fm::DialogsProvider {
    let release = Mutex::new(release);
    Arc::new(move |_kind| {
        let _ = release.lock().unwrap().recv();
        None
    })
}

#[test]
fn renders_archive_path_and_entry_rows() {
    let mut app = app();
    let mut harness = harness(&mut app);
    harness.run();
    let root = harness.root();
    root.get_by_label_contains("sample.7z");
    root.get_by_label_contains("hello.txt");
    root.get_by_label_contains("dir/nested.txt");
    root.get_by_label_contains("23");
}

#[test]
fn renders_error_banner_when_listing_fails() {
    let mut app = App::from_entries(None, Vec::new());
    app.error = Some("7zz exited with 2: cannot open".to_owned());
    let mut harness = harness(&mut app);
    harness.run();
    harness.root().get_by_label_contains("7zz exited with 2");
}

#[test]
fn renders_extract_destination_and_drop_zone() {
    let mut app = app();
    let mut harness = harness(&mut app);
    harness.run();
    let root = harness.root();
    root.get_by_label("Open");
    root.get_by_label_contains("Extract to");
    root.get_by_label_contains("drop entries here to extract them");
}

#[test]
fn clicking_a_row_dispatches_toggle_selection_and_toggles_the_entry() {
    let mut harness = state_harness(app());
    harness.run();
    harness.root().get_by_label("hello.txt").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::ToggleSelection {
            path: "hello.txt".to_owned()
        })
    );
    assert!(harness.state().selected.contains("hello.txt"));
    harness.root().get_by_label("hello.txt").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::ToggleSelection {
            path: "hello.txt".to_owned()
        })
    );
    assert!(!harness.state().selected.contains("hello.txt"));
}

#[test]
fn new_archive_button_dispatches_open_add_dialog_and_renders_it() {
    let mut harness = state_harness(app());
    harness.run();
    harness.root().get_by_label("New archive…").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenAddDialog)
    );
    let root = harness.root();
    root.get_by_label_contains("Add to archive");
    root.get_by_label_contains("Format:");
    root.get_by_label_contains("Level:");
    root.get_by_label_contains("Files:");
    root.get_by_label_contains("Password:");
    root.get_by_label("Add");
}

#[test]
fn add_dialog_requires_archive_path_then_files() {
    let mut harness = state_harness(app());
    harness.run();
    harness.root().get_by_label("New archive…").click();
    harness.run();
    harness.root().get_by_label("Add").click();
    harness.run();
    assert_eq!(harness.state().last_command(), Some(&Command::RequestAdd));
    harness
        .root()
        .get_by_label_contains("choose an archive path first");
    harness.state_mut().add.archive_path = std::env::temp_dir()
        .join("sevenz-fm-ui-add-made.7z")
        .display()
        .to_string();
    harness.run();
    harness.root().get_by_label("Add").click();
    harness.run();
    harness.root().get_by_label_contains("no files selected");
}

#[test]
fn add_dialog_enforces_password_match() {
    let mut harness = state_harness(app());
    harness.run();
    harness.root().get_by_label("New archive…").click();
    harness.run();
    harness.state_mut().add.archive_path = std::env::temp_dir()
        .join("sevenz-fm-ui-add-made.7z")
        .display()
        .to_string();
    harness.state_mut().add.paths = vec![
        std::env::temp_dir()
            .join("sevenz-fm-ui-add-source.txt")
            .display()
            .to_string(),
    ];
    harness.state_mut().add.password = "one".to_owned();
    harness.state_mut().add.password_repeat = "two".to_owned();
    harness.run();
    harness.root().get_by_label("Add").click();
    harness.run();
    harness
        .root()
        .get_by_label_contains("passwords do not match");
}

#[test]
fn add_dialog_summary_reflects_current_options() {
    let mut harness = state_harness(app());
    harness.run();
    harness.root().get_by_label("New archive…").click();
    harness.run();
    harness.state_mut().add.format = sevenz_fm_core::Format::Zip;
    harness.state_mut().add.level = sevenz_fm_core::Level::Store;
    harness.state_mut().add.update = sevenz_fm_core::UpdateMode::UpdateAndAdd;
    harness.run();
    let root = harness.root();
    root.get_by_label_contains("zip");
    root.get_by_label_contains("Store");
    root.get_by_label_contains("Update and add files");
}

#[test]
fn valid_add_request_clears_errors_and_reports_status() {
    let (_release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let mut app = app();
    app.op_runner = Arc::new(move |_op, _control| {
        let _ = gate.lock().unwrap().recv();
        Ok(OpOutcome::Completed)
    });
    let mut harness = state_harness(app);
    harness.run();
    harness.root().get_by_label("New archive…").click();
    harness.run();
    harness.state_mut().add.archive_path = std::env::temp_dir()
        .join("sevenz-fm-ui-add-made.7z")
        .display()
        .to_string();
    harness.state_mut().add.paths = vec![
        std::env::temp_dir()
            .join("sevenz-fm-ui-add-source.txt")
            .display()
            .to_string(),
    ];
    harness.state_mut().add.password = "secret".to_owned();
    harness.state_mut().add.password_repeat = "secret".to_owned();
    harness.run();
    harness.root().get_by_label("Add").click();
    harness.run();
    harness
        .root()
        .get_by_label("Progress")
        .get_by_label_contains("adding 1 items");
}

#[test]
fn extract_without_destination_or_selection_fails_loud() {
    let mut harness = state_harness(app());
    harness.run();
    harness.root().get_by_label("Extract selection").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestExtract { paths: Vec::new() })
    );
    harness
        .root()
        .get_by_label_contains("choose a destination first");
    let app = harness.into_state();
    let mut harness = state_harness(app);
    harness.state_mut().dest = "/tmp/sevenz-fm-ui-test".to_owned();
    harness.run();
    harness.root().get_by_label("Extract selection").click();
    harness.run();
    harness.root().get_by_label_contains("nothing selected");
}

#[test]
fn dispatch_open_archive_reports_listing_failure_when_the_lister_fails() {
    let mut app = App::from_entries(None, Vec::new());
    app.lister = Arc::new(|_path| Err(io::Error::other("7zz exited with 2: cannot open")));
    let mut harness = state_harness(app);
    harness.run();
    harness.state_mut().dispatch(Command::OpenArchive {
        path: "sevenz-fm-ui-missing.7z".to_owned(),
    });
    wait_for(&mut harness, |app| app.error.is_some());
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenArchive {
            path: "sevenz-fm-ui-missing.7z".to_owned()
        })
    );
    harness.root().get_by_label_contains("error:");
    harness.root().get_by_label_contains("7zz exited with 2");
    assert!(harness.state().entries.is_empty());
}

#[test]
fn dispatch_set_destination_renders_the_new_destination() {
    let mut harness = state_harness(app());
    harness.run();
    let dest = std::env::temp_dir()
        .join("sevenz-fm-ui-dest")
        .display()
        .to_string();
    harness
        .state_mut()
        .dispatch(Command::SetDestination { path: dest.clone() });
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetDestination { path: dest.clone() })
    );
    assert_eq!(harness.state().dest, dest);
}

#[test]
fn dispatch_remove_file_from_add_dialog_removes_the_row() {
    let mut harness = state_harness(app());
    harness.run();
    harness.root().get_by_label("New archive…").click();
    harness.run();
    let file = std::env::temp_dir()
        .join("sevenz-fm-ui-remove-me.txt")
        .display()
        .to_string();
    harness.state_mut().add.paths = vec![file.clone()];
    harness.run();
    harness.root().get_by_label_contains(&file);
    harness
        .state_mut()
        .dispatch(Command::RemoveFileFromAddDialog { index: 0 });
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RemoveFileFromAddDialog { index: 0 })
    );
    assert!(harness.state().add.paths.is_empty());
}

#[test]
fn add_dialog_debug_never_leaks_the_passwords() {
    let mut app = App::new(None);
    app.add.open = true;
    app.add.password = "hunter2".to_owned();
    app.add.password_repeat = "hunter2".to_owned();
    let debug = format!("{:?}", app.add);
    assert!(!debug.contains("hunter2"), "{debug}");
    assert!(debug.contains("<redacted>"), "{debug}");
}

#[test]
fn request_add_clears_the_password_fields_after_dispatch() {
    let root = std::env::temp_dir().join("sevenz-fm-pw-clear");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create temp dir");
    std::fs::write(root.join("f.txt"), "data").expect("write file");
    let archive = root.join("arc.7z").display().to_string();

    let mut app = App::new(None);
    app.op_runner = Arc::new(|_op, _control| Ok(OpOutcome::Completed));
    app.add.open = true;
    app.add.archive_path = archive;
    app.add.paths = vec![root.join("f.txt").display().to_string()];
    app.add.password = "secret".to_owned();
    app.add.password_repeat = "secret".to_owned();
    app.dispatch(Command::RequestAdd);
    assert!(app.add.password.is_empty(), "password must be cleared");
    assert!(app.add.password_repeat.is_empty(), "repeat must be cleared");
}

#[test]
fn request_add_rejects_encrypt_filenames_without_password() {
    let mut app = App::new(None);
    app.add.open = true;
    app.add.archive_path = "/tmp/out.7z".to_owned();
    app.add.paths = vec!["/tmp/f.txt".to_owned()];
    app.add.encrypt_filenames = true;
    app.dispatch(Command::RequestAdd);
    let error = app.error.expect("must reject");
    assert!(error.to_lowercase().contains("password"), "{error}");
    assert!(
        app.status.is_none(),
        "no operation may be started (no status set)"
    );
}

#[test]
fn open_button_spawns_a_dialog_worker_without_blocking_render() {
    let (release, gate) = mpsc::channel();
    let mut app = app();
    app.dialogs = blocking_dialogs(gate);
    let mut harness = state_harness(app);
    harness.run();
    harness.root().get_by_label("Open").click();
    harness.run();
    assert_eq!(
        harness.state().dialog_pending,
        Some(DialogKind::OpenArchive)
    );
    assert!(harness.state().error.is_none());
    let _ = release.send(());
}

#[test]
fn extract_browse_button_spawns_a_dialog_worker_without_blocking_render() {
    let (release, gate) = mpsc::channel();
    let mut app = app();
    app.dialogs = blocking_dialogs(gate);
    let mut harness = state_harness(app);
    harness.run();
    harness.root().get_by_label("Browse").click();
    harness.run();
    assert_eq!(
        harness.state().dialog_pending,
        Some(DialogKind::ExtractDestination)
    );
    assert!(harness.state().error.is_none());
    let _ = release.send(());
}

#[test]
fn add_dialog_browse_buttons_spawn_dialog_workers_without_blocking_render() {
    let (release, gate) = mpsc::channel();
    let mut app = app();
    app.dialogs = blocking_dialogs(gate);
    let mut harness = state_harness(app);
    harness.run();
    harness.root().get_by_label("New archive…").click();
    harness.run();
    let window = harness.root().get_by_label("Add to archive");
    window.get_by_label("Browse").click();
    harness.run();
    assert_eq!(
        harness.state().dialog_pending,
        Some(DialogKind::AddArchivePath)
    );
    let _ = release.send(());
    wait_for(&mut harness, |app| app.dialog_pending.is_none());
    harness.root().get_by_label("Add files…").click();
    harness.run();
    assert_eq!(harness.state().dialog_pending, Some(DialogKind::AddFiles));
    let _ = release.send(());
    wait_for(&mut harness, |app| app.dialog_pending.is_none());
    harness.root().get_by_label("Add folder…").click();
    harness.run();
    assert_eq!(harness.state().dialog_pending, Some(DialogKind::AddFolder));
    let _ = release.send(());
}

#[test]
fn open_dialog_outcome_starts_a_listing() {
    let (release, gate) = mpsc::channel();
    let gate = Mutex::new(gate);
    let mut app = App::from_entries(None, Vec::new());
    app.dialogs = Arc::new(|_kind| Some(vec![PathBuf::from("chosen.7z")]));
    app.lister = Arc::new(move |path| {
        assert_eq!(path, "chosen.7z");
        let _ = gate.lock().unwrap().recv();
        Ok(Vec::new())
    });
    let mut harness = state_harness(app);
    harness.run();
    harness.root().get_by_label("Open").click();
    wait_for(&mut harness, |app| {
        app.last_command()
            == Some(&Command::OpenArchive {
                path: "chosen.7z".to_owned(),
            })
    });
    harness.root().get_by_label("chosen.7z");
    assert_eq!(harness.state().status.as_deref(), Some("listing chosen.7z"));
    assert!(harness.state().entries.is_empty());
    let _ = release.send(());
}

#[test]
fn extract_browse_outcome_sets_the_destination() {
    let mut app = app();
    app.dialogs = Arc::new(|kind| match kind {
        DialogKind::ExtractDestination => Some(vec![PathBuf::from("/tmp/sevenz-fm-ui-dest")]),
        _ => None,
    });
    let mut harness = state_harness(app);
    harness.run();
    harness.root().get_by_label("Browse").click();
    wait_for(&mut harness, |app| {
        app.last_command()
            == Some(&Command::SetDestination {
                path: "/tmp/sevenz-fm-ui-dest".to_owned(),
            })
    });
    assert_eq!(harness.state().dest, "/tmp/sevenz-fm-ui-dest");
}

#[test]
fn add_dialog_browse_outcome_sets_the_archive_path() {
    let mut app = app();
    app.dialogs = Arc::new(|kind| match kind {
        DialogKind::AddArchivePath => Some(vec![PathBuf::from("/tmp/sevenz-fm-ui-made.7z")]),
        _ => None,
    });
    let mut harness = state_harness(app);
    harness.run();
    harness.root().get_by_label("New archive…").click();
    harness.run();
    let window = harness.root().get_by_label("Add to archive");
    window.get_by_label("Browse").click();
    wait_for(&mut harness, |app| {
        app.last_command()
            == Some(&Command::SetAddArchivePath {
                path: "/tmp/sevenz-fm-ui-made.7z".to_owned(),
            })
    });
    assert_eq!(
        harness.state().add.archive_path,
        "/tmp/sevenz-fm-ui-made.7z"
    );
}

#[test]
fn add_files_outcome_extends_the_add_dialog_paths() {
    let mut app = app();
    app.dialogs = Arc::new(|kind| match kind {
        DialogKind::AddFiles => Some(vec![
            PathBuf::from("/tmp/sevenz-fm-ui-a.txt"),
            PathBuf::from("/tmp/sevenz-fm-ui-b.txt"),
        ]),
        _ => None,
    });
    let mut harness = state_harness(app);
    harness.run();
    harness.root().get_by_label("New archive…").click();
    harness.run();
    harness.root().get_by_label("Add files…").click();
    wait_for(&mut harness, |app| {
        app.last_command()
            == Some(&Command::AddFilesToAddDialog {
                paths: vec![
                    "/tmp/sevenz-fm-ui-a.txt".to_owned(),
                    "/tmp/sevenz-fm-ui-b.txt".to_owned(),
                ],
            })
    });
    assert_eq!(
        harness.state().add.paths,
        vec!["/tmp/sevenz-fm-ui-a.txt", "/tmp/sevenz-fm-ui-b.txt"]
    );
    harness
        .root()
        .get_by_label_contains("/tmp/sevenz-fm-ui-a.txt");
}

#[test]
fn add_folder_outcome_appends_the_folder() {
    let mut app = app();
    app.dialogs = Arc::new(|kind| match kind {
        DialogKind::AddFolder => Some(vec![PathBuf::from("/tmp/sevenz-fm-ui-folder")]),
        _ => None,
    });
    let mut harness = state_harness(app);
    harness.run();
    harness.root().get_by_label("New archive…").click();
    harness.run();
    harness.root().get_by_label("Add folder…").click();
    wait_for(&mut harness, |app| {
        app.last_command()
            == Some(&Command::AddFolderToAddDialog {
                path: "/tmp/sevenz-fm-ui-folder".to_owned(),
            })
    });
    assert_eq!(
        harness.state().add.paths,
        vec!["/tmp/sevenz-fm-ui-folder".to_owned()]
    );
}

#[test]
fn cancelled_dialog_dispatches_nothing_and_clears_the_pending_state() {
    let mut app = app();
    app.dialogs = Arc::new(|_kind| None);
    let mut harness = state_harness(app);
    harness.run();
    harness.root().get_by_label("Open").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestDialog {
            kind: DialogKind::OpenArchive
        })
    );
    wait_for(&mut harness, |app| app.dialog_pending.is_none());
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestDialog {
            kind: DialogKind::OpenArchive
        })
    );
    assert!(harness.state().error.is_none());
}

#[test]
fn a_second_dialog_request_while_one_is_open_is_rejected() {
    let (release, gate) = mpsc::channel();
    let mut app = app();
    app.dialogs = blocking_dialogs(gate);
    let mut harness = state_harness(app);
    harness.run();
    harness.root().get_by_label("Open").click();
    harness.run();
    harness.root().get_by_label("Open").click();
    harness.run();
    harness
        .root()
        .get_by_label_contains("a file dialog is already open");
    assert_eq!(
        harness.state().dialog_pending,
        Some(DialogKind::OpenArchive)
    );
    let _ = release.send(());
}

#[test]
fn app_new_with_a_path_does_not_block_on_listing() {
    let (release, gate) = mpsc::channel();
    let gate = Mutex::new(gate);
    let entries = sevenz_fm_core::parse_slt(FIXTURE);
    let expected = entries.clone();
    let mut app = App::new(Some("sample.7z".to_owned()));
    assert_eq!(app.entries, Vec::<sevenz_fm_core::Entry>::new());
    app.lister = Arc::new(move |path| {
        assert_eq!(path, "sample.7z");
        let _ = gate.lock().unwrap().recv();
        Ok(expected.clone())
    });
    let mut harness = state_harness(app);
    harness.run();
    assert_eq!(harness.state().status.as_deref(), Some("listing sample.7z"));
    assert!(harness.state().entries.is_empty());
    let _ = release.send(());
    wait_for(&mut harness, |app| !app.entries.is_empty());
    assert_eq!(harness.state().entries, entries);
}

#[test]
fn listing_runs_in_background_and_applies_entries_when_done() {
    let (release, gate) = mpsc::channel();
    let gate = Mutex::new(gate);
    let entries = sevenz_fm_core::parse_slt(FIXTURE);
    let expected = entries.clone();
    let mut app = App::from_entries(None, Vec::new());
    app.lister = Arc::new(move |path| {
        assert_eq!(path, "sample.7z");
        let _ = gate.lock().unwrap().recv();
        Ok(expected.clone())
    });
    let mut harness = state_harness(app);
    harness.run();
    harness.state_mut().dispatch(Command::OpenArchive {
        path: "sample.7z".to_owned(),
    });
    harness.run();
    assert_eq!(harness.state().status.as_deref(), Some("listing sample.7z"));
    assert!(harness.state().entries.is_empty());
    let _ = release.send(());
    wait_for(&mut harness, |app| !app.entries.is_empty());
    assert_eq!(harness.state().status, None);
    assert_eq!(harness.state().entries, entries);
    harness.root().get_by_label_contains("hello.txt");
}

#[test]
fn second_open_archive_while_listing_is_rejected_and_the_first_still_lands() {
    let (release, gate) = mpsc::channel();
    let gate = Mutex::new(gate);
    let entries = sevenz_fm_core::parse_slt(FIXTURE);
    let expected = entries.clone();
    let mut app = App::from_entries(None, Vec::new());
    app.lister = Arc::new(move |path| {
        assert_eq!(path, "first.7z");
        let _ = gate.lock().unwrap().recv();
        Ok(expected.clone())
    });
    let mut harness = state_harness(app);
    harness.run();
    harness.state_mut().dispatch(Command::OpenArchive {
        path: "first.7z".to_owned(),
    });
    harness.run();
    harness.state_mut().dispatch(Command::OpenArchive {
        path: "second.7z".to_owned(),
    });
    harness.run();
    harness
        .root()
        .get_by_label_contains("a listing is already running");
    harness.root().get_by_label("first.7z");
    assert_eq!(harness.state().status.as_deref(), Some("listing first.7z"));
    let _ = release.send(());
    wait_for(&mut harness, |app| !app.entries.is_empty());
    assert_eq!(harness.state().entries, entries);
}

#[test]
fn second_extract_while_one_runs_is_rejected_and_the_first_still_lands() {
    let (release, gate) = mpsc::channel::<Result<(), String>>();
    let gate = Mutex::new(gate);
    let mut app = app();
    app.dest = "/tmp/sevenz-fm-ui-extract".to_owned();
    app.op_runner = Arc::new(move |op, _control| match op {
        Op::Extract { paths, dest, .. } => {
            assert_eq!(paths, vec!["hello.txt".to_owned()]);
            assert_eq!(dest, "/tmp/sevenz-fm-ui-extract");
            match gate.lock().unwrap().recv().unwrap() {
                Ok(()) => Ok(OpOutcome::Completed),
                Err(message) => Err(io::Error::other(message)),
            }
        }
        Op::Add(_) => panic!("unexpected add"),
        Op::Test { .. } => panic!("unexpected test"),
    });
    let mut harness = state_harness(app);
    harness.run();
    harness.root().get_by_label("hello.txt").click();
    harness.run();
    harness.root().get_by_label("Extract 1").click();
    harness.run();
    assert_eq!(
        harness.state().status.as_deref(),
        Some("extracting 1 items")
    );
    harness.root().get_by_label("Extract 1").click();
    harness.run();
    harness
        .root()
        .get_by_label_contains("an extract is already running");
    let _ = release.send(Ok(()));
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("extracted")
    });
}

#[test]
fn second_add_while_one_runs_is_rejected_and_the_first_still_lands() {
    let (release, gate) = mpsc::channel::<Result<(), String>>();
    let gate = Mutex::new(gate);
    let mut app = App::new(None);
    app.op_runner = Arc::new(
        move |_op, _control| match gate.lock().unwrap().recv().unwrap() {
            Ok(()) => Ok(OpOutcome::Completed),
            Err(message) => Err(io::Error::other(message)),
        },
    );
    app.add.open = true;
    app.add.archive_path = "/tmp/sevenz-fm-ui-second-add.7z".to_owned();
    app.add.paths = vec!["/tmp/sevenz-fm-ui-source.txt".to_owned()];
    app.add.password = "secret".to_owned();
    app.add.password_repeat = "secret".to_owned();
    let mut harness = state_harness(app);
    harness.run();
    harness.root().get_by_label("Add").click();
    harness.run();
    assert_eq!(harness.state().status.as_deref(), Some("adding 1 items"));
    assert!(harness.state().add.password.is_empty());
    harness.state_mut().dispatch(Command::RequestAdd);
    harness.run();
    harness
        .root()
        .get_by_label_contains("an add is already running");
    let _ = release.send(Ok(()));
    wait_for(&mut harness, |app| app.status.as_deref() == Some("added"));
}

#[test]
fn worker_error_surfaces_in_the_error_banner() {
    let (release, gate) = mpsc::channel::<Result<(), String>>();
    let gate = Mutex::new(gate);
    let mut app = App::new(None);
    app.op_runner = Arc::new(
        move |_op, _control| match gate.lock().unwrap().recv().unwrap() {
            Ok(()) => Ok(OpOutcome::Completed),
            Err(message) => Err(io::Error::other(message)),
        },
    );
    app.add.open = true;
    app.add.archive_path = "/tmp/sevenz-fm-ui-error-add.7z".to_owned();
    app.add.paths = vec!["/tmp/sevenz-fm-ui-source.txt".to_owned()];
    let mut harness = state_harness(app);
    harness.run();
    harness.root().get_by_label("Add").click();
    harness.run();
    let _ = release.send(Err("7zz exited with 2: cannot open".to_owned()));
    wait_for(&mut harness, |app| app.error.is_some());
    assert_eq!(
        harness.state().error.as_deref(),
        Some("7zz exited with 2: cannot open")
    );
    assert_eq!(harness.state().status, None);
    harness.root().get_by_label_contains("7zz exited with 2");
}

#[test]
fn selection_made_while_an_extract_runs_survives_its_completion() {
    let (release, gate) = mpsc::channel::<Result<(), String>>();
    let gate = Mutex::new(gate);
    let mut app = app();
    app.dest = "/tmp/sevenz-fm-ui-extract".to_owned();
    app.op_runner = Arc::new(
        move |_op, _control| match gate.lock().unwrap().recv().unwrap() {
            Ok(()) => Ok(OpOutcome::Completed),
            Err(message) => Err(io::Error::other(message)),
        },
    );
    let mut harness = state_harness(app);
    harness.run();
    harness.root().get_by_label("hello.txt").click();
    harness.run();
    harness.root().get_by_label("Extract 1").click();
    harness.run();
    assert_eq!(
        harness.state().status.as_deref(),
        Some("extracting 1 items")
    );
    harness.state_mut().dispatch(Command::ToggleSelection {
        path: "dir/nested.txt".to_owned(),
    });
    harness.run();
    let _ = release.send(Ok(()));
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("extracted")
    });
    let selected = harness.state().selected.clone();
    assert!(selected.contains("hello.txt"));
    assert!(selected.contains("dir/nested.txt"));
}

#[test]
fn a_disconnected_listing_worker_surfaces_an_error() {
    let mut app = App::from_entries(None, Vec::new());
    app.lister = Arc::new(|_path| panic!("listing worker died"));
    let mut harness = state_harness(app);
    harness.run();
    harness.state_mut().dispatch(Command::OpenArchive {
        path: "sample.7z".to_owned(),
    });
    wait_for(&mut harness, |app| app.error.is_some());
    let error = harness.state().error.clone().expect("error expected");
    assert!(error.contains("died without reporting"), "{error}");
}

#[test]
fn a_disconnected_extract_worker_surfaces_an_error() {
    let mut app = app();
    app.dest = "/tmp/sevenz-fm-ui-extract".to_owned();
    app.op_runner = Arc::new(|_op, _control| panic!("extract worker died"));
    let mut harness = state_harness(app);
    harness.run();
    harness.root().get_by_label("hello.txt").click();
    harness.run();
    harness.root().get_by_label("Extract 1").click();
    wait_for(&mut harness, |app| app.error.is_some());
    let error = harness.state().error.clone().expect("error expected");
    assert!(error.contains("died without reporting"), "{error}");
}

fn streaming_runner(lines: Vec<String>, cancelled: Arc<AtomicBool>) -> sevenz_fm::OpRunnerProvider {
    Arc::new(move |_op, mut control| {
        for line in &lines {
            control.emit_line(line.clone());
        }
        control.wait_for_cancel();
        cancelled.store(true, Ordering::SeqCst);
        Ok(OpOutcome::Cancelled)
    })
}

fn start_extract(harness: &mut Harness<'static, App>) {
    harness.root().get_by_label("hello.txt").click();
    harness.run();
    harness.root().get_by_label("Extract 1").click();
    harness.run();
}

fn wait_for_rendered(harness: &mut Harness<'static, App>, label: &str) {
    for _ in 0..500 {
        harness.run();
        if harness.root().query_by_label(label).is_some() {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("label not rendered within 5s: {label}");
}

#[test]
fn starting_an_extract_shows_the_progress_dialog_without_blocking() {
    let mut app = app();
    app.dest = "/tmp/sevenz-fm-ui-extract".to_owned();
    app.op_runner = streaming_runner(Vec::new(), Arc::new(AtomicBool::new(false)));
    let mut harness = state_harness(app);
    harness.run();
    start_extract(&mut harness);
    assert_eq!(
        harness.state().status.as_deref(),
        Some("extracting 1 items")
    );
    let window = harness.root().get_by_label("Progress");
    window.get_by_label_contains("extracting 1 items");
    window.get_by_label("Cancel");
}

#[test]
fn streamed_lines_appear_in_the_progress_dialog() {
    let mut app = app();
    app.dest = "/tmp/sevenz-fm-ui-extract".to_owned();
    app.op_runner = streaming_runner(
        vec![
            "line one".to_owned(),
            "line two".to_owned(),
            "line three".to_owned(),
        ],
        Arc::new(AtomicBool::new(false)),
    );
    let mut harness = state_harness(app);
    harness.run();
    start_extract(&mut harness);
    wait_for_rendered(&mut harness, "line three");
    let window = harness.root().get_by_label("Progress");
    window.get_by_label("line one");
    window.get_by_label("line two");
    window.get_by_label("line three");
}

#[test]
fn only_the_last_ten_lines_are_kept_in_the_progress_dialog() {
    let lines: Vec<String> = (1..=12).map(|n| format!("line {n:02}")).collect();
    let mut app = app();
    app.dest = "/tmp/sevenz-fm-ui-extract".to_owned();
    app.op_runner = streaming_runner(lines, Arc::new(AtomicBool::new(false)));
    let mut harness = state_harness(app);
    harness.run();
    start_extract(&mut harness);
    wait_for_rendered(&mut harness, "line 12");
    let window = harness.root().get_by_label("Progress");
    assert!(window.query_by_label("line 01").is_none());
    assert!(window.query_by_label("line 02").is_none());
    window.get_by_label("line 03");
    window.get_by_label("line 12");
}

#[test]
fn cancel_kills_the_operation_reports_cancelled_and_closes_the_dialog() {
    let cancelled = Arc::new(AtomicBool::new(false));
    let mut app = app();
    app.dest = "/tmp/sevenz-fm-ui-extract".to_owned();
    app.op_runner = streaming_runner(vec!["working".to_owned()], cancelled.clone());
    let mut harness = state_harness(app);
    harness.run();
    start_extract(&mut harness);
    wait_for_rendered(&mut harness, "working");
    harness.root().get_by_label("Cancel").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestCancel)
    );
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("cancelled")
    });
    assert!(
        cancelled.load(Ordering::SeqCst),
        "the fake stream must observe the cancel"
    );
    assert!(harness.state().error.is_none());
    assert!(harness.root().query_by_label("Progress").is_none());
    harness.root().get_by_label("hello.txt").click();
    harness.run();
    start_extract(&mut harness);
    assert_eq!(
        harness.state().status.as_deref(),
        Some("extracting 1 items"),
        "the op slot must be free again after cancel"
    );
    assert!(harness.state().error.is_none());
}

#[test]
fn normal_completion_closes_the_dialog_and_reports_extracted() {
    let mut app = app();
    app.dest = "/tmp/sevenz-fm-ui-extract".to_owned();
    app.op_runner = Arc::new(|_op, control| {
        control.emit_line("done line".to_owned());
        Ok(OpOutcome::Completed)
    });
    let mut harness = state_harness(app);
    harness.run();
    start_extract(&mut harness);
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("extracted")
    });
    assert!(harness.state().error.is_none());
    assert!(harness.root().query_by_label("Progress").is_none());
}

#[test]
fn error_completion_shows_the_error_banner_and_closes_the_dialog() {
    let mut app = app();
    app.dest = "/tmp/sevenz-fm-ui-extract".to_owned();
    app.op_runner =
        Arc::new(|_op, _control| Err(io::Error::other("7zz exited with 2: cannot open")));
    let mut harness = state_harness(app);
    harness.run();
    start_extract(&mut harness);
    wait_for(&mut harness, |app| app.error.is_some());
    assert_eq!(
        harness.state().error.as_deref(),
        Some("7zz exited with 2: cannot open")
    );
    assert!(harness.state().status.is_none());
    assert!(harness.root().query_by_label("Progress").is_none());
    harness.root().get_by_label_contains("7zz exited with 2");
}

fn start_test(harness: &mut Harness<'static, App>) {
    harness.root().get_by_label("Test").click();
    harness.run();
}

#[test]
fn test_button_dispatches_request_test_and_shows_the_progress_dialog() {
    let mut app = app();
    app.op_runner = Arc::new(|op, mut control| {
        assert_eq!(
            op,
            Op::Test {
                archive: "sample.7z".to_owned()
            }
        );
        control.emit_line("Testing archive: sample.7z".to_owned());
        control.wait_for_cancel();
        Ok(OpOutcome::Cancelled)
    });
    let mut harness = state_harness(app);
    harness.run();
    start_test(&mut harness);
    assert_eq!(harness.state().last_command(), Some(&Command::RequestTest));
    assert_eq!(harness.state().status.as_deref(), Some("testing sample.7z"));
    let window = harness.root().get_by_label("Progress");
    window.get_by_label_contains("testing sample.7z");
    window.get_by_label("Cancel");
    assert!(harness.state().error.is_none());
}

#[test]
fn test_operation_streams_lines_into_the_progress_dialog() {
    let mut app = app();
    app.op_runner = streaming_runner(
        vec![
            "Testing archive: sample.7z".to_owned(),
            "Everything is Ok".to_owned(),
        ],
        Arc::new(AtomicBool::new(false)),
    );
    let mut harness = state_harness(app);
    harness.run();
    start_test(&mut harness);
    wait_for_rendered(&mut harness, "Everything is Ok");
    let window = harness.root().get_by_label("Progress");
    window.get_by_label("Testing archive: sample.7z");
    window.get_by_label("Everything is Ok");
}

#[test]
fn cancelling_a_test_reports_cancelled_and_closes_the_dialog() {
    let cancelled = Arc::new(AtomicBool::new(false));
    let mut app = app();
    app.op_runner = streaming_runner(vec!["working".to_owned()], cancelled.clone());
    let mut harness = state_harness(app);
    harness.run();
    start_test(&mut harness);
    wait_for_rendered(&mut harness, "working");
    harness.root().get_by_label("Cancel").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestCancel)
    );
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("cancelled")
    });
    assert!(cancelled.load(Ordering::SeqCst));
    assert!(harness.state().error.is_none());
    assert!(harness.root().query_by_label("Progress").is_none());
    start_test(&mut harness);
    assert_eq!(
        harness.state().status.as_deref(),
        Some("testing sample.7z"),
        "the op slot must be free again after cancel"
    );
}

#[test]
fn a_completed_test_reports_tested_ok_and_closes_the_dialog() {
    let mut app = app();
    app.op_runner = Arc::new(|_op, control| {
        control.emit_line("Everything is Ok".to_owned());
        Ok(OpOutcome::Completed)
    });
    let mut harness = state_harness(app);
    harness.run();
    start_test(&mut harness);
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("tested OK")
    });
    assert!(harness.state().error.is_none());
    assert!(harness.root().query_by_label("Progress").is_none());
}

#[test]
fn a_failed_test_lands_in_the_error_banner_and_closes_the_dialog() {
    let mut app = app();
    app.op_runner = Arc::new(|_op, _control| {
        Err(io::Error::other(
            "password required: 7zz prompted for a password, which cannot be answered without a terminal",
        ))
    });
    let mut harness = state_harness(app);
    harness.run();
    start_test(&mut harness);
    wait_for(&mut harness, |app| app.error.is_some());
    assert_eq!(
        harness.state().error.as_deref(),
        Some(
            "password required: 7zz prompted for a password, which cannot be answered without a terminal"
        )
    );
    assert!(harness.state().status.is_none());
    assert!(harness.root().query_by_label("Progress").is_none());
    harness.root().get_by_label_contains("password required");
}

#[test]
fn test_button_without_an_archive_open_fails_loud_and_starts_nothing() {
    let mut app = App::from_entries(None, Vec::new());
    app.op_runner = Arc::new(|_op, _control| panic!("no operation may start"));
    let mut harness = state_harness(app);
    harness.run();
    start_test(&mut harness);
    assert_eq!(harness.state().last_command(), Some(&Command::RequestTest));
    harness.root().get_by_label_contains("no archive open");
    assert!(harness.state().status.is_none());
    assert!(harness.root().query_by_label("Progress").is_none());
}

#[test]
fn second_test_while_one_runs_is_rejected_and_the_first_still_lands() {
    let (release, gate) = mpsc::channel::<Result<(), String>>();
    let gate = Mutex::new(gate);
    let mut app = app();
    app.op_runner = Arc::new(move |op, control| {
        assert_eq!(
            op,
            Op::Test {
                archive: "sample.7z".to_owned()
            }
        );
        control.emit_line("Testing archive: sample.7z".to_owned());
        match gate.lock().unwrap().recv().unwrap() {
            Ok(()) => Ok(OpOutcome::Completed),
            Err(message) => Err(io::Error::other(message)),
        }
    });
    let mut harness = state_harness(app);
    harness.run();
    start_test(&mut harness);
    assert_eq!(harness.state().status.as_deref(), Some("testing sample.7z"));
    harness.state_mut().dispatch(Command::RequestTest);
    harness.run();
    harness
        .root()
        .get_by_label_contains("a test is already running");
    let _ = release.send(Ok(()));
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("tested OK")
    });
}

fn open_file_menu(harness: &mut Harness<'static, App>) {
    harness.root().get_by_label("File").click();
    harness.run();
}

#[test]
fn menu_bar_renders_the_file_menu_and_omits_menus_without_actions() {
    let mut harness = state_harness(app());
    harness.run();
    let root = harness.root();
    root.get_by_label("File");
    for dead in ["Edit", "View", "Favorites", "Tools", "Help"] {
        assert!(
            root.query_by_label(dead).is_none(),
            "{dead} has no dispatchable command and must not be rendered"
        );
    }
    open_file_menu(&mut harness);
    let root = harness.root();
    root.get_by_label("Open archive…");
    root.get_by_label("New archive");
    root.get_by_label("Test archive");
}

#[test]
fn menu_file_open_archive_dispatches_the_open_dialog_request() {
    let (release, gate) = mpsc::channel();
    let mut app = app();
    app.dialogs = blocking_dialogs(gate);
    let mut harness = state_harness(app);
    harness.run();
    open_file_menu(&mut harness);
    harness.root().get_by_label("Open archive…").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestDialog {
            kind: DialogKind::OpenArchive
        })
    );
    let _ = release.send(());
}

#[test]
fn menu_file_new_archive_dispatches_open_add_dialog() {
    let mut harness = state_harness(app());
    harness.run();
    open_file_menu(&mut harness);
    harness.root().get_by_label("New archive").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenAddDialog)
    );
    harness.root().get_by_label_contains("Add to archive");
}

#[test]
fn menu_file_test_archive_dispatches_request_test() {
    let mut app = app();
    app.op_runner = Arc::new(|_op, _control| panic!("no operation may start"));
    let mut harness = state_harness(app);
    harness.run();
    open_file_menu(&mut harness);
    harness.root().get_by_label("Test archive").click();
    harness.run();
    assert_eq!(harness.state().last_command(), Some(&Command::RequestTest));
}

#[test]
fn toolbar_renders_the_shell_buttons_with_labels() {
    let mut harness = state_harness(app());
    harness.run();
    let root = harness.root();
    root.get_by_label("Open");
    root.get_by_label("New archive…");
    root.get_by_label("Extract");
    root.get_by_label("Test");
}

#[test]
fn toolbar_extract_button_dispatches_request_extract_for_the_selection() {
    let mut harness = state_harness(app());
    harness.run();
    harness.root().get_by_label("hello.txt").click();
    harness.run();
    harness.root().get_by_label("Extract").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestExtract {
            paths: vec!["hello.txt".to_owned()]
        })
    );
}

#[test]
fn toolbar_renders_upstream_icons_for_add_extract_and_test_in_order() {
    let mut harness = state_harness(app());
    harness.run();
    let state = harness.state();
    assert_eq!(
        state.icons_rendered,
        vec!["add", "extract", "test"],
        "upstream g_ArchiveButtons order: Add, Extract, Test"
    );
    for (name, bytes) in [
        ("add", sevenz_fm::ICON_ADD),
        ("extract", sevenz_fm::ICON_EXTRACT),
        ("test", sevenz_fm::ICON_TEST),
    ] {
        assert_eq!(bytes.len(), 24 * 24 * 4, "{name} icon must be 24x24 RGBA");
        let opaque = bytes[3..]
            .iter()
            .step_by(4)
            .filter(|alpha| **alpha == 255)
            .count();
        assert!(opaque > 0, "{name} icon glyph must not be empty");
    }
}

#[test]
fn status_bar_renders_archive_path_selection_count_and_op_status() {
    let mut harness = state_harness(app());
    harness.run();
    let root = harness.root();
    root.get_by_label("sample.7z");
    root.get_by_label("0 object(s) selected");
    harness.root().get_by_label("hello.txt").click();
    harness.run();
    harness.root().get_by_label("1 object(s) selected");
}

#[test]
fn status_bar_reports_the_finished_operation_status() {
    let mut app = app();
    app.dest = "/tmp/sevenz-fm-ui-extract".to_owned();
    app.op_runner = Arc::new(|_op, _control| Ok(OpOutcome::Completed));
    let mut harness = state_harness(app);
    harness.run();
    harness.root().get_by_label("hello.txt").click();
    harness.run();
    harness.root().get_by_label("Extract").click();
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("extracted")
    });
    harness.root().get_by_label("extracted");
}

#[test]
fn no_dead_fkey_bindings_dispatch_any_command() {
    let mut harness = state_harness(app());
    harness.run();
    for key in [
        egui::Key::F1,
        egui::Key::F2,
        egui::Key::F5,
        egui::Key::F6,
        egui::Key::F7,
        egui::Key::F9,
        egui::Key::Enter,
        egui::Key::Backspace,
    ] {
        harness.key_down(key);
        harness.key_up(key);
        harness.run();
    }
    assert!(
        harness.state().last_command().is_none(),
        "no accelerator may dispatch before its command exists"
    );
}
