use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, Node};
use sevenz_fm::theme::{self, ThemeId, ThemeMode};
use sevenz_fm::{
    App, Column, Command, DialogKind, ExternalTool, FileOverwrite, FsEntry, FsOp, HELP_URL,
    HashAlgorithm, Locale, Op, OpOutcome, OptionsPage, SortKey, Str, TestTarget, TimeDisplay,
    ViewMode, ViewOption, WorkFolderMode, format_time,
};
use sevenz_fm_core::OverwriteMode;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

const FIXTURE: &str = include_str!("../../../tests/fixtures/sample.slt.txt");

fn app() -> App {
    let entries = sevenz_fm_core::parse_slt(FIXTURE);
    App::from_entries(Some("sample.7z".to_owned()), entries)
}

fn harness(app: &mut App) -> Harness<'_, ()> {
    let builder = Harness::builder()
        .with_size([500.0, 600.0])
        .with_max_steps(16);
    builder.build_ui(move |ui| app.render(ui))
}

fn state_harness(app: App) -> Harness<'static, App> {
    let builder = Harness::builder()
        .with_size([500.0, 600.0])
        .with_max_steps(16);
    builder.build_ui_state(|ui, app: &mut App| app.render(ui), app)
}

fn cjk_harness(app: App) -> Harness<'static, App> {
    let builder = Harness::builder()
        .with_size([500.0, 600.0])
        .with_max_steps(16)
        .with_context_setup(sevenz_fm::install_cjk_font);
    builder.build_ui_state(|ui, app: &mut App| app.render(ui), app)
}

fn tall_harness(app: App) -> Harness<'static, App> {
    let builder = Harness::builder()
        .with_size([500.0, 900.0])
        .with_max_steps(16);
    builder.build_ui_state(|ui, app: &mut App| app.render(ui), app)
}

fn fake_path(parts: &[&str]) -> String {
    parts
        .iter()
        .fold(PathBuf::from("/fake"), |path, name| path.join(name))
        .to_string_lossy()
        .into_owned()
}

#[test]
fn fake_paths_follow_the_native_separator_used_by_panel_joins() {
    assert_eq!(
        fake_path(&["root", "sub"]),
        sevenz_fm_core::child_path(&fake_path(&["root"]), "sub")
    );
    assert_eq!(
        fake_path(&["root", "arc.7z"]),
        Path::new("/fake")
            .join("root")
            .join("arc.7z")
            .to_string_lossy()
    );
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

fn status_bar_has_label(harness: &Harness<'static, App>, label: &str) -> bool {
    harness
        .root()
        .query_all_by_label(label)
        .any(|node| node.rect().min.y > 300.0)
}

fn status_label_rect(harness: &Harness<'static, App>, label: &str) -> egui::Rect {
    harness
        .root()
        .query_all_by_label(label)
        .map(|node| node.rect())
        .find(|rect| rect.min.y > 560.0)
        .unwrap_or_else(|| panic!("missing status-bar label {label}"))
}

fn path_lives_in_one_address_row(harness: &Harness<'static, App>, path: &str) {
    let nodes: Vec<_> = harness.root().query_all_by_value(path).collect();
    assert_eq!(
        nodes
            .iter()
            .filter(|node| node.accesskit_node().role() == Role::TextInput)
            .count(),
        1,
        "the path must occupy one address field, not a second path line"
    );
    assert!(
        nodes.iter().all(|node| node.rect().max.y <= 540.0),
        "the path must not render in the status bar: {nodes:?}"
    );
}

fn blocking_dialogs(release: mpsc::Receiver<()>) -> sevenz_fm::DialogsProvider {
    let release = Mutex::new(release);
    Arc::new(move |_kind| {
        let _ = release.lock().unwrap().recv();
        None
    })
}

#[test]
fn renders_archive_entries_without_a_status_bar_path() {
    let mut app = app();
    assert_eq!(app.archive.as_deref(), Some("sample.7z"));
    let mut harness = harness(&mut app);
    harness.run();
    let root = harness.root();
    assert!(
        root.query_all_by_label_contains("sample.7z")
            .all(|node| node.rect().min.y <= 540.0)
    );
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
fn bottom_area_has_no_inline_extract_strip_or_drop_zone() {
    let mut app = app();
    let mut harness = harness(&mut app);
    harness.run();
    let root = harness.root();
    root.get_by_label("Add");
    assert!(root.query_by_label("Extract to:").is_none());
    assert!(root.query_by_label("Browse").is_none());
    assert!(root.query_by_label("Extract selection").is_none());
    assert!(
        root.query_by_label_contains("drop entries here to extract them")
            .is_none()
    );
    let count = root.get_by_label_contains("object(s) selected").rect();
    assert!(
        count.max.y > 560.0,
        "the four-part status bar must stay on the bottom edge: {count:?}"
    );
    assert!(
        root.query_all_by_label_contains("sample.7z")
            .all(|node| node.rect().min.y <= 540.0)
    );
    assert!(
        root.query_all_by_label("0 / 7 object(s) selected")
            .any(|node| node.rect().min.y > 540.0)
    );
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
fn add_toolbar_button_dispatches_open_add_dialog_and_renders_it_parity_tb_add() {
    let mut harness = state_harness(app());
    harness.run();
    harness.root().get_by_label("Add").click();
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
}

#[test]
fn add_dialog_requires_an_archive_path_before_starting() {
    let mut harness = state_harness(app());
    harness.run();
    click_file_menu(&mut harness, "New archive");
    harness.run();
    harness
        .root()
        .get_by_label("Add to archive")
        .get_by_label("Add")
        .click();
    harness.run();
    assert_eq!(harness.state().last_command(), Some(&Command::RequestAdd));
    harness
        .root()
        .get_by_label_contains("choose an archive path first");
}

#[test]
fn add_dialog_enforces_password_match() {
    let mut harness = state_harness(app());
    harness.run();
    click_file_menu(&mut harness, "New archive");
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
    harness
        .root()
        .get_by_label("Add to archive")
        .get_by_label("Add")
        .click();
    harness.run();
    harness
        .root()
        .get_by_label_contains("passwords do not match");
}

#[test]
fn add_dialog_summary_reflects_current_options() {
    let mut harness = state_harness(app());
    harness.run();
    click_file_menu(&mut harness, "New archive");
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
fn add_dialog_renders_the_upstream_option_and_encryption_fields() {
    let mut harness = state_harness(app());
    harness.run();
    click_file_menu(&mut harness, "New archive");
    harness.run();
    let dialog = harness.root().get_by_label("Add to archive");
    dialog.get_by_label("Options");
    dialog.get_by_label("Delete files after compression");
    dialog.get_by_label("Compress shared files");
    dialog.get_by_label("Parameters:");
    dialog.get_by_label("Encryption");
    dialog.get_by_label("Password:");
    dialog.get_by_label("Repeat:");
    dialog.get_by_label("Show password");
    dialog.get_by_label("Cancel");
    dialog.get_by_label("Help");
}

#[test]
fn add_dialog_show_password_cancel_and_help_dispatch() {
    let mut harness = state_harness(app());
    harness.run();
    click_file_menu(&mut harness, "New archive");
    harness.run();
    harness
        .root()
        .get_by_label("Add to archive")
        .get_by_label("Show password")
        .click();
    harness.run();
    assert!(harness.state().add.show_password);
    let cancels = harness.root().query_all_by_label("Cancel").count();
    assert_eq!(cancels, 1, "one cancel button in the add dialog");
    harness
        .root()
        .get_by_label("Add to archive")
        .get_by_label("Cancel")
        .click();
    harness.run();
    assert_eq!(harness.state().last_command(), Some(&Command::CancelAdd));
    assert!(!harness.state().add.open);
    harness.state_mut().dispatch(Command::OpenAddDialog);
    harness.run();
    harness
        .root()
        .get_by_label("Add to archive")
        .get_by_label("Help")
        .click();
    harness.run();
    assert_eq!(harness.state().last_command(), Some(&Command::ShowHelp));
}

#[test]
fn add_dialog_option_fields_reach_the_core_runner() {
    let seen = Arc::new(Mutex::new(None));
    let capture = seen.clone();
    let mut app = app();
    app.op_runner = Arc::new(move |op, _control| {
        *capture.lock().unwrap() = Some(op.clone());
        Ok(OpOutcome::Completed)
    });
    app.add.open = true;
    app.add.archive_path = "/tmp/arc.7z".to_owned();
    app.add.paths = vec!["/tmp/source.txt".to_owned()];
    app.add.compress_shared = true;
    app.add.delete_after = true;
    app.add.parameters = "d=64k".to_owned();
    app.dispatch(Command::RequestAdd);
    for _ in 0..500 {
        if seen.lock().unwrap().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let op = seen.lock().unwrap().clone().expect("add was dispatched");
    match op {
        Op::Add(options) => {
            assert!(options.compress_shared);
            assert!(options.delete_after);
            assert_eq!(options.parameters.as_deref(), Some("d=64k"));
        }
        other => panic!("expected add, got {other:?}"),
    }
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
    click_file_menu(&mut harness, "New archive");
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
    harness
        .root()
        .get_by_label("Add to archive")
        .get_by_label("Add")
        .click();
    harness.run();
    harness
        .root()
        .get_by_label("Progress")
        .get_by_label_contains("adding 1 items");
}

#[test]
fn toolbar_extract_with_no_typed_destination_opens_the_dialog_and_dispatches_the_selection() {
    let seen = Arc::new(Mutex::new(Vec::<Op>::new()));
    let recorded = seen.clone();
    let mut app = app();
    app.op_runner = Arc::new(move |op, _control| {
        recorded.lock().unwrap().push(op);
        Ok(OpOutcome::Completed)
    });
    let mut harness = state_harness(app);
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
    assert!(harness.state().error.is_none());
    assert!(harness.state().extract.open);
    assert_eq!(harness.state().extract.archive, "sample.7z");
    assert_eq!(harness.state().extract.items, vec!["hello.txt"]);
    let expected_dest = std::env::current_dir()
        .unwrap()
        .join("sample")
        .display()
        .to_string();
    assert_eq!(harness.state().extract.dest, expected_dest);
    harness
        .root()
        .get_by_label_contains("Extract : sample.7z")
        .get_by_label("OK")
        .click();
    harness.run();
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("extracted")
    });
    assert_eq!(
        seen.lock().unwrap().as_slice(),
        &[Op::Extract {
            archive: "sample.7z".to_owned(),
            paths: vec!["hello.txt".to_owned()],
            dest: expected_dest,
            password: None,
            overwrite: None,
            eliminate_dup: true,
        }]
    );
}

#[test]
fn extract_dialog_renders_upstream_path_overwrite_and_password_fields_parity_s_extract_overwrite_ask_parity_s_extract_overwrite_rename_parity_s_extract_overwrite_rename_existing_parity_s_extract_overwrite_skip_existing_parity_s_extract_overwrite_without_prompt_parity_s_extract_paths_full_parity_s_extract_paths_no()
 {
    let mut app = app();
    app.extract.open = true;
    app.extract.archive = "sample.7z".to_owned();
    let mut harness = state_harness(app);
    harness.run();
    {
        let window = harness.root().get_by_label_contains("Extract : sample.7z");
        window.get_by_label("Path mode:");
        window.get_by_label("Full pathnames");
        window.get_by_label("No pathnames");
        window.get_by_label("Eliminate duplication of root folder");
        window.get_by_label("Overwrite mode:");
    }
    harness.root().get_by_role(Role::ComboBox).click();
    harness.run();
    harness.root().get_by_label("Ask before overwrite");
    harness.root().get_by_label("Overwrite without prompt");
    harness.root().get_by_label("Skip existing files");
    harness.root().get_by_label("Auto rename");
    harness.root().get_by_label("Auto rename existing files");
    harness.key_down(egui::Key::Escape);
    harness.key_up(egui::Key::Escape);
    harness.run();
    let window = harness.root().get_by_label_contains("Extract : sample.7z");
    window.get_by_label("Password");
    window.get_by_label("Show password");
    window.get_by_label("Help");
}

#[test]
fn extract_dialog_fields_reach_the_runner_and_password_is_cleared() {
    let seen = Arc::new(Mutex::new(None));
    let capture = seen.clone();
    let mut app = app();
    app.op_runner = Arc::new(move |op, _control| {
        *capture.lock().unwrap() = Some(op.clone());
        Ok(OpOutcome::Completed)
    });
    app.extract.open = true;
    app.extract.archive = "sample.7z".to_owned();
    app.extract.dest = "/tmp/out".to_owned();
    app.extract.password = Some("secret".to_owned());
    app.extract.eliminate_dup = false;
    app.extract.overwrite = Some(OverwriteMode::Overwrite);
    app.dispatch(Command::SubmitPanelExtract);
    for _ in 0..500 {
        if seen.lock().unwrap().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let op = seen
        .lock()
        .unwrap()
        .clone()
        .expect("extract was dispatched");
    assert_eq!(
        op,
        Op::Extract {
            archive: "sample.7z".to_owned(),
            paths: Vec::new(),
            dest: "/tmp/out".to_owned(),
            password: Some("secret".to_owned()),
            overwrite: Some(OverwriteMode::Overwrite),
            eliminate_dup: false,
        }
    );
    assert!(app.extract.password.is_none(), "password must be cleared");
}

#[test]
fn dispatch_open_archive_reports_listing_failure_when_the_lister_fails() {
    let mut app = App::from_entries(None, Vec::new());
    app.lister =
        Arc::new(|_path, _password| Err(io::Error::other("7zz exited with 2: cannot open")));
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
fn set_panel_extract_destination_updates_the_dialog_field() {
    let mut app = app();
    app.extract.open = true;
    app.extract.archive = "sample.7z".to_owned();
    let mut harness = state_harness(app);
    harness.run();
    let dest = std::env::temp_dir()
        .join("sevenz-fm-ui-dest")
        .display()
        .to_string();
    harness
        .state_mut()
        .dispatch(Command::SetPanelExtractDestination { path: dest.clone() });
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetPanelExtractDestination { path: dest.clone() })
    );
    assert_eq!(harness.state().extract.dest, dest);
}

#[test]
fn dispatch_remove_file_from_add_dialog_removes_the_row() {
    let mut harness = state_harness(app());
    harness.run();
    click_file_menu(&mut harness, "New archive");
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
    let mut app = App::new(None);
    app.op_runner = Arc::new(|_op, _control| Ok(OpOutcome::Completed));
    app.add.open = true;
    app.add.archive_path = "/tmp/arc.7z".to_owned();
    app.add.paths = vec!["/tmp/f.txt".to_owned()];
    app.add.password = "secret".to_owned();
    app.add.password_repeat = "secret".to_owned();
    app.dispatch(Command::RequestAdd);
    assert!(app.add.password.is_empty(), "password must be cleared");
    assert!(app.add.password_repeat.is_empty(), "repeat must be cleared");
}

#[test]
fn file_menu_open_spawns_a_dialog_worker_without_blocking_render() {
    let (release, gate) = mpsc::channel();
    let mut app = app();
    app.dialogs = blocking_dialogs(gate);
    let mut harness = state_harness(app);
    harness.run();
    click_file_menu(&mut harness, "Open archive…");
    harness.run();
    assert_eq!(
        harness.state().dialog_pending,
        Some(DialogKind::OpenArchive)
    );
    assert!(harness.state().error.is_none());
    let _ = release.send(());
}

#[test]
fn extract_dialog_browse_button_spawns_a_dialog_worker_without_blocking_render() {
    let (release, gate) = mpsc::channel();
    let mut app = app();
    app.dialogs = blocking_dialogs(gate);
    app.extract.open = true;
    app.extract.archive = "sample.7z".to_owned();
    let mut harness = state_harness(app);
    harness.run();
    harness
        .root()
        .get_by_label_contains("Extract : sample.7z")
        .get_by_label("...")
        .click();
    harness.run();
    assert_eq!(
        harness.state().dialog_pending,
        Some(DialogKind::PanelExtractDestination)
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
    click_file_menu(&mut harness, "New archive");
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
    app.lister = Arc::new(move |path, _password| {
        assert_eq!(path, "chosen.7z");
        let _ = gate.lock().unwrap().recv();
        Ok(Vec::new())
    });
    let mut harness = state_harness(app);
    harness.run();
    click_file_menu(&mut harness, "Open archive…");
    wait_for(&mut harness, |app| {
        app.last_command()
            == Some(&Command::OpenArchive {
                path: "chosen.7z".to_owned(),
            })
    });
    assert_eq!(harness.state().archive.as_deref(), Some("chosen.7z"));
    assert_eq!(harness.state().status.as_deref(), Some("listing chosen.7z"));
    assert!(harness.state().entries.is_empty());
    let _ = release.send(());
}

#[test]
fn extract_dialog_browse_outcome_sets_the_destination() {
    let mut app = app();
    app.dialogs = Arc::new(|kind| match kind {
        DialogKind::PanelExtractDestination => Some(vec![PathBuf::from("/tmp/sevenz-fm-ui-dest")]),
        _ => None,
    });
    app.extract.open = true;
    app.extract.archive = "sample.7z".to_owned();
    let mut harness = state_harness(app);
    harness.run();
    harness
        .root()
        .get_by_label_contains("Extract : sample.7z")
        .get_by_label("...")
        .click();
    wait_for(&mut harness, |app| {
        app.last_command()
            == Some(&Command::SetPanelExtractDestination {
                path: "/tmp/sevenz-fm-ui-dest".to_owned(),
            })
    });
    assert_eq!(harness.state().extract.dest, "/tmp/sevenz-fm-ui-dest");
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
    click_file_menu(&mut harness, "New archive");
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
    click_file_menu(&mut harness, "New archive");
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
    click_file_menu(&mut harness, "New archive");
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
    click_file_menu(&mut harness, "Open archive…");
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
    click_file_menu(&mut harness, "Open archive…");
    harness.run();
    click_file_menu(&mut harness, "Open archive…");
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
    app.lister = Arc::new(move |path, _password| {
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
    app.lister = Arc::new(move |path, _password| {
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
    app.lister = Arc::new(move |path, _password| {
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
    assert_eq!(harness.state().archive.as_deref(), Some("first.7z"));
    assert_eq!(harness.state().status.as_deref(), Some("listing first.7z"));
    let _ = release.send(());
    wait_for(&mut harness, |app| !app.entries.is_empty());
    assert_eq!(harness.state().entries, entries);
}

#[test]
fn second_extract_while_one_runs_is_rejected_and_the_first_still_lands() {
    let (release, gate) = mpsc::channel::<Result<(), String>>();
    let gate = Mutex::new(gate);
    let expected_dest = std::env::current_dir()
        .unwrap()
        .join("sample")
        .display()
        .to_string();
    let mut app = app();
    app.op_runner = Arc::new(move |op, _control| match op {
        Op::Extract { paths, dest, .. } => {
            assert_eq!(paths, vec!["hello.txt".to_owned()]);
            assert_eq!(dest, expected_dest);
            match gate.lock().unwrap().recv().unwrap() {
                Ok(()) => Ok(OpOutcome::Completed),
                Err(message) => Err(io::Error::other(message)),
            }
        }
        Op::Add(_) => panic!("unexpected add"),
        Op::Test { .. } => panic!("unexpected test"),
        _ => panic!("unexpected engine operation"),
    });
    let mut harness = state_harness(app);
    harness.run();
    harness.root().get_by_label("hello.txt").click();
    harness.run();
    submit_toolbar_extract(&mut harness);
    assert_eq!(
        harness.state().status.as_deref(),
        Some("extracting 1 items")
    );
    submit_toolbar_extract(&mut harness);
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
    harness
        .root()
        .get_by_label("Add to archive")
        .get_by_label("Add")
        .click();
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
    harness
        .root()
        .get_by_label("Add to archive")
        .get_by_label("Add")
        .click();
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
    submit_toolbar_extract(&mut harness);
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
    app.lister = Arc::new(|_path, _password| panic!("listing worker died"));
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
    app.op_runner = Arc::new(|_op, _control| panic!("extract worker died"));
    let mut harness = state_harness(app);
    harness.run();
    harness.root().get_by_label("hello.txt").click();
    harness.run();
    submit_toolbar_extract(&mut harness);
    wait_for(&mut harness, |app| app.error.is_some());
    let error = harness.state().error.clone().expect("error expected");
    assert!(error.contains("died without reporting"), "{error}");
}

fn emit_then_complete(
    lines: Vec<String>,
    gate: Option<mpsc::Receiver<()>>,
    in_flight: Arc<AtomicBool>,
) -> sevenz_fm::OpRunnerProvider {
    let gate = gate.map(Mutex::new);
    Arc::new(move |_op, control| {
        in_flight.store(true, Ordering::SeqCst);
        for line in &lines {
            control.emit_line(line.clone());
        }
        if let Some(gate) = &gate {
            let _ = gate.lock().unwrap().recv();
        }
        in_flight.store(false, Ordering::SeqCst);
        Ok(OpOutcome::Completed)
    })
}

fn cancelable(lines: Vec<String>, cancelled: Arc<AtomicBool>) -> sevenz_fm::OpRunnerProvider {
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
    submit_toolbar_extract(harness);
}

fn submit_toolbar_extract(harness: &mut Harness<'static, App>) {
    harness.root().get_by_label("Extract").click();
    harness.run();
    harness
        .root()
        .get_by_label_contains("Extract : ")
        .get_by_label("OK")
        .click();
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

fn confirm_cancel(harness: &mut Harness<'static, App>) {
    let question = Str::ProgressAskCancel.text(Locale::En);
    wait_for_rendered(harness, question);
    harness
        .root()
        .get_by_label(question)
        .get_by_label(Str::Yes.text(Locale::En))
        .click();
    harness.run();
}

#[test]
fn starting_an_extract_shows_the_progress_dialog_without_blocking() {
    let (release, gate) = mpsc::channel::<()>();
    let mut app = app();
    app.op_runner = emit_then_complete(Vec::new(), Some(gate), Arc::new(AtomicBool::new(false)));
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
    let _ = release.send(());
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("extracted")
    });
}

#[test]
fn streamed_lines_appear_in_the_progress_dialog() {
    let (release, gate) = mpsc::channel::<()>();
    let mut app = app();
    app.op_runner = emit_then_complete(
        vec![
            "line one".to_owned(),
            "line two".to_owned(),
            "line three".to_owned(),
        ],
        Some(gate),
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
    let _ = release.send(());
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("extracted")
    });
}

#[test]
fn only_the_last_ten_lines_are_kept_in_the_progress_dialog_parity_d_progressdialog2_render() {
    let (release, gate) = mpsc::channel::<()>();
    let lines: Vec<String> = (1..=12).map(|n| format!("line {n:02}")).collect();
    let mut app = app();
    app.op_runner = emit_then_complete(lines, Some(gate), Arc::new(AtomicBool::new(false)));
    let mut harness = state_harness(app);
    harness.run();
    start_extract(&mut harness);
    wait_for_rendered(&mut harness, "line 12");
    let window = harness.root().get_by_label("Progress");
    assert!(window.query_by_label("line 01").is_none());
    assert!(window.query_by_label("line 02").is_none());
    window.get_by_label("line 03");
    window.get_by_label("line 12");
    let _ = release.send(());
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("extracted")
    });
}

#[test]
fn progress_dialog_displays_file_and_error_counts_from_streamed_lines_parity_d_progressdialog2_render()
 {
    let (release, gate) = mpsc::channel::<()>();
    let mut app = app();
    app.op_runner = emit_then_complete(
        vec![
            "1 folder, 2 files, 39 bytes (1 KiB)".to_owned(),
            "Errors: 1".to_owned(),
            "Everything is Ok".to_owned(),
        ],
        Some(gate),
        Arc::new(AtomicBool::new(false)),
    );
    let mut harness = state_harness(app);
    harness.run();
    start_extract(&mut harness);
    wait_for_rendered(&mut harness, "Everything is Ok");
    let window = harness.root().get_by_label("Progress");
    window.get_by_label("Files:");
    window.get_by_label("2");
    window.get_by_label("Errors:");
    window.get_by_label("1");
    let _ = release.send(());
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("extracted")
    });
}

#[test]
fn progress_dialog_shows_the_latest_streamed_line_as_the_status_parity_d_progressdialog2_render() {
    let (release, gate) = mpsc::channel::<()>();
    let mut app = app();
    app.op_runner = emit_then_complete(
        vec![
            "archive/hello.txt".to_owned(),
            "Everything is Ok".to_owned(),
        ],
        Some(gate),
        Arc::new(AtomicBool::new(false)),
    );
    let mut harness = state_harness(app);
    harness.run();
    start_extract(&mut harness);
    wait_for_rendered(&mut harness, "Everything is Ok");
    let window = harness.root().get_by_label("Progress");
    window.get_by_label("Status:");
    window.get_by_label("Everything is Ok");
    let _ = release.send(());
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("extracted")
    });
}

#[test]
fn cancel_asks_for_confirmation_before_killing_the_process_parity_s_progress_ask_cancel() {
    let cancelled = Arc::new(AtomicBool::new(false));
    let mut app = app();
    app.op_runner = cancelable(vec!["working".to_owned()], cancelled.clone());
    let mut harness = state_harness(app);
    harness.run();
    start_extract(&mut harness);
    wait_for_rendered(&mut harness, "working");
    harness
        .root()
        .get_by_label("Progress")
        .get_by_label("Cancel")
        .click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestCancel)
    );
    let question = Str::ProgressAskCancel.text(Locale::En);
    let dialog = harness.root().get_by_label(question);
    dialog.get_by_label(Str::Yes.text(Locale::En));
    dialog.get_by_label(Str::No.text(Locale::En));
    assert!(!cancelled.load(Ordering::SeqCst));
    assert_eq!(
        harness.state().status.as_deref(),
        Some("extracting 1 items")
    );
    confirm_cancel(&mut harness);
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::ConfirmCancel)
    );
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("cancelled")
    });
    assert!(cancelled.load(Ordering::SeqCst));
    assert!(harness.root().query_by_label(question).is_none());
    assert!(harness.root().query_by_label("Progress").is_none());
}

#[test]
fn dismissing_cancel_confirmation_keeps_the_operation_running_parity_s_progress_ask_cancel() {
    let cancelled = Arc::new(AtomicBool::new(false));
    let mut app = app();
    app.op_runner = cancelable(vec!["working".to_owned()], cancelled.clone());
    let mut harness = state_harness(app);
    harness.run();
    start_extract(&mut harness);
    wait_for_rendered(&mut harness, "working");
    let question = Str::ProgressAskCancel.text(Locale::En);
    harness
        .root()
        .get_by_label("Progress")
        .get_by_label("Cancel")
        .click();
    harness.run();
    harness
        .root()
        .get_by_label(question)
        .get_by_label(Str::No.text(Locale::En))
        .click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::DismissCancel)
    );
    assert!(harness.root().query_by_label(question).is_none());
    assert!(!cancelled.load(Ordering::SeqCst));
    assert!(harness.root().query_by_label("Progress").is_some());
    harness
        .root()
        .get_by_label("Progress")
        .get_by_label("Cancel")
        .click();
    harness.run();
    confirm_cancel(&mut harness);
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("cancelled")
    });
    assert!(cancelled.load(Ordering::SeqCst));
}

#[test]
fn cancel_kills_the_operation_reports_cancelled_and_closes_the_dialog() {
    let cancelled = Arc::new(AtomicBool::new(false));
    let mut app = app();
    app.op_runner = cancelable(vec!["working".to_owned()], cancelled.clone());
    let mut harness = state_harness(app);
    harness.run();
    start_extract(&mut harness);
    wait_for_rendered(&mut harness, "working");
    harness
        .root()
        .get_by_label("Progress")
        .get_by_label("Cancel")
        .click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestCancel)
    );
    confirm_cancel(&mut harness);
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
fn a_completed_stream_leaves_no_blocked_fake_worker() {
    let in_flight = Arc::new(AtomicBool::new(false));
    let mut app = app();
    app.op_runner = emit_then_complete(vec!["done line".to_owned()], None, in_flight.clone());
    let mut harness = state_harness(app);
    harness.run();
    start_extract(&mut harness);
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("extracted")
    });
    assert!(
        !in_flight.load(Ordering::SeqCst),
        "a completing fake must not leave a worker waiting"
    );
    assert!(harness.root().query_by_label("Progress").is_none());
}

#[test]
fn error_completion_shows_the_error_banner_and_closes_the_dialog() {
    let mut app = app();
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
    assert!(
        !harness.state().overwrite_prompt.open,
        "unrelated errors must not offer the overwrite dialog"
    );
    harness.root().get_by_label_contains("7zz exited with 2");
}

fn start_test(harness: &mut Harness<'static, App>) {
    harness.root().get_by_label("Test").click();
    harness.run();
}

#[test]
fn test_toolbar_button_dispatches_request_test_and_shows_the_progress_dialog_parity_tb_test_dispatch_parity_d_progressdialog2()
 {
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let mut app = app();
    app.op_runner = Arc::new(move |op, control| {
        assert_eq!(
            op,
            Op::Test {
                targets: vec![TestTarget {
                    archive: "sample.7z".to_owned(),
                    paths: Vec::new(),
                }],
                password: None,
            }
        );
        control.emit_line("Testing archive: sample.7z".to_owned());
        let _ = gate.lock().unwrap().recv();
        Ok(OpOutcome::Completed)
    });
    let mut harness = state_harness(app);
    harness.run();
    start_test(&mut harness);
    assert_eq!(harness.state().last_command(), Some(&Command::RequestTest));
    assert_eq!(harness.state().status.as_deref(), Some("testing sample.7z"));
    let window = harness.root().get_by_label("Testing");
    window.get_by_label_contains("testing sample.7z");
    window.get_by_label("Cancel");
    assert!(harness.state().error.is_none());
    let _ = release.send(());
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("tested OK")
    });
}

#[test]
fn test_progress_window_uses_the_upstream_testing_caption_parity_s_progress_testing() {
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let mut app = app();
    app.op_runner = Arc::new(move |_op, control| {
        control.emit_line("working".to_owned());
        let _ = gate.lock().unwrap().recv();
        Ok(OpOutcome::Completed)
    });
    let mut harness = state_harness(app);
    harness.run();
    start_test(&mut harness);
    harness
        .root()
        .get_by_label("Testing")
        .get_by_label("Cancel");
    let _ = release.send(());
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("tested OK")
    });
}

fn test_panel_app() -> App {
    let mut app = App::new(None);
    app.fs_lister = Arc::new(|path: String| {
        Ok(match path.as_str() {
            p if p == fake_path(&["root"]) => vec![
                fs_entry("one.7z", false, Some(100), None),
                fs_entry("two.7z", false, Some(100), None),
                fs_entry("note.txt", false, Some(5), None),
            ],
            _ => Vec::new(),
        })
    });
    app.panels[0].path = fake_path(&["root"]);
    app.panel_count = 1;
    app
}

fn recording_test_app() -> (App, Arc<Mutex<Vec<Op>>>, mpsc::Sender<()>) {
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let seen = Arc::new(Mutex::new(Vec::<Op>::new()));
    let recorded = seen.clone();
    let mut app = test_panel_app();
    app.op_runner = Arc::new(move |op, control| {
        recorded.lock().unwrap().push(op.clone());
        control.emit_line("working".to_owned());
        let _ = gate.lock().unwrap().recv();
        Ok(OpOutcome::Completed)
    });
    (app, seen, release)
}

#[test]
fn test_dispatches_every_selected_archive_from_the_focused_panel_parity_tb_test() {
    let (app, seen, release) = recording_test_app();
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "one.7z".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "two.7z".to_owned(),
        ctrl: true,
        shift: false,
    });
    harness.run();
    harness.root().get_by_label("Test").click();
    harness.run();
    wait_for(&mut harness, |_| seen.lock().unwrap().len() == 1);
    assert_eq!(
        seen.lock().unwrap().as_slice(),
        &[Op::Test {
            targets: vec![
                TestTarget {
                    archive: fake_path(&["root", "one.7z"]),
                    paths: Vec::new(),
                },
                TestTarget {
                    archive: fake_path(&["root", "two.7z"]),
                    paths: Vec::new(),
                },
            ],
            password: None,
        }]
    );
    assert_eq!(
        harness.state().status.as_deref(),
        Some("testing 2 archives")
    );
    let _ = release.send(());
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("tested OK")
    });
}

#[test]
fn test_uses_the_focused_item_when_nothing_is_selected_parity_tb_test() {
    let (app, seen, release) = recording_test_app();
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().panels[0].selection.focused_row = Some("two.7z".to_owned());
    harness.run();
    harness.root().get_by_label("Test").click();
    wait_for(&mut harness, |_| seen.lock().unwrap().len() == 1);
    assert_eq!(
        seen.lock().unwrap().as_slice(),
        &[Op::Test {
            targets: vec![TestTarget {
                archive: fake_path(&["root", "two.7z"]),
                paths: Vec::new(),
            }],
            password: None,
        }]
    );
    assert_eq!(
        harness.state().status.as_deref(),
        Some(format!("testing {}", fake_path(&["root", "two.7z"])).as_str())
    );
    let _ = release.send(());
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("tested OK")
    });
}

#[test]
fn test_tests_selected_entries_inside_a_mounted_archive_parity_cli_t() {
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let seen = Arc::new(Mutex::new(Vec::<Op>::new()));
    let recorded = seen.clone();
    let mut app = archive_panel_app();
    app.op_runner = Arc::new(move |op, control| {
        recorded.lock().unwrap().push(op.clone());
        control.emit_line("working".to_owned());
        let _ = gate.lock().unwrap().recv();
        Ok(OpOutcome::Completed)
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    enter_dir(&mut harness, "arc.7z");
    wait_for_mount(&mut harness, &fake_path(&["root", "arc.7z"]));
    enter_dir(&mut harness, "dir");
    wait_for(&mut harness, |app| {
        app.panels[0].path
            == sevenz_fm_core::virtual_display(&fake_path(&["root", "arc.7z"]), "dir")
    });
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "nested.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    harness.root().get_by_label("Test").click();
    harness.run();
    wait_for(&mut harness, |_| seen.lock().unwrap().len() == 1);
    assert_eq!(
        seen.lock().unwrap().as_slice(),
        &[Op::Test {
            targets: vec![TestTarget {
                archive: fake_path(&["root", "arc.7z"]),
                paths: vec!["dir/nested.txt".to_owned()],
            }],
            password: None,
        }]
    );
    let _ = release.send(());
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("tested OK")
    });
}

#[test]
fn test_operation_streams_lines_into_the_progress_dialog() {
    let (release, gate) = mpsc::channel::<()>();
    let mut app = app();
    app.op_runner = emit_then_complete(
        vec![
            "Testing archive: sample.7z".to_owned(),
            "Everything is Ok".to_owned(),
        ],
        Some(gate),
        Arc::new(AtomicBool::new(false)),
    );
    let mut harness = state_harness(app);
    harness.run();
    start_test(&mut harness);
    wait_for_rendered(&mut harness, "Everything is Ok");
    let window = harness.root().get_by_label("Testing");
    window.get_by_label("Testing archive: sample.7z");
    window.get_by_label("Everything is Ok");
    let _ = release.send(());
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("tested OK")
    });
}

#[test]
fn cancelling_a_test_reports_cancelled_and_closes_the_dialog() {
    let cancelled = Arc::new(AtomicBool::new(false));
    let mut app = app();
    app.op_runner = cancelable(vec!["working".to_owned()], cancelled.clone());
    let mut harness = state_harness(app);
    harness.run();
    start_test(&mut harness);
    wait_for_rendered(&mut harness, "working");
    harness
        .root()
        .get_by_label("Testing")
        .get_by_label("Cancel")
        .click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestCancel)
    );
    confirm_cancel(&mut harness);
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("cancelled")
    });
    assert!(cancelled.load(Ordering::SeqCst));
    assert!(harness.state().error.is_none());
    assert!(harness.root().query_by_label("Testing").is_none());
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
    assert!(harness.root().query_by_label("Testing").is_none());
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
    assert!(harness.root().query_by_label("Testing").is_none());
    assert!(harness.state().password_prompt.open);
    assert!(
        harness
            .root()
            .query_all_by_label_contains("password required")
            .count()
            >= 1
    );
}

#[test]
fn test_without_a_target_shows_the_upstream_select_files_error_parity_s_select_files() {
    let mut app = App::from_entries(None, Vec::new());
    app.op_runner = Arc::new(|_op, _control| panic!("no operation may start"));
    let mut harness = state_harness(app);
    harness.run();
    start_test(&mut harness);
    assert_eq!(harness.state().last_command(), Some(&Command::RequestTest));
    harness
        .root()
        .get_by_label_contains("You must select one or more files");
    assert!(harness.state().status.is_none());
    assert!(harness.root().query_by_label("Testing").is_none());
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
                targets: vec![TestTarget {
                    archive: "sample.7z".to_owned(),
                    paths: Vec::new(),
                }],
                password: None,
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

fn click_file_menu(harness: &mut Harness<'static, App>, label: &str) {
    open_file_menu(harness);
    harness.root().get_by_label(label).click();
    harness.run();
}

#[test]
fn menu_bar_uses_the_upstream_menu_order_parity_m_file_parity_m_edit_parity_m_view_parity_m_favorites_parity_m_tools_parity_m_help()
 {
    let mut harness = state_harness(app());
    harness.run();
    let menu = harness.root().query_by_role(Role::Menu).expect("menu bar");
    let labels: Vec<String> = menu
        .children()
        .map(|node| {
            node.accesskit_node()
                .label()
                .expect("menu caption")
                .to_owned()
        })
        .collect();
    assert_eq!(
        labels,
        ["File", "Edit", "View", "Favorites", "Tools", "Help"]
    );
}

#[test]
fn menu_bar_renders_every_upstream_menu_bar_parity_m_file_parity_m_edit_parity_m_tools_parity_m_view_parity_m_favorites_parity_m_help()
 {
    let mut harness = state_harness(app());
    harness.run();
    let root = harness.root();
    for label in ["File", "Edit", "View", "Favorites", "Tools", "Help"] {
        root.get_by_label(label);
    }
    open_file_menu(&mut harness);
    let root = harness.root();
    root.get_by_label("Open archive…");
    root.get_by_label("New archive");
    root.get_by_label("Test archive");
}

#[test]
fn menu_file_open_archive_dispatches_the_open_dialog_request_parity_m_open() {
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
fn toolbar_shows_exactly_the_seven_upstream_bitmap_buttons_in_order_parity_tb_add_parity_tb_extract_parity_tb_test_parity_tb_copy_to_parity_tb_move_to_parity_tb_delete_parity_tb_properties()
 {
    let mut harness = state_harness(app());
    harness.run();
    let root = harness.root();
    let labels: Vec<String> = root
        .query_all_by_role(Role::Button)
        .filter(|node| {
            let rect = node.rect();
            rect.min.y > 31.0 && rect.max.y < 100.0
        })
        .map(|node| {
            node.accesskit_node()
                .label()
                .expect("toolbar button label")
                .to_owned()
        })
        .collect();
    assert_eq!(
        labels,
        ["Add", "Extract", "Test", "Copy", "Move", "Delete", "Info"]
    );
    assert!(root.query_by_label("Open").is_none());
    assert!(root.query_by_label("New archive…").is_none());
}

#[test]
fn file_menu_keeps_open_and_new_archive_commands_after_the_toolbar_cleanup_parity_m_open() {
    let (release, gate) = mpsc::channel();
    let mut app = app();
    app.dialogs = blocking_dialogs(gate);
    let mut harness = state_harness(app);
    harness.run();
    click_file_menu(&mut harness, "Open archive…");
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestDialog {
            kind: DialogKind::OpenArchive
        })
    );
    click_file_menu(&mut harness, "New archive");
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenAddDialog)
    );
    let _ = release.send(());
}

#[test]
fn toolbar_extract_button_dispatches_request_extract_for_the_selection_parity_tb_extract_dispatch()
{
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
fn toolbar_renders_upstream_icons_for_add_extract_and_test_in_order_parity_bm_add2_parity_bm_extract2_parity_bm_test2()
 {
    let mut harness = state_harness(app());
    harness.run();
    let state = harness.state();
    assert_eq!(
        &state.icons_rendered[..3],
        &["add", "extract", "test"],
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
fn toolbar_button_rect_gaps_are_numeric_parity_tb_add_parity_tb_extract_parity_tb_test_parity_cfg_toolbar_spacing()
 {
    let mut harness = state_harness(app());
    harness.run();
    let root = harness.root();
    let add = root.get_by_label("Add").rect();
    let extract = root.get_by_label("Extract").rect();
    let test = root.get_by_label("Test").rect();
    let first_gap = extract.min.x - add.max.x;
    let second_gap = test.min.x - extract.max.x;
    assert!((6.0..=10.0).contains(&first_gap));
    assert!((6.0..=10.0).contains(&second_gap));
    assert!((first_gap - second_gap).abs() < 0.5);
    assert_eq!(add.height(), test.height());
}

#[test]
fn standard_toolbar_renders_upstream_bitmap_icons_in_copy_move_delete_info_order_parity_bm_copy2_parity_bm_move2_parity_bm_delete2_parity_bm_info2()
 {
    let mut harness = state_harness(app());
    harness.run();
    assert_eq!(
        harness.state().icons_rendered,
        vec!["add", "extract", "test", "copy", "move", "delete", "info"],
        "upstream g_ArchiveButtons then g_StandardButtons"
    );
    for (name, bytes) in [
        ("copy", sevenz_fm::ICON_COPY),
        ("move", sevenz_fm::ICON_MOVE),
        ("delete", sevenz_fm::ICON_DELETE),
        ("info", sevenz_fm::ICON_INFO),
    ] {
        assert_eq!(bytes.len(), 24 * 24 * 4, "{name} icon must be 24x24 RGBA");
        let opaque = bytes[3..]
            .iter()
            .step_by(4)
            .filter(|alpha| **alpha == 255)
            .count();
        assert!(opaque > 0, "{name} icon glyph must not be empty");
    }
    let root = harness.root();
    for label in ["Copy", "Move", "Delete", "Info"] {
        root.get_by_label(label);
    }
}

#[test]
fn standard_toolbar_button_rect_gaps_are_numeric_parity_cfg_toolbar_spacing() {
    let mut harness = state_harness(app());
    harness.run();
    let root = harness.root();
    let rects: Vec<_> = ["Add", "Extract", "Test", "Copy", "Move", "Delete", "Info"]
        .iter()
        .map(|label| root.get_by_label(label).rect())
        .collect();
    let gaps: Vec<f32> = rects
        .windows(2)
        .map(|pair| pair[1].min.x - pair[0].max.x)
        .collect();
    for gap in &gaps {
        assert!((6.0..=10.0).contains(gap), "toolbar gap {gap}");
    }
    let first = gaps[0];
    for gap in &gaps[1..] {
        assert!(
            (first - gap).abs() < 0.5,
            "unequal toolbar gaps {first} vs {gap}"
        );
    }
    for rect in &rects {
        assert_eq!(rect.height(), rects[0].height());
    }
}

#[test]
fn toolbar_bitmaps_live_in_eguis_cached_texture_lifecycle() {
    type TextureCache = egui::cache::FramePublisher<
        egui::Id,
        (egui::ImageData, egui::TextureOptions, egui::TextureHandle),
    >;
    let ids = [
        "icon-add",
        "icon-extract",
        "icon-test",
        "icon-copy",
        "icon-move",
        "icon-delete",
        "icon-info",
    ];
    let mut harness = state_harness(app());
    harness.run();
    let resolutions: Vec<_> = harness.ctx.memory_mut(|memory| {
        let cache = memory.caches.cache::<TextureCache>();
        ids.iter()
            .map(|id| {
                cache
                    .get(&egui::Id::unique(*id))
                    .map(|(_, _, handle)| handle.resolution())
            })
            .collect()
    });
    assert_eq!(
        resolutions,
        vec![Some([24, 24]); 7],
        "every upstream toolbar bitmap must be a cached egui texture"
    );
    let root = harness.root();
    let labels: Vec<String> = root
        .query_all_by_role(Role::Button)
        .filter(|node| {
            let rect = node.rect();
            rect.min.y > 31.0 && rect.max.y < 100.0
        })
        .map(|node| {
            node.accesskit_node()
                .label()
                .expect("toolbar button label")
                .to_owned()
        })
        .collect();
    assert_eq!(
        labels,
        ["Add", "Extract", "Test", "Copy", "Move", "Delete", "Info"]
    );
    let add = root.get_by_label("Add").rect();
    let extract = root.get_by_label("Extract").rect();
    let gap = extract.min.x - add.max.x;
    assert!((6.0..=10.0).contains(&gap), "toolbar gap {gap}");
    harness.state_mut().view_options.show_archive_toolbar = false;
    harness.state_mut().view_options.show_standard_toolbar = false;
    harness.run();
    harness.run();
    let still_cached = harness.ctx.memory_mut(|memory| {
        let cache = memory.caches.cache::<TextureCache>();
        ids.iter()
            .any(|id| cache.get(&egui::Id::unique(*id)).is_some())
    });
    assert!(!still_cached, "unused toolbar textures must be evicted");
}

#[test]
fn status_bar_shows_upstream_selected_total_and_size_date_cells_parity_s_n_selected_items() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    assert!(status_bar_has_label(&harness, "0 / 5 object(s) selected"));
    harness.root().get_by_label("alpha.txt").click();
    harness.run();
    assert!(status_bar_has_label(&harness, "1 / 5 object(s) selected"));
    assert!(status_bar_has_label(&harness, "100"));
    assert!(status_bar_has_label(
        &harness,
        &format_time(200, TimeDisplay::Minute)
    ));
    harness
        .root()
        .get_by_label("beta.txt")
        .click_modifiers(egui::Modifiers::CTRL);
    harness.run();
    assert!(status_bar_has_label(&harness, "2 / 5 object(s) selected"));
    assert!(status_bar_has_label(&harness, "150"));
    assert!(status_bar_has_label(
        &harness,
        &format_time(300, TimeDisplay::Minute)
    ));
}

#[test]
fn status_bar_places_the_four_upstream_cells_at_fixed_part_boundaries() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.root().get_by_label("alpha.txt").click();
    harness.run();
    harness
        .root()
        .get_by_label("beta.txt")
        .click_modifiers(egui::Modifiers::CTRL);
    harness.run();
    let count = status_label_rect(&harness, "2 / 5 object(s) selected");
    let total = status_label_rect(&harness, "150");
    let focused = status_label_rect(&harness, "50");
    let date = status_label_rect(&harness, &format_time(300, TimeDisplay::Minute));
    let left = count.min.x;
    assert!(
        (total.min.x - left - 220.0).abs() < 2.0,
        "part 1: {total:?}"
    );
    assert!(
        (focused.min.x - left - 320.0).abs() < 2.0,
        "part 2: {focused:?}"
    );
    assert!((date.min.x - left - 420.0).abs() < 2.0, "part 3: {date:?}");
    for rect in [count, total, focused, date] {
        assert!(rect.min.y > 560.0 && rect.max.y <= 600.0, "{rect:?}");
        assert!(rect.height() <= 18.0, "status row must be thin: {rect:?}");
    }
}

#[test]
fn app_zoom_and_native_dpi_keep_logical_geometry_and_scale_pixels() {
    let sample = |zoom: bool, native: f32| {
        let builder = Harness::builder()
            .with_size([500.0, 600.0])
            .with_max_steps(16)
            .with_pixels_per_point(native);
        let builder = if zoom {
            builder.with_context_setup(|ctx| ctx.set_zoom_factor(sevenz_fm::DEFAULT_ZOOM))
        } else {
            builder
        };
        let mut harness =
            builder.build_ui_state(|ui, app: &mut App| app.render(ui), default_panel_app());
        harness.run();
        wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
        harness.root().get_by_label("alpha.txt").click();
        harness.run();
        harness
            .root()
            .get_by_label("beta.txt")
            .click_modifiers(egui::Modifiers::CTRL);
        harness.run();
        let count = status_label_rect(&harness, "2 / 5 object(s) selected");
        let total = status_label_rect(&harness, "150");
        let focused = status_label_rect(&harness, "50");
        let date = status_label_rect(&harness, &format_time(300, TimeDisplay::Minute));
        let left = count.min.x;
        let row = |name: &str| {
            harness
                .root()
                .query_all_by_label(name)
                .map(|node| node.rect())
                .find(|rect| rect.min.y < 560.0)
                .unwrap_or_else(|| panic!("missing detail row {name}"))
        };
        let pitch = row("beta.txt").min.y - row("alpha.txt").min.y;
        (
            harness.ctx.pixels_per_point(),
            pitch,
            total.min.x - left,
            focused.min.x - left,
            date.min.x - left,
        )
    };

    let base = sample(false, 1.0);
    let zoomed = sample(true, 1.0);
    let hidpi = sample(false, 1.25);
    assert_eq!(sevenz_fm::DEFAULT_ZOOM, 1.25);
    assert_eq!(base.0, 1.0);
    assert!((zoomed.0 - 1.25).abs() < 1e-6, "app zoom ppp: {zoomed:?}");
    assert!((hidpi.0 - 1.25).abs() < 1e-6, "native dpi ppp: {hidpi:?}");
    assert!((base.1 - 17.0).abs() < 0.01, "17px pitch: {base:?}");
    assert!((base.2 - 220.0).abs() < 2.0, "part 1: {base:?}");
    assert!((base.3 - 320.0).abs() < 2.0, "part 2: {base:?}");
    assert!((base.4 - 420.0).abs() < 2.0, "part 3: {base:?}");
    for (name, scaled) in [("app zoom", zoomed), ("native dpi", hidpi)] {
        assert!(
            (scaled.1 - base.1).abs() < 0.01,
            "{name} row pitch: {base:?} vs {scaled:?}"
        );
        for (index, (expected, actual)) in [base.2, base.3, base.4]
            .iter()
            .zip([scaled.2, scaled.3, scaled.4])
            .enumerate()
        {
            assert!(
                (expected - actual).abs() < 0.01,
                "{name} status boundary {index}: {base:?} vs {scaled:?}"
            );
        }
    }
}

#[test]
fn status_bar_never_renders_the_focused_path() {
    let mut app = default_panel_app();
    app.panel_count = 1;
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    let path = fake_path(&["root"]);
    let root = harness.root();
    assert!(
        root.query_all_by_label(&path)
            .all(|node| node.rect().min.y <= 540.0)
    );
    assert!(
        root.query_all_by_value(&path)
            .all(|node| node.rect().min.y <= 540.0)
    );
}

#[test]
fn status_bar_has_boundary_dividers_and_no_cell_frames() {
    let mut app = selected_panel_app();
    app.status = Some("done".to_owned());
    let shapes = structural_shapes(&mut app, [900.0, 600.0]);
    let mut dividers = Vec::new();
    let mut framed = false;
    for clipped in &shapes {
        match &clipped.shape {
            egui::Shape::LineSegment { points, .. }
                if (points[0].x - points[1].x).abs() < 0.5
                    && points[0].y >= 560.0
                    && points[1].y <= 600.0 =>
            {
                dividers.push((points[0].x + points[1].x) / 2.0);
            }
            egui::Shape::Rect(shape) if shape.stroke.width > 0.0 && shape.rect.min.y >= 560.0 => {
                framed = true;
            }
            _ => {}
        }
    }
    for boundary in [220.0, 320.0, 420.0] {
        assert!(
            dividers.iter().any(|x| (x - boundary).abs() <= 1.0),
            "missing status divider at {boundary}: {dividers:?}"
        );
    }
    assert!(!framed, "status cells must not be framed");
}

#[test]
fn status_diagnostics_stay_visible_inside_the_last_part() {
    let mut app = default_panel_app();
    app.panel_count = 1;
    app.status = Some("done".to_owned());
    app.error = Some("oops".to_owned());
    app.native_wayland_notice = true;
    let mut harness = sized_harness([1200.0, 600.0], app);
    harness.run();
    let labels = [
        "done".to_owned(),
        Str::ErrorPrefix.fmt(Locale::En, &[("{error}", "oops")]),
        Str::WaylandDropNotice.text(Locale::En).to_owned(),
    ];
    let left = status_label_rect(&harness, "0 / 5 object(s) selected")
        .min
        .x;
    for label in &labels {
        let rect = status_label_rect(&harness, label);
        assert!(
            rect.min.x >= left + 420.0 && rect.max.x <= 1200.0,
            "diagnostic {label} must render inside the last part: {rect:?}"
        );
    }
}

#[test]
fn status_bar_renders_selection_count_without_an_archive_path() {
    let mut harness = state_harness(app());
    harness.run();
    assert_eq!(harness.state().archive.as_deref(), Some("sample.7z"));
    assert!(harness.root().query_by_label("sample.7z").is_none());
    harness.root().get_by_label("0 / 7 object(s) selected");
    harness.root().get_by_label("hello.txt").click();
    harness.run();
    harness.root().get_by_label("1 / 7 object(s) selected");
}

#[test]
fn status_bar_reports_the_finished_operation_status() {
    let mut app = app();
    app.op_runner = Arc::new(|_op, _control| Ok(OpOutcome::Completed));
    let mut harness = state_harness(app);
    harness.run();
    start_extract(&mut harness);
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
        egui::Key::F2,
        egui::Key::F5,
        egui::Key::F6,
        egui::Key::F7,
        egui::Key::Enter,
        egui::Key::Backspace,
    ] {
        harness.key_down(key);
        harness.key_up(key);
        harness.run();
    }
    assert!(
        harness.state().last_command().is_none(),
        "no accelerator without a command may dispatch in the archive view"
    );
    harness.key_down(egui::Key::F9);
    harness.key_up(egui::Key::F9);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::TogglePanels),
        "F9 toggles the panels even while an archive is open"
    );
}

fn fs_entry(name: &str, is_dir: bool, size: Option<u64>, modified: Option<u64>) -> FsEntry {
    FsEntry {
        name: name.to_owned(),
        is_dir,
        size,
        modified,
        created: None,
        folders: None,
        files: None,
        archive: None,
    }
}

fn root_entries() -> Vec<FsEntry> {
    vec![
        fs_entry("sub", true, None, Some(400)),
        fs_entry("zdir", true, None, Some(100)),
        fs_entry("alpha.txt", false, Some(100), Some(200)),
        fs_entry("beta.txt", false, Some(50), Some(300)),
        fs_entry("middle.txt", false, Some(75), Some(250)),
    ]
}

fn sub_entries() -> Vec<FsEntry> {
    vec![fs_entry("inner.txt", false, Some(10), Some(10))]
}

fn other_entries() -> Vec<FsEntry> {
    vec![fs_entry("gamma.txt", false, Some(7), Some(7))]
}

fn fs_map() -> sevenz_fm::FsListerProvider {
    Arc::new(|path: String| {
        Ok(match path.as_str() {
            "/" => vec![fs_entry("fake", true, None, None)],
            "/fake" => vec![
                fs_entry("root", true, None, None),
                fs_entry("other", true, None, None),
            ],
            p if p == fake_path(&["root"]) => root_entries(),
            p if p == fake_path(&["root", "sub"]) => sub_entries(),
            p if p == fake_path(&["other"]) => other_entries(),
            _ => panic!("unexpected listing path: {path}"),
        })
    })
}

fn hidden_fs_map() -> sevenz_fm::FsListerProvider {
    Arc::new(|path: String| {
        Ok(match path.as_str() {
            "/" => vec![fs_entry("fake", true, None, None)],
            "/fake" => vec![
                fs_entry("root", true, None, None),
                fs_entry(".hidden_dir", true, None, None),
                fs_entry("other", true, None, None),
            ],
            p if p == fake_path(&["root"]) => {
                let mut entries = root_entries();
                entries.push(fs_entry("arc.7z", false, Some(500), Some(1)));
                entries.push(fs_entry(".secret", false, Some(9), Some(150)));
                entries.push(fs_entry(".config", true, None, Some(160)));
                entries
            }
            p if p == fake_path(&["root", "sub"]) => sub_entries(),
            p if p == fake_path(&["other"]) => other_entries(),
            _ => panic!("unexpected listing path: {path}"),
        })
    })
}

fn hidden_panel_app() -> App {
    let mut app = App::new(None);
    app.fs_lister = hidden_fs_map();
    app.panels[0].path = fake_path(&["root"]);
    app.panels[1].path = fake_path(&["other"]);
    app.panel_count = 2;
    app
}

fn dotfile_archive_entries() -> Vec<sevenz_fm_core::Entry> {
    let mut entries = archive_entries();
    entries.push(archive_entry(".member.txt", false, Some(4)));
    entries.push(archive_entry(".hdir/inside.txt", false, Some(5)));
    entries
}

fn hidden_archive_app() -> App {
    let mut app = hidden_panel_app();
    app.mount = Arc::new(|request| Ok(mount_outcome(&request, dotfile_archive_entries())));
    app
}

fn default_panel_app() -> App {
    let mut app = App::new(None);
    app.fs_lister = fs_map();
    app.panels[0].path = fake_path(&["root"]);
    app.panels[1].path = fake_path(&["other"]);
    app
}

fn panel_app() -> App {
    let mut app = default_panel_app();
    app.panel_count = 2;
    app
}

fn single_panel(harness: &mut Harness<'static, App>) {
    harness.state_mut().dispatch(Command::TogglePanels);
    harness.run();
}

fn tree_on(harness: &mut Harness<'static, App>) {
    harness.state_mut().dispatch(Command::ToggleTree);
    harness.run();
}

fn show_dots_on(harness: &mut Harness<'static, App>) {
    harness.state_mut().dispatch(Command::SetViewOption {
        option: ViewOption::ShowDots,
        enabled: true,
    });
    harness.run();
}

fn enter_dir(harness: &mut Harness<'static, App>, name: &str) {
    harness.root().get_by_label(name).click();
    harness.run();
    harness.key_down(egui::Key::Enter);
    harness.key_up(egui::Key::Enter);
    harness.run();
}

fn tree_marked(harness: &Harness<'static, App>, path: &str) -> bool {
    harness
        .root()
        .get_by_label(&format!("tree {path}"))
        .accesskit_node()
        .toggled()
        == Some(egui::accesskit::Toggled::True)
}

#[test]
fn panels_list_their_start_folders_asynchronously_and_render_rows() {
    let (release, gate) = mpsc::channel();
    let gate = Mutex::new(gate);
    let mut app = App::new(None);
    app.fs_lister = Arc::new(move |path: String| {
        if path == fake_path(&["root"]) || path == fake_path(&["other"]) {
            let _ = gate.lock().unwrap().recv();
        }
        Ok(match path.as_str() {
            "/" => vec![fs_entry("fake", true, None, None)],
            "/fake" => vec![
                fs_entry("root", true, None, None),
                fs_entry("other", true, None, None),
            ],
            p if p == fake_path(&["root"]) => root_entries(),
            p if p == fake_path(&["other"]) => other_entries(),
            _ => panic!("unexpected listing path: {path}"),
        })
    });
    app.panels[0].path = fake_path(&["root"]);
    app.panels[1].path = fake_path(&["other"]);
    app.panel_count = 2;
    let mut harness = state_harness(app);
    harness.run();
    let root = harness.root();
    root.get_by_label_contains(&format!("listing {}", fake_path(&["root"])));
    root.get_by_label_contains(&format!("listing {}", fake_path(&["other"])));
    assert!(harness.state().panels[0].entries.is_empty());
    let _ = release.send(());
    let _ = release.send(());
    wait_for(&mut harness, |app| {
        !app.panels[0].entries.is_empty() && !app.panels[1].entries.is_empty()
    });
    show_dots_on(&mut harness);
    let root = harness.root();
    path_lives_in_one_address_row(&harness, &fake_path(&["root"]));
    root.get_by_label("alpha.txt");
    root.get_by_label("gamma.txt");
    assert_eq!(
        root.query_all_by_label("..").count(),
        2,
        "each panel shows the parent entry when the option is on"
    );
}

#[test]
fn fresh_app_starts_with_one_panel_parity_cfg_panel_default() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    assert_eq!(harness.state().panel_count, 1);
    harness.root().get_by_label("alpha.txt");
    assert!(
        harness.root().query_by_label("gamma.txt").is_none(),
        "the second panel is hidden before F9"
    );
}

#[test]
fn f9_toggles_between_dual_and_single_panel_parity_m_view_two_panels() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.root().get_by_label("alpha.txt");
    harness.key_down(egui::Key::F9);
    harness.key_up(egui::Key::F9);
    harness.run();
    assert_eq!(harness.state().last_command(), Some(&Command::TogglePanels));
    assert_eq!(harness.state().panel_count, 2);
    assert!(
        !harness.state().view_options.show_tree,
        "F9 must stay on dual panels, not bind the tree"
    );
    harness.root().get_by_label("gamma.txt");
    harness.key_down(egui::Key::F9);
    harness.key_up(egui::Key::F9);
    harness.run();
    assert_eq!(harness.state().panel_count, 1);
    assert!(
        harness.root().query_by_label("gamma.txt").is_none(),
        "the unfocused panel is hidden in single-panel mode"
    );
}

#[test]
fn the_folder_tree_is_hidden_by_default_and_the_list_spans_the_panel() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    assert!(!harness.state().view_options.show_tree);
    let root = harness.root();
    assert!(root.query_by_label("tree /").is_none());
    for section in [
        Str::SidebarArchive,
        Str::SidebarBookmarks,
        Str::SidebarFilesystem,
        Str::SidebarHistory,
        Str::SidebarOpen,
    ] {
        assert!(
            root.query_by_label(section.text(Locale::En)).is_none(),
            "no sidebar section may render while the tree is off"
        );
    }
    let full_width_row = root.get_by_label("alpha.txt").rect();
    let mut with_tree = state_harness(default_panel_app());
    with_tree.run();
    wait_for(&mut with_tree, |app| !app.panels[0].entries.is_empty());
    tree_on(&mut with_tree);
    let narrow_row = with_tree.root().get_by_label("alpha.txt").rect();
    assert!(
        full_width_row.width() > narrow_row.width() + 50.0,
        "the default list must use the width the sidebar takes when on: {} -> {}",
        narrow_row.width(),
        full_width_row.width()
    );
}

#[test]
fn ctrl_b_toggles_the_folder_tree_while_f9_stays_on_dual_panels() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.key_press_modifiers(egui::Modifiers::CTRL, egui::Key::B);
    harness.run();
    assert_eq!(harness.state().last_command(), Some(&Command::ToggleTree));
    assert!(harness.state().view_options.show_tree);
    harness.root().get_by_label("tree /");
    harness
        .root()
        .get_by_label(Str::SidebarArchive.text(Locale::En));
    harness.key_press_modifiers(egui::Modifiers::CTRL, egui::Key::B);
    harness.run();
    assert!(!harness.state().view_options.show_tree);
    assert!(harness.root().query_by_label("tree /").is_none());
    harness.key_down(egui::Key::F9);
    harness.key_up(egui::Key::F9);
    harness.run();
    assert_eq!(harness.state().last_command(), Some(&Command::TogglePanels));
    assert_eq!(harness.state().panel_count, 2);
    assert!(!harness.state().view_options.show_tree);
}

#[test]
fn view_menu_show_folder_tree_toggles_the_sidebar_above_the_toolbars_submenu() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.root().get_by_label("View").click();
    harness.run();
    let label = Str::ShowFolderTree.text(Locale::En);
    let tree_y = harness.root().get_by_label(label).rect().min.y;
    let toolbars_y = harness
        .root()
        .get_by_label(Str::MenuToolbars.text(Locale::En))
        .rect()
        .min
        .y;
    assert!(
        tree_y < toolbars_y,
        "Show folder tree must sit directly above the Toolbars submenu"
    );
    harness.root().get_by_label(label).click();
    harness.run();
    assert_eq!(harness.state().last_command(), Some(&Command::ToggleTree));
    assert!(harness.state().view_options.show_tree);
    harness.root().get_by_label("tree /");
    harness
        .root()
        .get_by_label(Str::SidebarOpen.text(Locale::En));
    harness.root().get_by_label("View").click();
    harness.run();
    harness.root().get_by_label(label).click();
    harness.run();
    assert!(!harness.state().view_options.show_tree);
    assert!(harness.root().query_by_label("tree /").is_none());
}

#[test]
fn enter_navigates_into_the_focused_directory_asynchronously() {
    let (release, gate) = mpsc::channel();
    let gate = Mutex::new(gate);
    let mut app = panel_app();
    app.fs_lister = Arc::new(move |path: String| {
        Ok(match path.as_str() {
            "/" => vec![fs_entry("fake", true, None, None)],
            "/fake" => vec![
                fs_entry("root", true, None, None),
                fs_entry("other", true, None, None),
            ],
            p if p == fake_path(&["root"]) => root_entries(),
            p if p == fake_path(&["root", "sub"]) => {
                let _ = gate.lock().unwrap().recv();
                sub_entries()
            }
            p if p == fake_path(&["other"]) => other_entries(),
            _ => panic!("unexpected listing path: {path}"),
        })
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    enter_dir(&mut harness, "sub");
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::NavigatePanel {
            panel: 0,
            path: fake_path(&["root", "sub"])
        })
    );
    harness
        .root()
        .get_by_label_contains(&format!("listing {}", fake_path(&["root", "sub"])));
    assert!(harness.state().panels[0].entries.is_empty());
    let _ = release.send(());
    wait_for(&mut harness, |app| {
        !app.panels[0].entries.is_empty() && app.panels[0].path == fake_path(&["root", "sub"])
    });
    harness.root().get_by_label("inner.txt");
    assert!(harness.state().error.is_none());
}

#[test]
fn backspace_navigates_to_the_parent_folder_parity_m_open_parent_folder_parity_k_back() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    enter_dir(&mut harness, "sub");
    wait_for(&mut harness, |app| {
        app.panels[0].path == fake_path(&["root", "sub"]) && app.panels[0].list_rx.is_none()
    });
    assert!(
        harness.root().query_by_label("..").is_none(),
        "the parent row is hidden by default"
    );
    harness.key_down(egui::Key::Backspace);
    harness.key_up(egui::Key::Backspace);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::NavigatePanel {
            panel: 0,
            path: fake_path(&["root"])
        })
    );
    wait_for(&mut harness, |app| {
        app.panels[0].path == fake_path(&["root"]) && !app.panels[0].entries.is_empty()
    });
    harness.root().get_by_label("alpha.txt");
}

#[test]
fn the_parent_row_navigates_up_like_backspace() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    single_panel(&mut harness);
    enter_dir(&mut harness, "sub");
    wait_for(&mut harness, |app| {
        app.panels[0].path == fake_path(&["root", "sub"]) && app.panels[0].list_rx.is_none()
    });
    show_dots_on(&mut harness);
    harness.root().get_by_label("..").click();
    harness.run();
    harness.key_down(egui::Key::Enter);
    harness.key_up(egui::Key::Enter);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::NavigatePanel {
            panel: 0,
            path: fake_path(&["root"])
        })
    );
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.root().get_by_label("alpha.txt");
}

#[test]
fn navigating_while_a_panel_is_listing_supersedes_the_stale_result() {
    let (release, gate) = mpsc::channel();
    let gate = Mutex::new(gate);
    let seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let recorded = seen.clone();
    let mut app = panel_app();
    app.fs_lister = Arc::new(move |path: String| {
        recorded.lock().unwrap().push(path.clone());
        Ok(match path.as_str() {
            "/" => vec![fs_entry("fake", true, None, None)],
            "/fake" => vec![
                fs_entry("root", true, None, None),
                fs_entry("other", true, None, None),
            ],
            p if p == fake_path(&["root"]) => root_entries(),
            p if p == fake_path(&["root", "sub"]) => {
                let _ = gate.lock().unwrap().recv();
                sub_entries()
            }
            p if p == fake_path(&["other"]) => other_entries(),
            _ => panic!("unexpected listing path: {path}"),
        })
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    single_panel(&mut harness);
    enter_dir(&mut harness, "sub");
    assert!(harness.state().panels[0].list_rx.is_some());
    harness.state_mut().dispatch(Command::NavigatePanel {
        panel: 0,
        path: fake_path(&["other"]),
    });
    harness.run();
    assert!(
        harness.state().error.is_none(),
        "navigation must not report a pending listing as an error"
    );
    assert_eq!(harness.state().panels[0].path, fake_path(&["other"]));
    wait_for(&mut harness, |app| {
        app.panels[0].path == fake_path(&["other"])
            && app.panels[0].list_rx.is_none()
            && !app.panels[0].entries.is_empty()
    });
    harness.root().get_by_label("gamma.txt");
    let _ = release.send(());
    for _ in 0..20 {
        harness.run();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        harness.state().panels[0].entries,
        other_entries(),
        "the cancelled listing must not overwrite the newer folder"
    );
    let seen = seen.lock().unwrap();
    assert!(seen.contains(&fake_path(&["root", "sub"])));
    assert!(seen.contains(&fake_path(&["other"])));
}

#[test]
fn the_tree_renders_the_ancestor_chain_and_marks_the_current_folder() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    single_panel(&mut harness);
    tree_on(&mut harness);
    wait_for(&mut harness, |app| {
        app.panels[0].tree.loaded.contains_key("/fake")
    });
    let root = harness.root();
    root.get_by_label("tree /");
    root.get_by_label("tree /fake");
    root.get_by_label(&format!("tree {}", fake_path(&["other"])));
    assert!(
        tree_marked(&harness, &fake_path(&["root"])),
        "the current folder is marked in the tree"
    );
    assert!(!tree_marked(&harness, "/fake"));
    assert!(
        root.query_by_label(&format!("tree {}", fake_path(&["root", "sub"])))
            .is_none(),
        "the current folder's children load only when it is expanded"
    );
}

#[test]
fn expanding_a_tree_node_requests_only_its_folder_children() {
    let requested = Arc::new(Mutex::new(Vec::<String>::new()));
    let recorded = requested.clone();
    let mut app = panel_app();
    let base = fs_map();
    app.fs_lister = Arc::new(move |path: String| {
        recorded.lock().unwrap().push(path.clone());
        base(path)
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    single_panel(&mut harness);
    tree_on(&mut harness);
    wait_for(&mut harness, |app| {
        app.panels[0].tree.loaded.contains_key("/fake")
    });
    requested.lock().unwrap().clear();
    harness
        .root()
        .get_by_label(&format!("expand {}", fake_path(&["root"])))
        .click();
    harness.run();
    wait_for(&mut harness, |app| {
        app.panels[0]
            .tree
            .loaded
            .contains_key(&fake_path(&["root"]))
    });
    assert_eq!(
        requested.lock().unwrap().clone(),
        vec![fake_path(&["root"])],
        "only the expanded node's children are requested"
    );
    let root = harness.root();
    root.get_by_label(&format!("tree {}", fake_path(&["root", "sub"])));
    root.get_by_label(&format!("tree {}", fake_path(&["root", "zdir"])));
    assert!(
        root.query_by_label(&format!("tree {}", fake_path(&["root", "alpha.txt"])))
            .is_none(),
        "the tree shows folders only"
    );
}

#[test]
fn an_expanding_tree_node_shows_pending_until_its_children_land() {
    let (release, gate) = mpsc::channel();
    let gate = Mutex::new(gate);
    let armed = Arc::new(AtomicBool::new(false));
    let gate_armed = armed.clone();
    let mut app = panel_app();
    let base = fs_map();
    app.fs_lister = Arc::new(move |path: String| {
        if path == fake_path(&["root"]) && gate_armed.load(Ordering::SeqCst) {
            let _ = gate.lock().unwrap().recv();
        }
        base(path)
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    single_panel(&mut harness);
    tree_on(&mut harness);
    wait_for(&mut harness, |app| {
        app.panels[0].tree.loaded.contains_key("/fake")
    });
    armed.store(true, Ordering::SeqCst);
    harness
        .root()
        .get_by_label(&format!("expand {}", fake_path(&["root"])))
        .click();
    harness.run();
    harness
        .root()
        .get_by_label(&format!("loading {}", fake_path(&["root"])));
    assert!(
        harness
            .root()
            .query_by_label(&format!("tree {}", fake_path(&["root", "sub"])))
            .is_none()
    );
    let _ = release.send(());
    wait_for(&mut harness, |app| {
        app.panels[0]
            .tree
            .loaded
            .contains_key(&fake_path(&["root"]))
    });
    harness
        .root()
        .get_by_label(&format!("tree {}", fake_path(&["root", "sub"])));
}

#[test]
fn collapsing_a_tree_node_hides_children_without_re_requesting_them() {
    let requested = Arc::new(Mutex::new(Vec::<String>::new()));
    let recorded = requested.clone();
    let mut app = panel_app();
    let base = fs_map();
    app.fs_lister = Arc::new(move |path: String| {
        recorded.lock().unwrap().push(path.clone());
        base(path)
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    single_panel(&mut harness);
    tree_on(&mut harness);
    wait_for(&mut harness, |app| {
        app.panels[0].tree.loaded.contains_key("/fake")
    });
    requested.lock().unwrap().clear();
    harness
        .root()
        .get_by_label(&format!("expand {}", fake_path(&["root"])))
        .click();
    harness.run();
    wait_for(&mut harness, |app| {
        app.panels[0]
            .tree
            .loaded
            .contains_key(&fake_path(&["root"]))
    });
    assert_eq!(
        requested
            .lock()
            .unwrap()
            .iter()
            .filter(|path| *path == fake_path(&["root"]).as_str())
            .count(),
        1
    );
    harness
        .root()
        .get_by_label(&format!("collapse {}", fake_path(&["root"])))
        .click();
    harness.run();
    assert!(
        harness
            .root()
            .query_by_label(&format!("tree {}", fake_path(&["root", "sub"])))
            .is_none(),
        "collapsing hides the children"
    );
    harness
        .root()
        .get_by_label(&format!("expand {}", fake_path(&["root"])))
        .click();
    harness.run();
    harness
        .root()
        .get_by_label(&format!("tree {}", fake_path(&["root", "sub"])));
    assert_eq!(
        requested
            .lock()
            .unwrap()
            .iter()
            .filter(|path| *path == fake_path(&["root"]).as_str())
            .count(),
        1,
        "re-expanding a loaded node uses the cached children"
    );
}

#[test]
fn clicking_a_tree_node_navigates_the_panel_and_the_list_follows() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    single_panel(&mut harness);
    tree_on(&mut harness);
    wait_for(&mut harness, |app| {
        app.panels[0].tree.loaded.contains_key("/fake")
    });
    harness
        .root()
        .get_by_label(&format!("tree {}", fake_path(&["other"])))
        .click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::NavigatePanel {
            panel: 0,
            path: fake_path(&["other"])
        })
    );
    wait_for(&mut harness, |app| {
        app.panels[0].path == fake_path(&["other"]) && !app.panels[0].entries.is_empty()
    });
    harness.root().get_by_label("gamma.txt");
    assert!(tree_marked(&harness, &fake_path(&["other"])));
}

#[test]
fn list_navigation_moves_the_tree_marker() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    single_panel(&mut harness);
    tree_on(&mut harness);
    enter_dir(&mut harness, "sub");
    wait_for(&mut harness, |app| {
        app.panels[0].path == fake_path(&["root", "sub"]) && !app.panels[0].entries.is_empty()
    });
    wait_for(&mut harness, |app| {
        app.panels[0]
            .tree
            .loaded
            .contains_key(&fake_path(&["root"]))
    });
    assert!(tree_marked(&harness, &fake_path(&["root", "sub"])));
    assert!(!tree_marked(&harness, &fake_path(&["root"])));
    harness.key_down(egui::Key::Backspace);
    harness.key_up(egui::Key::Backspace);
    harness.run();
    wait_for(&mut harness, |app| {
        app.panels[0].path == fake_path(&["root"]) && !app.panels[0].entries.is_empty()
    });
    assert!(tree_marked(&harness, &fake_path(&["root"])));
    assert!(!tree_marked(&harness, &fake_path(&["root", "sub"])));
}

#[test]
fn tree_navigation_while_the_panel_is_listing_supersedes_the_stale_result() {
    let (release, gate) = mpsc::channel();
    let gate = Mutex::new(gate);
    let mut app = panel_app();
    app.fs_lister = Arc::new(move |path: String| {
        Ok(match path.as_str() {
            "/" => vec![fs_entry("fake", true, None, None)],
            "/fake" => vec![
                fs_entry("root", true, None, None),
                fs_entry("other", true, None, None),
            ],
            p if p == fake_path(&["root"]) => root_entries(),
            p if p == fake_path(&["root", "sub"]) => {
                let _ = gate.lock().unwrap().recv();
                sub_entries()
            }
            p if p == fake_path(&["other"]) => other_entries(),
            _ => panic!("unexpected listing path: {path}"),
        })
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    single_panel(&mut harness);
    tree_on(&mut harness);
    enter_dir(&mut harness, "sub");
    assert!(harness.state().panels[0].list_rx.is_some());
    harness
        .root()
        .get_by_label(&format!("tree {}", fake_path(&["other"])))
        .click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::NavigatePanel {
            panel: 0,
            path: fake_path(&["other"])
        })
    );
    assert!(harness.state().error.is_none());
    assert_eq!(harness.state().panels[0].path, fake_path(&["other"]));
    let _ = release.send(());
    wait_for(&mut harness, |app| {
        app.panels[0].path == fake_path(&["other"])
            && app.panels[0].list_rx.is_none()
            && !app.panels[0].entries.is_empty()
    });
    harness.root().get_by_label("gamma.txt");
    assert!(harness.root().query_by_label("inner.txt").is_none());
}

#[test]
fn clicking_a_row_dispatches_a_single_selection() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.root().get_by_label("alpha.txt").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SelectPanelRow {
            panel: 0,
            name: "alpha.txt".to_owned(),
            ctrl: false,
            shift: false,
        })
    );
    harness.root().get_by_label("beta.txt").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SelectPanelRow {
            panel: 0,
            name: "beta.txt".to_owned(),
            ctrl: false,
            shift: false,
        })
    );
    harness.root().get_by_label("1 / 5 object(s) selected");
}

#[test]
fn ctrl_click_dispatches_a_toggle_selection() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness
        .root()
        .get_by_label("alpha.txt")
        .click_modifiers(egui::Modifiers::CTRL);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SelectPanelRow {
            panel: 0,
            name: "alpha.txt".to_owned(),
            ctrl: true,
            shift: false,
        })
    );
    harness.root().get_by_label("beta.txt").click();
    harness.run();
    harness
        .root()
        .get_by_label("beta.txt")
        .click_modifiers(egui::Modifiers::CTRL);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SelectPanelRow {
            panel: 0,
            name: "beta.txt".to_owned(),
            ctrl: true,
            shift: false,
        })
    );
}

#[test]
fn shift_click_dispatches_a_range_selection() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.root().get_by_label("alpha.txt").click();
    harness.run();
    harness
        .root()
        .get_by_label("middle.txt")
        .click_modifiers(egui::Modifiers::SHIFT);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SelectPanelRow {
            panel: 0,
            name: "middle.txt".to_owned(),
            ctrl: false,
            shift: true,
        })
    );
    harness
        .root()
        .get_by_label("sub")
        .click_modifiers(egui::Modifiers::SHIFT);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SelectPanelRow {
            panel: 0,
            name: "sub".to_owned(),
            ctrl: false,
            shift: true,
        })
    );
}

#[test]
fn ctrl_a_dispatches_select_all_and_renders_the_count() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.key_press_modifiers(egui::Modifiers::CTRL, egui::Key::A);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SelectAllPanel { panel: 0 })
    );
    harness.root().get_by_label("5 / 5 object(s) selected");
}

#[test]
fn edit_menu_invert_selection_dispatches_the_command_parity_m_invert_selection() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.root().get_by_label("alpha.txt").click();
    harness.run();
    harness.root().get_by_label("Edit").click();
    harness.run();
    harness.root().get_by_label("Invert Selection").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::InvertPanelSelection { panel: 0 })
    );
    harness.root().get_by_label("4 / 5 object(s) selected");
}

#[test]
fn edit_menu_select_all_dispatches_for_the_focused_panel_parity_m_select_all() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.root().get_by_label("gamma.txt").click();
    harness.run();
    assert_eq!(harness.state().focused_panel, 1);
    harness.root().get_by_label("Edit").click();
    harness.run();
    harness.root().get_by_label("Select All").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SelectAllPanel { panel: 1 })
    );
    harness.root().get_by_label("1 / 1 object(s) selected");
}

fn row_y(harness: &Harness<'static, App>, label: &str) -> f32 {
    let node = harness.root().get_by_label(label);
    node.accesskit_node()
        .raw_bounds()
        .expect("row must have bounds")
        .y0 as f32
}

#[test]
fn sorting_by_column_header_dispatches_and_keeps_the_parent_first_parity_m_view_arange_by_name_parity_m_view_arange_by_size_parity_m_view_arange_by_date()
 {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    single_panel(&mut harness);
    show_dots_on(&mut harness);
    assert!(row_y(&harness, "..") < row_y(&harness, "sub"));
    harness.root().get_by_label("Size").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SortPanel {
            panel: 0,
            key: SortKey::Size
        })
    );
    assert!(row_y(&harness, "..") < row_y(&harness, "alpha.txt"));
    assert!(row_y(&harness, "alpha.txt") < row_y(&harness, "beta.txt"));
    harness.root().get_by_label("Size").click();
    harness.run();
    assert!(row_y(&harness, "beta.txt") < row_y(&harness, "alpha.txt"));
    assert!(row_y(&harness, "..") < row_y(&harness, "alpha.txt"));
    harness.root().get_by_label("Modified").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SortPanel {
            panel: 0,
            key: SortKey::Modified
        })
    );
    harness.root().get_by_label("Name").click();
    harness.run();
    assert!(row_y(&harness, "alpha.txt") < row_y(&harness, "beta.txt"));
    assert!(row_y(&harness, "..") < row_y(&harness, "sub"));
}

#[test]
fn filesystem_headers_dispatch_a_sort_command_for_every_visible_column_parity_sort_all_columns() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    for (label, key) in [
        ("Name", SortKey::Name),
        ("Size", SortKey::Size),
        ("Modified", SortKey::Modified),
        ("Created", SortKey::Created),
        ("Comment", SortKey::Comment),
        ("Folders", SortKey::Folders),
        ("Files", SortKey::Files),
    ] {
        harness.root().get_by_label(label).click();
        harness.run();
        assert_eq!(
            harness.state().last_command(),
            Some(&Command::SortPanel { panel: 0, key })
        );
    }
}

#[test]
fn archive_headers_dispatch_a_sort_command_for_every_visible_column_parity_sort_all_columns() {
    let mut app = archive_panel_app();
    app.panel_count = 1;
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::OpenPanelEntry {
        panel: 0,
        name: "arc.7z".to_owned(),
    });
    wait_for(&mut harness, |app| !app.panels[0].archives.is_empty());
    harness.run();
    for (label, key) in [
        ("Name", SortKey::Name),
        ("Size", SortKey::Size),
        ("Packed Size", SortKey::PackedSize),
        ("Modified", SortKey::Modified),
        ("Attributes", SortKey::Attributes),
        ("CRC", SortKey::Crc),
        ("Encrypted", SortKey::Encrypted),
        ("Method", SortKey::Method),
        ("Block", SortKey::Block),
    ] {
        harness.root().get_by_label(label).click();
        harness.run();
        assert_eq!(
            harness.state().last_command(),
            Some(&Command::SortPanel { panel: 0, key })
        );
    }
}

#[test]
fn clicking_a_panel_row_makes_it_the_status_bar_selection_target() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| {
        !app.panels[0].entries.is_empty() && !app.panels[1].entries.is_empty()
    });
    harness.root().get_by_label("0 / 5 object(s) selected");
    harness.root().get_by_label("gamma.txt").click();
    harness.run();
    assert_eq!(harness.state().focused_panel, 1);
    harness.root().get_by_label("1 / 1 object(s) selected");
    path_lives_in_one_address_row(&harness, &fake_path(&["other"]));
}

#[test]
fn typing_a_path_in_the_address_bar_navigates_on_enter_asynchronously() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    single_panel(&mut harness);
    let typed = fake_path(&["root", "sub"]);
    harness.state_mut().panels[0].address_input = typed.clone();
    harness.run();
    harness
        .root()
        .get_by(|node| {
            node.role() == Role::TextInput && node.value().as_deref() == Some(typed.as_str())
        })
        .click();
    harness.key_down(egui::Key::Enter);
    harness.key_up(egui::Key::Enter);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::NavigatePanel {
            panel: 0,
            path: typed
        })
    );
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.root().get_by_label("inner.txt");
}

#[test]
fn address_bar_navigation_errors_land_visibly() {
    let mut app = panel_app();
    app.fs_lister = Arc::new(|path: String| {
        if path == fake_path(&["missing"]) {
            Err(io::Error::other("no such directory"))
        } else {
            Ok(match path.as_str() {
                "/" => vec![fs_entry("fake", true, None, None)],
                "/fake" => vec![
                    fs_entry("root", true, None, None),
                    fs_entry("other", true, None, None),
                ],
                p if p == fake_path(&["root"]) => root_entries(),
                p if p == fake_path(&["other"]) => other_entries(),
                _ => panic!("unexpected listing path: {path}"),
            })
        }
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    single_panel(&mut harness);
    harness.state_mut().dispatch(Command::NavigatePanel {
        panel: 0,
        path: fake_path(&["missing"]),
    });
    wait_for(&mut harness, |app| app.error.is_some());
    harness.root().get_by_label_contains("error:");
    harness.root().get_by_label_contains("no such directory");
}

fn archive_entry(path: &str, is_dir: bool, size: Option<u64>) -> sevenz_fm_core::Entry {
    sevenz_fm_core::Entry {
        path: path.to_owned(),
        size,
        packed_size: None,
        attributes: Some(if is_dir { "D" } else { "A" }.to_owned()),
        modified: Some("2026-12-08 10:00:00".to_owned()),
        ..sevenz_fm_core::Entry::default()
    }
}

fn archive_entries() -> Vec<sevenz_fm_core::Entry> {
    vec![
        archive_entry("dir", true, Some(0)),
        archive_entry("dir/nested.txt", false, Some(21)),
        archive_entry("hello.txt", false, Some(23)),
        archive_entry("nested.7z", false, Some(64)),
    ]
}

fn nested_archive_entries() -> Vec<sevenz_fm_core::Entry> {
    vec![archive_entry("deep.txt", false, Some(4))]
}

fn mount_outcome(
    request: &sevenz_fm::MountRequest,
    entries: Vec<sevenz_fm_core::Entry>,
) -> sevenz_fm::MountOutcome {
    let source = if request.nested.is_some() {
        format!("/tmp/sevenz-fm-{}", request.logical.replace('/', "_"))
    } else {
        request.source.clone()
    };
    sevenz_fm::MountOutcome {
        source,
        entries,
        temp_dir: None,
    }
}

fn fake_mount() -> sevenz_fm::MountProvider {
    Arc::new(|request| {
        let entries = if request.nested.is_some() {
            nested_archive_entries()
        } else {
            archive_entries()
        };
        Ok(mount_outcome(&request, entries))
    })
}

fn archive_fs_map() -> sevenz_fm::FsListerProvider {
    Arc::new(|path: String| {
        Ok(match path.as_str() {
            "/" => vec![fs_entry("fake", true, None, None)],
            "/fake" => vec![
                fs_entry("root", true, None, None),
                fs_entry("other", true, None, None),
            ],
            p if p == fake_path(&["root"]) => vec![
                fs_entry("sub", true, None, None),
                fs_entry("arc.7z", false, Some(500), Some(1)),
                fs_entry("readme.txt", false, Some(5), Some(1)),
            ],
            p if p == fake_path(&["root", "sub"]) => sub_entries(),
            p if p == fake_path(&["other"]) => other_entries(),
            _ => panic!("unexpected listing path: {path}"),
        })
    })
}

fn archive_panel_app() -> App {
    let mut app = App::new(None);
    app.fs_lister = archive_fs_map();
    app.mount = fake_mount();
    app.panels[0].path = fake_path(&["root"]);
    app.panels[1].path = fake_path(&["other"]);
    app.panel_count = 2;
    app
}

fn wait_for_mount(harness: &mut Harness<'static, App>, path: &str) {
    wait_for(harness, |app| {
        app.panels[0].path == path && !app.panels[0].entries.is_empty()
    });
}

#[test]
fn enter_on_an_archive_mounts_it_and_lists_the_top_level_asynchronously_parity_m_open_inside() {
    let (release, gate) = mpsc::channel();
    let gate = Mutex::new(gate);
    let seen = Arc::new(Mutex::new(Vec::<sevenz_fm::MountRequest>::new()));
    let recorded = seen.clone();
    let mut app = archive_panel_app();
    app.mount = Arc::new(move |request| {
        recorded.lock().unwrap().push(request.clone());
        let _ = gate.lock().unwrap().recv();
        Ok(mount_outcome(&request, archive_entries()))
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    enter_dir(&mut harness, "arc.7z");
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenPanelEntry {
            panel: 0,
            name: "arc.7z".to_owned()
        })
    );
    harness
        .root()
        .get_by_label_contains(&format!("listing {}", fake_path(&["root", "arc.7z"])));
    assert!(harness.state().panels[0].list_rx.is_some());
    assert_eq!(
        harness.state().panels[0].path,
        fake_path(&["root"]),
        "the panel keeps its folder while the mount runs"
    );
    let _ = release.send(());
    wait_for_mount(&mut harness, &fake_path(&["root", "arc.7z"]));
    let root = harness.root();
    root.get_by_label("hello.txt");
    root.get_by_label("dir");
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].source, fake_path(&["root", "arc.7z"]));
    assert!(seen[0].nested.is_none());
    assert!(harness.state().error.is_none());
}

#[test]
fn entering_an_archive_subfolder_renders_locally_without_remounting() {
    let seen = Arc::new(Mutex::new(Vec::<sevenz_fm::MountRequest>::new()));
    let recorded = seen.clone();
    let mut app = archive_panel_app();
    app.mount = Arc::new(move |request| {
        recorded.lock().unwrap().push(request.clone());
        Ok(mount_outcome(&request, archive_entries()))
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    enter_dir(&mut harness, "arc.7z");
    wait_for_mount(&mut harness, &fake_path(&["root", "arc.7z"]));
    enter_dir(&mut harness, "dir");
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::NavigatePanel {
            panel: 0,
            path: fake_path(&["root", "arc.7z", "dir"])
        })
    );
    assert!(
        harness.state().panels[0].list_rx.is_none(),
        "navigating inside the archive filters the loaded listing locally"
    );
    assert_eq!(
        harness.state().panels[0].path,
        sevenz_fm_core::virtual_display(&fake_path(&["root", "arc.7z"]), "dir")
    );
    harness.root().get_by_label("nested.txt");
    assert_eq!(seen.lock().unwrap().len(), 1, "one mount, no re-listing");
    assert!(harness.state().error.is_none());
}

#[test]
fn backspace_from_a_subfolder_returns_to_the_archive_root_and_then_the_real_folder() {
    let seen = Arc::new(Mutex::new(Vec::<sevenz_fm::MountRequest>::new()));
    let recorded = seen.clone();
    let mut app = archive_panel_app();
    app.mount = Arc::new(move |request| {
        recorded.lock().unwrap().push(request.clone());
        Ok(mount_outcome(&request, archive_entries()))
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    enter_dir(&mut harness, "arc.7z");
    wait_for_mount(&mut harness, &fake_path(&["root", "arc.7z"]));
    enter_dir(&mut harness, "dir");
    wait_for(&mut harness, |app| {
        app.panels[0].path
            == sevenz_fm_core::virtual_display(&fake_path(&["root", "arc.7z"]), "dir")
    });
    harness.key_down(egui::Key::Backspace);
    harness.key_up(egui::Key::Backspace);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::NavigatePanel {
            panel: 0,
            path: fake_path(&["root", "arc.7z"])
        })
    );
    assert_eq!(
        harness.state().panels[0].path,
        fake_path(&["root", "arc.7z"])
    );
    harness.root().get_by_label("hello.txt");
    assert!(harness.state().panels[0].list_rx.is_none());
    harness.key_down(egui::Key::Backspace);
    harness.key_up(egui::Key::Backspace);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::NavigatePanel {
            panel: 0,
            path: fake_path(&["root"])
        })
    );
    wait_for_mount(&mut harness, &fake_path(&["root"]));
    assert!(
        harness.state().panels[0].archives.is_empty(),
        "leaving the archive root returns to the real folder"
    );
    harness.root().get_by_label("arc.7z");
    assert_eq!(seen.lock().unwrap().len(), 1, "leaving never re-mounts");
}

#[test]
fn the_parent_row_inside_an_archive_navigates_up_locally() {
    let mut harness = state_harness(archive_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    single_panel(&mut harness);
    enter_dir(&mut harness, "arc.7z");
    wait_for_mount(&mut harness, &fake_path(&["root", "arc.7z"]));
    enter_dir(&mut harness, "dir");
    wait_for(&mut harness, |app| {
        app.panels[0].path
            == sevenz_fm_core::virtual_display(&fake_path(&["root", "arc.7z"]), "dir")
    });
    show_dots_on(&mut harness);
    harness.root().get_by_label("..").click();
    harness.run();
    harness.key_down(egui::Key::Enter);
    harness.key_up(egui::Key::Enter);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::NavigatePanel {
            panel: 0,
            path: fake_path(&["root", "arc.7z"])
        })
    );
    harness.root().get_by_label("hello.txt");
}

#[test]
fn a_navigation_while_a_virtual_mount_is_running_supersedes_the_mount() {
    let (release, gate) = mpsc::channel();
    let gate = Mutex::new(gate);
    let mut app = archive_panel_app();
    app.mount = Arc::new(move |request| {
        let _ = gate.lock().unwrap().recv();
        Ok(mount_outcome(&request, archive_entries()))
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    enter_dir(&mut harness, "arc.7z");
    assert!(harness.state().panels[0].list_rx.is_some());
    harness.state_mut().dispatch(Command::NavigatePanel {
        panel: 0,
        path: fake_path(&["root", "sub"]),
    });
    harness.run();
    assert!(harness.state().error.is_none());
    assert_eq!(harness.state().panels[0].path, fake_path(&["root", "sub"]));
    let _ = release.send(());
    wait_for(&mut harness, |app| {
        app.panels[0].path == fake_path(&["root", "sub"])
            && app.panels[0].list_rx.is_none()
            && !app.panels[0].entries.is_empty()
    });
    assert!(
        harness.state().panels[0].archives.is_empty(),
        "the stale mount must not frame the panel"
    );
    harness.root().get_by_label("inner.txt");
    assert!(harness.root().query_by_label("hello.txt").is_none());
}

#[test]
fn in_archive_navigation_supersedes_a_pending_nested_mount() {
    let (release, gate) = mpsc::channel();
    let gate = Mutex::new(gate);
    let mut app = archive_panel_app();
    app.mount = Arc::new(move |request| {
        if request.nested.is_some() {
            let _ = gate.lock().unwrap().recv();
        }
        let entries = if request.nested.is_some() {
            nested_archive_entries()
        } else {
            archive_entries()
        };
        Ok(mount_outcome(&request, entries))
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    enter_dir(&mut harness, "arc.7z");
    wait_for_mount(&mut harness, &fake_path(&["root", "arc.7z"]));
    enter_dir(&mut harness, "nested.7z");
    assert!(harness.state().panels[0].list_rx.is_some());
    let inner_path = sevenz_fm_core::virtual_display(&fake_path(&["root", "arc.7z"]), "dir");
    harness.state_mut().dispatch(Command::NavigatePanel {
        panel: 0,
        path: inner_path.clone(),
    });
    harness.run();
    assert!(harness.state().error.is_none());
    assert_eq!(harness.state().panels[0].path, inner_path);
    assert_eq!(harness.state().panels[0].archives.len(), 1);
    assert_eq!(harness.state().panels[0].archives[0].inner, "dir");
    harness.root().get_by_label("nested.txt");
    let _ = release.send(());
    for _ in 0..20 {
        harness.run();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(harness.state().panels[0].archives.len(), 1);
    assert_eq!(harness.state().panels[0].archives[0].inner, "dir");
    assert!(harness.root().query_by_label("deep.txt").is_none());
}

#[test]
fn an_encrypted_archive_prompts_and_opens_with_the_right_password() {
    let seen = Arc::new(Mutex::new(Vec::<Option<String>>::new()));
    let recorded = seen.clone();
    let mut app = archive_panel_app();
    app.mount = Arc::new(move |request| {
        recorded.lock().unwrap().push(request.password.clone());
        match request.password.as_deref() {
            None => Err(password_required_error()),
            Some("open-sesame") => Ok(mount_outcome(&request, archive_entries())),
            Some(_) => Err(wrong_password_error()),
        }
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    enter_dir(&mut harness, "arc.7z");
    wait_for(&mut harness, |app| app.password_prompt.open);
    let window = harness.root().get_by_label("Enter password");
    window.get_by_label_contains("password required");
    harness.state_mut().password_prompt.password = "open-sesame".to_owned();
    harness.run();
    harness.root().get_by_label("OK").click();
    wait_for_mount(&mut harness, &fake_path(&["root", "arc.7z"]));
    assert_eq!(
        &*seen.lock().unwrap(),
        &[None, Some("open-sesame".to_owned())]
    );
    assert!(!harness.state().password_prompt.open);
    assert!(harness.state().password_prompt.password.is_empty());
    assert!(harness.state().error.is_none());
    harness.root().get_by_label("hello.txt");
}

#[test]
fn the_virtual_path_appears_in_the_address_row_not_the_status_bar() {
    let mut harness = state_harness(archive_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    single_panel(&mut harness);
    enter_dir(&mut harness, "arc.7z");
    wait_for_mount(&mut harness, &fake_path(&["root", "arc.7z"]));
    enter_dir(&mut harness, "dir");
    wait_for(&mut harness, |app| {
        app.panels[0].path
            == sevenz_fm_core::virtual_display(&fake_path(&["root", "arc.7z"]), "dir")
    });
    path_lives_in_one_address_row(
        &harness,
        &sevenz_fm_core::virtual_display(&fake_path(&["root", "arc.7z"]), "dir"),
    );
}

#[test]
fn a_failed_mount_lands_in_the_error_banner_and_stays_in_the_previous_folder() {
    let mut app = archive_panel_app();
    app.mount = Arc::new(|_request| {
        Err(io::Error::other(
            "7zz exited with 2: Cannot open the file as archive",
        ))
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    enter_dir(&mut harness, "arc.7z");
    wait_for(&mut harness, |app| app.error.is_some());
    assert_eq!(harness.state().panels[0].path, fake_path(&["root"]));
    assert!(
        harness.state().panels[0]
            .entries
            .iter()
            .any(|entry| entry.name == "arc.7z"),
        "the previous folder's entries stay on screen"
    );
    assert!(harness.state().panels[0].archives.is_empty());
    harness
        .root()
        .get_by_label_contains("Cannot open the file as archive");
}

#[test]
fn enter_on_a_non_archive_file_does_nothing() {
    let mut harness = state_harness(archive_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.root().get_by_label("readme.txt").click();
    harness.run();
    let previous = harness.state().last_command().cloned();
    harness.key_down(egui::Key::Enter);
    harness.key_up(egui::Key::Enter);
    harness.run();
    assert_eq!(harness.state().last_command(), previous.as_ref());
    assert!(harness.state().panels[0].list_rx.is_none());
    assert!(harness.state().panels[0].archives.is_empty());
    assert!(harness.state().error.is_none());
}

#[test]
fn a_nested_archive_opens_in_the_panel_and_backspace_returns_to_its_parent_archive() {
    let seen = Arc::new(Mutex::new(Vec::<sevenz_fm::MountRequest>::new()));
    let recorded = seen.clone();
    let mut app = archive_panel_app();
    app.mount = Arc::new(move |request| {
        recorded.lock().unwrap().push(request.clone());
        let entries = if request.nested.is_some() {
            nested_archive_entries()
        } else {
            archive_entries()
        };
        Ok(mount_outcome(&request, entries))
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    enter_dir(&mut harness, "arc.7z");
    wait_for_mount(&mut harness, &fake_path(&["root", "arc.7z"]));
    enter_dir(&mut harness, "nested.7z");
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenPanelEntry {
            panel: 0,
            name: "nested.7z".to_owned()
        })
    );
    wait_for_mount(
        &mut harness,
        &format!("{}/nested.7z", fake_path(&["root", "arc.7z"])),
    );
    harness.root().get_by_label("deep.txt");
    {
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 2);
        let nested = seen[1].nested.as_ref().expect("nested mount request");
        assert_eq!(nested.parent_source, fake_path(&["root", "arc.7z"]));
        assert_eq!(nested.entry, "nested.7z");
        assert_eq!(
            seen[1].logical,
            format!("{}/nested.7z", fake_path(&["root", "arc.7z"]))
        );
    }
    harness.key_down(egui::Key::Backspace);
    harness.key_up(egui::Key::Backspace);
    harness.run();
    assert_eq!(
        harness.state().panels[0].path,
        fake_path(&["root", "arc.7z"])
    );
    harness.root().get_by_label("nested.7z");
    assert_eq!(
        seen.lock().unwrap().len(),
        2,
        "returning from a nested archive never re-mounts"
    );
    harness.key_down(egui::Key::Backspace);
    harness.key_up(egui::Key::Backspace);
    harness.run();
    wait_for_mount(&mut harness, &fake_path(&["root"]));
}

fn password_required_error() -> io::Error {
    io::Error::other(
        "password required: 7zz prompted for a password, which cannot be answered without a terminal",
    )
}

fn wrong_password_error() -> io::Error {
    io::Error::other(
        "wrong password: ERROR: sample.7z : Cannot open encrypted archive. Wrong password?",
    )
}

#[test]
fn password_required_listing_opens_the_prompt_and_the_retry_lands() {
    let seen = Arc::new(Mutex::new(Vec::<Option<String>>::new()));
    let recorded = seen.clone();
    let mut app = App::from_entries(None, Vec::new());
    app.lister = Arc::new(move |_path, password| {
        recorded.lock().unwrap().push(password.clone());
        if password.is_none() {
            Err(password_required_error())
        } else {
            Ok(sevenz_fm_core::parse_slt(FIXTURE))
        }
    });
    let mut harness = state_harness(app);
    harness.run();
    harness.state_mut().dispatch(Command::OpenArchive {
        path: "enc.7z".to_owned(),
    });
    wait_for(&mut harness, |app| app.password_prompt.open);
    let window = harness.root().get_by_label("Enter password");
    window.get_by_label_contains("password required");
    window.get_by_label("OK");
    window.get_by_label("Cancel");
    harness.state_mut().password_prompt.password = "open-sesame".to_owned();
    harness.run();
    harness.root().get_by_label("OK").click();
    wait_for(&mut harness, |app| !app.entries.is_empty());
    assert_eq!(
        &*seen.lock().unwrap(),
        &[None, Some("open-sesame".to_owned())]
    );
    assert!(!harness.state().password_prompt.open);
    assert!(
        harness.state().password_prompt.password.is_empty(),
        "the prompt password must be cleared after dispatch"
    );
    assert!(harness.state().error.is_none());
    harness.root().get_by_label("hello.txt");
}

#[test]
fn password_required_extract_prompts_and_retries_with_the_password() {
    let seen = Arc::new(Mutex::new(Vec::<Option<String>>::new()));
    let recorded = seen.clone();
    let mut app = app();
    app.op_runner = Arc::new(move |op, _control| {
        let Op::Extract { password, .. } = op else {
            panic!("unexpected op");
        };
        recorded.lock().unwrap().push(password.clone());
        if password.is_none() {
            Err(password_required_error())
        } else {
            Ok(OpOutcome::Completed)
        }
    });
    let mut harness = state_harness(app);
    harness.run();
    harness.root().get_by_label("hello.txt").click();
    harness.run();
    submit_toolbar_extract(&mut harness);
    wait_for(&mut harness, |app| app.password_prompt.open);
    assert!(
        harness
            .state()
            .error
            .as_deref()
            .unwrap()
            .contains("password required")
    );
    harness.state_mut().password_prompt.password = "secret".to_owned();
    harness.run();
    harness.root().get_by_label("OK").click();
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("extracted")
    });
    assert_eq!(&*seen.lock().unwrap(), &[None, Some("secret".to_owned())]);
    assert!(harness.state().password_prompt.password.is_empty());
    assert!(
        !harness
            .state()
            .status
            .as_deref()
            .unwrap()
            .contains("secret"),
        "the password never appears in status text"
    );
    assert!(harness.state().error.is_none());
}

#[test]
fn a_wrong_password_reprompts_with_the_7zz_message() {
    let seen = Arc::new(Mutex::new(Vec::<Option<String>>::new()));
    let recorded = seen.clone();
    let mut app = app();
    app.op_runner = Arc::new(move |op, _control| {
        let Op::Test { password, .. } = op else {
            panic!("unexpected op");
        };
        recorded.lock().unwrap().push(password.clone());
        match password.as_deref() {
            None => Err(password_required_error()),
            Some("wrong") => Err(wrong_password_error()),
            Some(_) => Ok(OpOutcome::Completed),
        }
    });
    let mut harness = state_harness(app);
    harness.run();
    start_test(&mut harness);
    wait_for(&mut harness, |app| app.password_prompt.open);
    harness.state_mut().password_prompt.password = "wrong".to_owned();
    harness.run();
    harness.root().get_by_label("OK").click();
    wait_for(&mut harness, |app| {
        app.password_prompt.open && app.password_prompt.message.is_some()
    });
    let window = harness.root().get_by_label("Enter password");
    window.get_by_label_contains("Wrong password?");
    assert!(
        harness.state().password_prompt.password.is_empty(),
        "a re-prompt starts with an empty password field"
    );
    harness.state_mut().password_prompt.password = "right".to_owned();
    harness.run();
    harness.root().get_by_label("OK").click();
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("tested OK")
    });
    assert_eq!(
        &*seen.lock().unwrap(),
        &[None, Some("wrong".to_owned()), Some("right".to_owned())]
    );
    assert!(!harness.state().password_prompt.open);
}

#[test]
fn cancelling_the_password_prompt_does_not_retry_and_frees_the_slot() {
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = calls.clone();
    let mut app = app();
    app.op_runner = Arc::new(move |_op, _control| {
        counted.fetch_add(1, Ordering::SeqCst);
        Err(password_required_error())
    });
    let mut harness = state_harness(app);
    harness.run();
    start_test(&mut harness);
    wait_for(&mut harness, |app| app.password_prompt.open);
    harness.root().get_by_label("Cancel").click();
    harness.run();
    assert!(!harness.state().password_prompt.open);
    assert!(harness.state().error.is_none());
    assert!(
        harness.root().query_by_label("Enter password").is_none(),
        "the prompt must be dismissed"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1, "cancel must not retry");
    harness.state_mut().dispatch(Command::RequestTest);
    wait_for(&mut harness, |app| app.password_prompt.open);
    assert_eq!(
        calls.load(Ordering::SeqCst),
        2,
        "the op slot is free again after cancel"
    );
}

#[test]
fn submitting_an_empty_password_keeps_the_prompt_open() {
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = calls.clone();
    let mut app = app();
    app.op_runner = Arc::new(move |_op, _control| {
        counted.fetch_add(1, Ordering::SeqCst);
        Err(password_required_error())
    });
    let mut harness = state_harness(app);
    harness.run();
    start_test(&mut harness);
    wait_for(&mut harness, |app| app.password_prompt.open);
    harness.root().get_by_label("OK").click();
    harness.run();
    assert!(harness.state().password_prompt.open);
    harness.root().get_by_label_contains("enter a password");
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "empty submit must not retry"
    );
}

#[test]
fn a_successful_password_open_is_remembered_for_the_next_extract() {
    let mut app = App::from_entries(None, Vec::new());
    let seen = Arc::new(Mutex::new(Vec::<Option<String>>::new()));
    let recorded = seen.clone();
    app.lister = Arc::new(move |_path, password| {
        recorded.lock().unwrap().push(password.clone());
        if password.is_none() {
            Err(password_required_error())
        } else {
            Ok(sevenz_fm_core::parse_slt(FIXTURE))
        }
    });
    let op_seen = Arc::new(Mutex::new(Vec::<Option<String>>::new()));
    let op_recorded = op_seen.clone();
    app.op_runner = Arc::new(move |op, _control| {
        let Op::Extract { password, .. } = op else {
            panic!("unexpected op");
        };
        op_recorded.lock().unwrap().push(password);
        Ok(OpOutcome::Completed)
    });
    let mut harness = state_harness(app);
    harness.run();
    harness.state_mut().dispatch(Command::OpenArchive {
        path: "enc.7z".to_owned(),
    });
    wait_for(&mut harness, |app| app.password_prompt.open);
    harness.state_mut().password_prompt.password = "secret".to_owned();
    harness.run();
    harness.root().get_by_label("OK").click();
    wait_for(&mut harness, |app| !app.entries.is_empty());
    harness.root().get_by_label("hello.txt").click();
    harness.run();
    submit_toolbar_extract(&mut harness);
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("extracted")
    });
    assert!(
        !harness.state().password_prompt.open,
        "the remembered password must not prompt again"
    );
    assert_eq!(&*op_seen.lock().unwrap(), &[Some("secret".to_owned())]);
    assert_eq!(&*seen.lock().unwrap(), &[None, Some("secret".to_owned())]);
}

#[test]
fn two_encrypted_archives_are_remembered_independently() {
    let fail_b = Arc::new(AtomicBool::new(false));
    let seen = Arc::new(Mutex::new(Vec::<(String, Option<String>)>::new()));
    let recorded = seen.clone();
    let forced = fail_b.clone();
    let mut app = App::from_entries(None, Vec::new());
    app.lister = Arc::new(move |path, password| {
        recorded
            .lock()
            .unwrap()
            .push((path.clone(), password.clone()));
        let expected = if path == "a.7z" { "pw-a" } else { "pw-b" };
        match password.as_deref() {
            None => Err(password_required_error()),
            Some(value)
                if value == expected && !(path == "b.7z" && forced.load(Ordering::SeqCst)) =>
            {
                Ok(sevenz_fm_core::parse_slt(FIXTURE))
            }
            Some(_) => Err(wrong_password_error()),
        }
    });
    let mut harness = state_harness(app);
    harness.run();

    let open_and_submit = |harness: &mut Harness<'static, App>, path: &str, password: &str| {
        let before = seen.lock().unwrap().len();
        harness.state_mut().dispatch(Command::OpenArchive {
            path: path.to_owned(),
        });
        wait_for(harness, |app| app.password_prompt.open);
        harness.state_mut().password_prompt.password = password.to_owned();
        harness.run();
        harness.root().get_by_label("OK").click();
        wait_for(harness, |app| {
            !app.entries.is_empty()
                && app.error.is_none()
                && seen.lock().unwrap().len() >= before + 2
        });
    };

    open_and_submit(&mut harness, "a.7z", "pw-a");
    open_and_submit(&mut harness, "b.7z", "pw-b");

    let before = seen.lock().unwrap().len();
    harness.state_mut().dispatch(Command::OpenArchive {
        path: "a.7z".to_owned(),
    });
    wait_for(&mut harness, |app| {
        seen.lock().unwrap().len() == before + 1 && (!app.entries.is_empty() || app.error.is_some())
    });
    assert!(
        !harness.state().password_prompt.open,
        "A's password must not be lost when B is remembered"
    );
    assert!(harness.state().error.is_none());

    harness.state_mut().dispatch(Command::OpenArchive {
        path: "b.7z".to_owned(),
    });
    wait_for(&mut harness, |app| {
        seen.lock().unwrap().len() == before + 2 && (!app.entries.is_empty() || app.error.is_some())
    });
    assert!(
        !harness.state().password_prompt.open,
        "B's password must not be lost when A is reopened"
    );
    assert!(harness.state().error.is_none());

    fail_b.store(true, Ordering::SeqCst);
    let before = seen.lock().unwrap().len();
    harness.state_mut().dispatch(Command::OpenArchive {
        path: "b.7z".to_owned(),
    });
    wait_for(&mut harness, |app| {
        app.password_prompt.open && seen.lock().unwrap().len() == before + 1
    });
    harness.state_mut().password_prompt.password = "bad-b".to_owned();
    harness.run();
    harness.root().get_by_label("OK").click();
    wait_for(&mut harness, |app| {
        app.password_prompt.open && seen.lock().unwrap().len() == before + 2
    });
    harness.state_mut().dispatch(Command::CancelPassword);
    harness.run();

    let before = seen.lock().unwrap().len();
    harness.state_mut().dispatch(Command::OpenArchive {
        path: "a.7z".to_owned(),
    });
    wait_for(&mut harness, |app| {
        seen.lock().unwrap().len() == before + 1 && (!app.entries.is_empty() || app.error.is_some())
    });
    assert!(
        !harness.state().password_prompt.open,
        "a wrong password for B must not forget A"
    );
    assert!(harness.state().error.is_none());
    let calls = seen.lock().unwrap().clone();
    assert_eq!(calls[before], ("a.7z".to_owned(), Some("pw-a".to_owned())));
    assert_eq!(
        calls[before - 1],
        ("b.7z".to_owned(), Some("bad-b".to_owned()))
    );
}

#[test]
fn password_prompt_and_ops_debug_never_leak_the_password() {
    let mut app = App::new(None);
    app.password_prompt.open = true;
    app.password_prompt.password = "hunter2".to_owned();
    let prompt_debug = format!("{:?}", app.password_prompt);
    assert!(!prompt_debug.contains("hunter2"), "{prompt_debug}");
    assert!(prompt_debug.contains("<redacted>"), "{prompt_debug}");

    let extract = Op::Extract {
        archive: "a.7z".to_owned(),
        paths: Vec::new(),
        dest: "out".to_owned(),
        password: Some("hunter2".to_owned()),
        overwrite: None,
        eliminate_dup: true,
    };
    let extract_debug = format!("{extract:?}");
    assert!(!extract_debug.contains("hunter2"), "{extract_debug}");
    assert!(extract_debug.contains("<redacted>"), "{extract_debug}");

    let test = Op::Test {
        targets: vec![TestTarget {
            archive: "a.7z".to_owned(),
            paths: Vec::new(),
        }],
        password: Some("hunter2".to_owned()),
    };
    let test_debug = format!("{test:?}");
    assert!(!test_debug.contains("hunter2"), "{test_debug}");
    assert!(test_debug.contains("<redacted>"), "{test_debug}");
}

fn destination_exists_error() -> io::Error {
    io::Error::other(
        "destination file already exists: 7zz asked whether to overwrite, which cannot be answered without a terminal",
    )
}

#[test]
fn a_destination_conflict_opens_the_overwrite_dialog_with_the_upstream_choices() {
    let mut app = app();
    app.op_runner = Arc::new(|_op, _control| Err(destination_exists_error()));
    let mut harness = state_harness(app);
    harness.run();
    start_extract(&mut harness);
    wait_for(&mut harness, |app| app.overwrite_prompt.open);
    assert_eq!(
        harness.state().error.as_deref(),
        Some(
            "destination file already exists: 7zz asked whether to overwrite, which cannot be answered without a terminal"
        )
    );
    assert!(!harness.state().password_prompt.open);
    assert!(harness.root().query_by_label("Progress").is_none());
    let window = harness.root().get_by_label("Confirm File Replace");
    window.get_by_label_contains("Destination folder already contains processed file.");
    window.get_by_label_contains("Would you like to replace the existing file");
    window.get_by_label_contains("destination file already exists");
    for label in [
        "Yes",
        "Yes to All",
        "Auto Rename",
        "No",
        "No to All",
        "Cancel",
    ] {
        window.get_by_label(label);
    }
}

#[test]
fn each_overwrite_choice_retries_with_its_verified_mode() {
    let cases = [
        ("Yes", OverwriteMode::Overwrite),
        ("Yes to All", OverwriteMode::Overwrite),
        ("Auto Rename", OverwriteMode::RenameNew),
        ("No", OverwriteMode::Skip),
        ("No to All", OverwriteMode::Skip),
    ];
    for (label, expected) in cases {
        let seen = Arc::new(Mutex::new(Vec::<Option<OverwriteMode>>::new()));
        let recorded = seen.clone();
        let mut app = app();
        app.op_runner = Arc::new(move |op, _control| {
            let Op::Extract { overwrite, .. } = op else {
                panic!("unexpected op");
            };
            recorded.lock().unwrap().push(overwrite);
            if overwrite.is_none() {
                Err(destination_exists_error())
            } else {
                Ok(OpOutcome::Completed)
            }
        });
        let mut harness = state_harness(app);
        harness.run();
        start_extract(&mut harness);
        wait_for(&mut harness, |app| app.overwrite_prompt.open);
        harness.root().get_by_label(label).click();
        wait_for(&mut harness, |app| {
            app.status.as_deref() == Some("extracted")
        });
        assert_eq!(&*seen.lock().unwrap(), &[None, Some(expected)], "{label}");
        assert!(
            !harness.state().overwrite_prompt.open,
            "{label} must dismiss the dialog"
        );
        assert!(harness.state().error.is_none(), "{label}");
        assert_eq!(
            harness.state().last_command(),
            Some(&Command::SubmitOverwrite { mode: expected }),
            "{label}"
        );
        assert!(
            harness
                .root()
                .query_by_label("Confirm File Replace")
                .is_none(),
            "{label}"
        );
    }
}

#[test]
fn cancelling_the_overwrite_prompt_does_not_retry_and_frees_the_slot() {
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = calls.clone();
    let mut app = app();
    app.op_runner = Arc::new(move |_op, _control| {
        counted.fetch_add(1, Ordering::SeqCst);
        Err(destination_exists_error())
    });
    let mut harness = state_harness(app);
    harness.run();
    start_extract(&mut harness);
    wait_for(&mut harness, |app| app.overwrite_prompt.open);
    harness.root().get_by_label("Cancel").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::CancelOverwrite)
    );
    assert!(!harness.state().overwrite_prompt.open);
    assert!(harness.state().error.is_none());
    assert!(
        harness
            .root()
            .query_by_label("Confirm File Replace")
            .is_none(),
        "the dialog must be dismissed"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1, "cancel must not retry");
    harness.state_mut().dispatch(Command::RequestExtract {
        paths: vec!["hello.txt".to_owned()],
    });
    harness.run();
    harness
        .root()
        .get_by_label_contains("Extract : sample.7z")
        .get_by_label("OK")
        .click();
    harness.run();
    wait_for(&mut harness, |app| app.overwrite_prompt.open);
    assert_eq!(
        calls.load(Ordering::SeqCst),
        2,
        "the op slot is free again after cancel"
    );
}

#[test]
fn an_overwrite_retry_keeps_the_password_and_never_shows_it() {
    let seen = Arc::new(Mutex::new(
        Vec::<(Option<String>, Option<OverwriteMode>)>::new(),
    ));
    let recorded = seen.clone();
    let mut app = App::from_entries(None, Vec::new());
    app.lister = Arc::new(|_path, password| {
        if password.is_none() {
            Err(password_required_error())
        } else {
            Ok(sevenz_fm_core::parse_slt(FIXTURE))
        }
    });
    app.op_runner = Arc::new(move |op, _control| {
        let Op::Extract {
            password,
            overwrite,
            ..
        } = op
        else {
            panic!("unexpected op");
        };
        recorded.lock().unwrap().push((password, overwrite));
        if overwrite.is_none() {
            Err(destination_exists_error())
        } else {
            Ok(OpOutcome::Completed)
        }
    });
    let mut harness = state_harness(app);
    harness.run();
    harness.state_mut().dispatch(Command::OpenArchive {
        path: "enc.7z".to_owned(),
    });
    wait_for(&mut harness, |app| app.password_prompt.open);
    harness.state_mut().password_prompt.password = "secret".to_owned();
    harness.run();
    harness.root().get_by_label("OK").click();
    wait_for(&mut harness, |app| !app.entries.is_empty());
    harness.root().get_by_label("hello.txt").click();
    harness.run();
    submit_toolbar_extract(&mut harness);
    wait_for(&mut harness, |app| app.overwrite_prompt.open);
    harness.root().get_by_label("Auto Rename").click();
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("extracted")
    });
    assert_eq!(
        &*seen.lock().unwrap(),
        &[
            (Some("secret".to_owned()), None),
            (Some("secret".to_owned()), Some(OverwriteMode::RenameNew)),
        ]
    );
    let status = harness.state().status.clone().unwrap_or_default();
    assert!(!status.contains("secret"), "{status}");
    let error = harness.state().error.clone().unwrap_or_default();
    assert!(!error.contains("secret"), "{error}");
}

struct TempTree(PathBuf);

impl TempTree {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("sevenz-fm-ui-{name}"));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempTree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn real_panel_app(src: &Path, dest: &Path) -> App {
    let mut app = App::new(None);
    app.panels[0].path = src.display().to_string();
    app.panels[0].address_input = src.display().to_string();
    app.panels[1].path = dest.display().to_string();
    app.panels[1].address_input = dest.display().to_string();
    app.panel_count = 2;
    app
}

fn wait_panel_ready(harness: &mut Harness<'static, App>, index: usize) {
    wait_for(harness, |app| {
        app.panels[index].listed_once && app.panels[index].list_rx.is_none()
    });
}

fn press_key(harness: &mut Harness<'static, App>, key: egui::Key) {
    harness.key_down(key);
    harness.key_up(key);
    harness.run();
}

fn copy_conflict_harness(records: &Arc<Mutex<Vec<RecordedFsOp>>>) -> Harness<'static, App> {
    let mut app = panel_app();
    app.fs_ops = recording_fs_ops(records, 1);
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    press_key(&mut harness, egui::Key::F5);
    harness.root().get_by_label("OK").click();
    wait_for(&mut harness, |app| app.file_overwrite_prompt.open);
    harness
}

fn read_file(path: &Path) -> String {
    std::fs::read_to_string(path).expect("read file")
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RecordedFsOp {
    op: FsOp,
    choices: Vec<FileOverwrite>,
}

fn recording_fs_ops(
    records: &Arc<Mutex<Vec<RecordedFsOp>>>,
    conflicts: usize,
) -> sevenz_fm::FsOpsProvider {
    let records = records.clone();
    Arc::new(move |op, control| {
        let mut choices = Vec::new();
        for _ in 0..conflicts {
            let question = match &op {
                FsOp::Copy { sources, dest, .. } => sevenz_fm::ConflictInfo {
                    source: sources.first().cloned().unwrap_or_default(),
                    destination: dest.clone(),
                    existing_size: Some(9),
                    existing_modified: None,
                    new_size: Some(9),
                },
                FsOp::Delete { paths } => sevenz_fm::ConflictInfo {
                    source: paths.first().cloned().unwrap_or_default(),
                    destination: fake_path(&["other"]),
                    existing_size: None,
                    existing_modified: None,
                    new_size: None,
                },
                FsOp::CreateFolder { path } | FsOp::CreateFile { path } => {
                    sevenz_fm::ConflictInfo {
                        source: path.clone(),
                        destination: path.clone(),
                        existing_size: None,
                        existing_modified: None,
                        new_size: None,
                    }
                }
                FsOp::Rename { path, .. } | FsOp::Split { path, .. } => sevenz_fm::ConflictInfo {
                    source: path.clone(),
                    destination: path.clone(),
                    existing_size: None,
                    existing_modified: None,
                    new_size: None,
                },
                FsOp::Combine { parts, dest } => sevenz_fm::ConflictInfo {
                    source: parts.first().cloned().unwrap_or_default(),
                    destination: dest.clone(),
                    existing_size: None,
                    existing_modified: None,
                    new_size: None,
                },
            };
            choices.push(control.ask(&question));
        }
        let cancelled = choices.contains(&FileOverwrite::Cancel);
        records.lock().unwrap().push(RecordedFsOp { op, choices });
        if cancelled {
            Ok(OpOutcome::Cancelled)
        } else {
            Ok(OpOutcome::Completed)
        }
    })
}

#[test]
fn copy_dialog_prefills_the_other_panel_and_copies_the_selection_parity_d_copydialog() {
    let root = TempTree::new("copy-flow");
    let src = root.path().join("src");
    let dest = root.path().join("dest");
    std::fs::create_dir_all(&src).expect("src dir");
    std::fs::create_dir_all(&dest).expect("dest dir");
    std::fs::write(src.join("alpha.txt"), "copied\n").expect("source file");
    let mut harness = state_harness(real_panel_app(&src, &dest));
    harness.run();
    wait_panel_ready(&mut harness, 0);
    wait_panel_ready(&mut harness, 1);
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    press_key(&mut harness, egui::Key::F5);
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestCopy { panel: 0 })
    );
    assert!(harness.state().copy_prompt.open);
    assert_eq!(harness.state().copy_prompt.dest, dest.display().to_string());
    harness.root().get_by_label("OK").click();
    wait_for(&mut harness, |app| app.status.as_deref() == Some("copied"));
    assert_eq!(read_file(&dest.join("alpha.txt")), "copied\n");
    assert_eq!(read_file(&src.join("alpha.txt")), "copied\n");
    assert!(harness.state().error.is_none());
}

#[test]
fn f6_dispatches_a_move_of_the_selected_sources() {
    let records = Arc::new(Mutex::new(Vec::new()));
    let mut app = panel_app();
    app.fs_ops = recording_fs_ops(&records, 0);
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    press_key(&mut harness, egui::Key::F6);
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestMove { panel: 0 })
    );
    assert!(harness.state().copy_prompt.move_mode);
    harness.root().get_by_label("OK").click();
    wait_for(&mut harness, |app| app.status.as_deref() == Some("moved"));
    assert_eq!(
        records.lock().unwrap().clone(),
        vec![RecordedFsOp {
            op: FsOp::Copy {
                sources: vec![fake_path(&["root", "alpha.txt"])],
                dest: fake_path(&["other"]),
                move_mode: true,
            },
            choices: Vec::new(),
        }]
    );
}

#[test]
fn copy_overwrite_yes_dispatches_the_choice_and_finishes() {
    let records = Arc::new(Mutex::new(Vec::new()));
    let mut harness = copy_conflict_harness(&records);
    let window = harness.root().get_by_label("Confirm File Replace");
    window.get_by_label_contains("Destination folder already contains processed file.");
    window.get_by_label_contains("Would you like to replace the existing file");
    window.get_by_label_contains("existing");
    for label in [
        "Yes",
        "Yes to All",
        "Auto Rename",
        "No",
        "No to All",
        "Cancel",
    ] {
        assert!(
            window.query_by_label(label).is_some(),
            "missing upstream choice {label}"
        );
    }
    harness.root().get_by_label("Yes").click();
    wait_for(&mut harness, |app| app.status.as_deref() == Some("copied"));
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SubmitFileOverwrite {
            choice: FileOverwrite::Yes
        })
    );
    assert_eq!(
        records.lock().unwrap().clone(),
        vec![RecordedFsOp {
            op: FsOp::Copy {
                sources: vec![fake_path(&["root", "alpha.txt"])],
                dest: fake_path(&["other"]),
                move_mode: false,
            },
            choices: vec![FileOverwrite::Yes],
        }]
    );
    assert!(!harness.state().file_overwrite_prompt.open);
}

#[test]
fn copy_overwrite_no_dispatches_the_choice_and_finishes() {
    let records = Arc::new(Mutex::new(Vec::new()));
    let mut harness = copy_conflict_harness(&records);
    harness.root().get_by_label("No").click();
    wait_for(&mut harness, |app| app.status.as_deref() == Some("copied"));
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SubmitFileOverwrite {
            choice: FileOverwrite::No
        })
    );
    assert_eq!(records.lock().unwrap()[0].choices, vec![FileOverwrite::No]);
}

#[test]
fn copy_overwrite_auto_rename_dispatches_the_choice_and_finishes() {
    let records = Arc::new(Mutex::new(Vec::new()));
    let mut harness = copy_conflict_harness(&records);
    harness.root().get_by_label("Auto Rename").click();
    wait_for(&mut harness, |app| app.status.as_deref() == Some("copied"));
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SubmitFileOverwrite {
            choice: FileOverwrite::AutoRename
        })
    );
    assert_eq!(
        records.lock().unwrap()[0].choices,
        vec![FileOverwrite::AutoRename]
    );
}

#[test]
fn copy_overwrite_cancel_stops_the_operation() {
    let records = Arc::new(Mutex::new(Vec::new()));
    let mut harness = copy_conflict_harness(&records);
    harness
        .root()
        .get_by_label("Confirm File Replace")
        .get_by_label("Cancel")
        .click();
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("cancelled")
    });
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SubmitFileOverwrite {
            choice: FileOverwrite::Cancel
        })
    );
    assert_eq!(
        records.lock().unwrap()[0].choices,
        vec![FileOverwrite::Cancel]
    );
    assert!(!harness.state().file_overwrite_prompt.open);
    assert!(harness.state().error.is_none());
}

#[test]
fn delete_key_confirms_and_removes_the_selected_file_parity_k_delete() {
    let root = TempTree::new("delete-file");
    let src = root.path().join("src");
    let dest = root.path().join("dest");
    std::fs::create_dir_all(&src).expect("src dir");
    std::fs::create_dir_all(&dest).expect("dest dir");
    std::fs::write(src.join("alpha.txt"), "delete me\n").expect("file");
    let mut harness = state_harness(real_panel_app(&src, &dest));
    harness.run();
    wait_panel_ready(&mut harness, 0);
    wait_panel_ready(&mut harness, 1);
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    press_key(&mut harness, egui::Key::Delete);
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestDelete { panel: 0 })
    );
    assert!(harness.state().delete_prompt.open);
    let window = harness.root().get_by_label("Confirm File Delete");
    window.get_by_label_contains("Are you sure you want to delete 'alpha.txt'?");
    harness.root().get_by_label("Yes").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::ConfirmDelete)
    );
    wait_for(&mut harness, |app| app.status.as_deref() == Some("deleted"));
    assert!(!src.join("alpha.txt").exists());
    assert!(harness.state().error.is_none());
}

#[test]
fn delete_on_a_directory_dispatches_one_delete_for_the_folder() {
    let records = Arc::new(Mutex::new(Vec::new()));
    let mut app = panel_app();
    app.fs_ops = recording_fs_ops(&records, 0);
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.root().get_by_label("sub").click();
    harness.run();
    press_key(&mut harness, egui::Key::Delete);
    let window = harness.root().get_by_label("Confirm Folder Delete");
    window.get_by_label_contains("delete the folder 'sub/' and all its contents");
    harness.root().get_by_label("Yes").click();
    wait_for(&mut harness, |app| app.status.as_deref() == Some("deleted"));
    assert_eq!(
        records.lock().unwrap().clone(),
        vec![RecordedFsOp {
            op: FsOp::Delete {
                paths: vec![fake_path(&["root", "sub"])],
            },
            choices: Vec::new(),
        }]
    );
}

#[test]
fn multi_selection_delete_confirms_the_count_and_dispatches_every_path() {
    let records = Arc::new(Mutex::new(Vec::new()));
    let mut app = panel_app();
    app.fs_ops = recording_fs_ops(&records, 0);
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "beta.txt".to_owned(),
        ctrl: true,
        shift: false,
    });
    harness.run();
    press_key(&mut harness, egui::Key::Delete);
    let window = harness.root().get_by_label("Confirm Multiple File Delete");
    window.get_by_label_contains("Are you sure you want to delete these 2 items?");
    harness.root().get_by_label("Yes").click();
    wait_for(&mut harness, |app| app.status.as_deref() == Some("deleted"));
    assert_eq!(
        records.lock().unwrap().clone(),
        vec![RecordedFsOp {
            op: FsOp::Delete {
                paths: vec![
                    fake_path(&["root", "alpha.txt"]),
                    fake_path(&["root", "beta.txt"]),
                ],
            },
            choices: Vec::new(),
        }]
    );
}

#[test]
fn delete_cancel_dispatches_nothing() {
    let records = Arc::new(Mutex::new(Vec::new()));
    let mut app = panel_app();
    app.fs_ops = recording_fs_ops(&records, 0);
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    press_key(&mut harness, egui::Key::Delete);
    harness.root().get_by_label("No").click();
    harness.run();
    assert_eq!(harness.state().last_command(), Some(&Command::CancelDelete));
    assert!(!harness.state().delete_prompt.open);
    assert!(harness.state().status.is_none());
    assert!(harness.state().error.is_none());
    assert!(records.lock().unwrap().is_empty());
}

#[test]
fn alt_enter_opens_properties_with_the_listing_fields_parity_m_properties_parity_tb_properties_parity_d_propertyname()
 {
    let mut harness = state_harness(archive_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    enter_dir(&mut harness, "arc.7z");
    wait_for_mount(&mut harness, &fake_path(&["root", "arc.7z"]));
    harness.root().get_by_label("hello.txt").click();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::ALT, egui::Key::Enter);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::ShowInfo { panel: 0 })
    );
    wait_for(&mut harness, |app| app.info_dialog.open);
    harness
        .root()
        .get_by_label("Properties")
        .get_by_label("hello.txt");
    harness.root().get_by_label("Close").click();
    harness.run();
    assert!(!harness.state().info_dialog.open);
}

#[test]
fn multiple_selected_items_show_aggregated_properties_rows_parity_d_listviewdialog_render() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    let root = harness.root();
    root.get_by_label("alpha.txt").click();
    harness.run();
    harness
        .root()
        .get_by_label("beta.txt")
        .click_modifiers(egui::Modifiers::CTRL);
    harness.run();
    harness
        .root()
        .get_by_label("sub")
        .click_modifiers(egui::Modifiers::CTRL);
    harness.run();
    harness.state_mut().dispatch(Command::ShowInfo { panel: 0 });
    harness.run();
    assert!(harness.state().info_dialog.open);
    assert_eq!(
        harness.state().info_dialog.rows,
        vec![
            (String::new(), "3 object(s) selected".to_owned()),
            ("Folders".to_owned(), "1".to_owned()),
            ("Files".to_owned(), "2".to_owned()),
            ("Size".to_owned(), "150".to_owned()),
            ("Path".to_owned(), fake_path(&["root"])),
        ]
    );
    let dialog = harness.root().get_by_label("Properties");
    dialog.get_by_label("3 object(s) selected");
    dialog.get_by_label("150");
}

#[test]
fn new_folder_key_dispatches_a_create_folder_for_the_named_path_parity_d_combodialog() {
    let records = Arc::new(Mutex::new(Vec::new()));
    let mut app = panel_app();
    app.fs_ops = recording_fs_ops(&records, 0);
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    press_key(&mut harness, egui::Key::F7);
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenNewFolder { panel: 0 })
    );
    let window = harness.root().get_by_label("Create Folder");
    window.get_by_label_contains("Folder name:");
    assert_eq!(harness.state().new_folder.name, "New Folder");
    harness.state_mut().new_folder.name = "created".to_owned();
    harness.run();
    harness.root().get_by_label("OK").click();
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("created folder")
    });
    assert_eq!(
        records.lock().unwrap().clone(),
        vec![RecordedFsOp {
            op: FsOp::CreateFolder {
                path: fake_path(&["root", "created"]),
            },
            choices: Vec::new(),
        }]
    );
    assert!(!harness.state().new_folder.open);
}

#[test]
fn create_file_dialog_uses_upstream_captions_and_dispatches_a_file_worker_parity_m_create_file_parity_s_create_file_parity_s_create_file_name_parity_s_create_file_default_name()
 {
    let records = Arc::new(Mutex::new(Vec::new()));
    let mut app = panel_app();
    app.fs_ops = recording_fs_ops(&records, 0);
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    open_top_menu(&mut harness, "File");
    click_menu_entry(&mut harness, "Create File");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenCreateFile { panel: 0 })
    );
    let window = harness.root().get_by_label("Create File");
    window.get_by_label_contains("File Name:");
    assert_eq!(harness.state().create_file.name, "New File");
    harness.state_mut().create_file.name = "made.txt".to_owned();
    harness.run();
    harness.root().get_by_label("OK").click();
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("created file")
    });
    assert_eq!(
        records.lock().unwrap().clone(),
        vec![RecordedFsOp {
            op: FsOp::CreateFile {
                path: fake_path(&["root", "made.txt"]),
            },
            choices: Vec::new(),
        }]
    );
    assert!(!harness.state().create_file.open);
}

#[test]
fn create_file_accelerator_opens_the_same_dialog_parity_m_create_file() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.key_down_modifiers(egui::Modifiers::CTRL, egui::Key::N);
    harness.key_up(egui::Key::N);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenCreateFile { panel: 0 })
    );
    harness.root().get_by_label("Create File");
}

#[test]
fn create_file_failure_reports_the_upstream_error_caption_parity_s_create_file_error() {
    let mut app = panel_app();
    app.fs_ops = Arc::new(|op, _control| match op {
        FsOp::CreateFile { path } => Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("denied for {path}"),
        )),
        _ => Ok(OpOutcome::Completed),
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness
        .state_mut()
        .dispatch(Command::OpenCreateFile { panel: 0 });
    harness.run();
    harness.state_mut().create_file.name = "blocked.txt".to_owned();
    harness.run();
    harness.root().get_by_label("OK").click();
    wait_for(&mut harness, |app| app.error.is_some());
    assert!(
        harness
            .state()
            .error
            .as_deref()
            .is_some_and(|error| error.starts_with("Error Creating File")),
        "unexpected error: {:?}",
        harness.state().error
    );
}

#[test]
fn create_folder_failure_uses_the_upstream_cannot_create_folder_string_parity_s_cannot_create_folder()
 {
    let mut app = panel_app();
    app.fs_ops = Arc::new(|op, _control| match op {
        FsOp::CreateFolder { path } => Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("denied for {path}"),
        )),
        _ => Ok(OpOutcome::Completed),
    });
    let mut harness = state_harness(app);
    harness.run();
    harness
        .state_mut()
        .dispatch(Command::OpenNewFolder { panel: 0 });
    harness.state_mut().new_folder.name = "blocked".to_owned();
    harness.run();
    harness.root().get_by_label("OK").click();
    wait_for(&mut harness, |app| app.error.is_some());
    let expected = format!("Cannot create folder '{}'", fake_path(&["root", "blocked"]));
    let error = harness.state().error.as_deref().unwrap_or_default();
    assert!(error.starts_with(&expected), "unexpected error: {error}");
    assert!(error.contains(&format!("denied for {}", fake_path(&["root", "blocked"]))));
    harness.root().get_by_label_contains(&expected);
}

#[test]
fn new_folder_rejects_invalid_names_visibly() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness
        .state_mut()
        .dispatch(Command::OpenNewFolder { panel: 0 });
    harness.state_mut().new_folder.name = "a/b".to_owned();
    harness.run();
    harness.root().get_by_label("OK").click();
    harness.run();
    harness.root().get_by_label_contains("invalid folder name");
    assert!(harness.state().new_folder.open);
}

#[test]
fn copy_dialog_browse_sets_the_destination() {
    let mut app = panel_app();
    app.dialogs = Arc::new(|kind| match kind {
        DialogKind::CopyDestination => Some(vec![PathBuf::from(fake_path(&["target"]))]),
        _ => None,
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    press_key(&mut harness, egui::Key::F5);
    harness.root().get_by_label("...").click();
    wait_for(&mut harness, |app| {
        app.last_command()
            == Some(&Command::SetCopyDestination {
                path: fake_path(&["target"]),
            })
    });
    assert_eq!(harness.state().copy_prompt.dest, fake_path(&["target"]));
}

#[test]
fn a_failed_file_operation_lands_in_the_error_banner() {
    let mut app = panel_app();
    app.fs_ops = Arc::new(|_op, _control| {
        Err(io::Error::other(format!(
            "cannot delete {}: Permission denied (os error 13)",
            fake_path(&["root", "alpha.txt"])
        )))
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    harness
        .state_mut()
        .dispatch(Command::RequestDelete { panel: 0 });
    harness.run();
    harness.root().get_by_label("Yes").click();
    wait_for(&mut harness, |app| app.error.is_some());
    assert_eq!(
        harness.state().error.as_deref(),
        Some(
            format!(
                "cannot delete {}: Permission denied (os error 13)",
                fake_path(&["root", "alpha.txt"])
            )
            .as_str()
        )
    );
    assert!(harness.state().status.is_none());
    harness
        .root()
        .get_by_label_contains("Permission denied (os error 13)");
}

#[test]
fn a_second_file_operation_while_one_runs_is_rejected_and_the_first_lands() {
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let mut app = panel_app();
    app.fs_ops = Arc::new(move |_op, _control| {
        let _ = gate.lock().unwrap().recv();
        Ok(OpOutcome::Completed)
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    harness
        .state_mut()
        .dispatch(Command::RequestDelete { panel: 0 });
    harness.run();
    harness.root().get_by_label("Yes").click();
    harness.run();
    assert_eq!(harness.state().status.as_deref(), Some("deleting 1 items"));
    harness
        .state_mut()
        .dispatch(Command::RequestDelete { panel: 0 });
    harness.run();
    harness
        .root()
        .get_by_label_contains("a file operation is already running");
    let _ = release.send(());
    wait_for(&mut harness, |app| app.status.as_deref() == Some("deleted"));
}

#[test]
fn cancelling_a_file_operation_reports_cancelled_and_frees_the_slot() {
    let cancelled = Arc::new(AtomicBool::new(false));
    let flag = cancelled.clone();
    let mut app = panel_app();
    app.fs_ops = Arc::new(move |_op, control| {
        loop {
            if control.cancel_requested() {
                flag.store(true, Ordering::SeqCst);
                return Ok(OpOutcome::Cancelled);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    harness
        .state_mut()
        .dispatch(Command::RequestDelete { panel: 0 });
    harness.run();
    harness.root().get_by_label("Yes").click();
    harness.run();
    let progress = harness.root().get_by_label("Progress");
    progress.get_by_label("Cancel").click();
    harness.run();
    confirm_cancel(&mut harness);
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("cancelled")
    });
    assert!(cancelled.load(Ordering::SeqCst));
    assert!(harness.state().error.is_none());
    assert!(harness.root().query_by_label("Progress").is_none());
}

#[test]
fn panel_operation_commands_open_their_dialogs() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();

    harness
        .state_mut()
        .dispatch(Command::RequestCopy { panel: 0 });
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestCopy { panel: 0 })
    );
    assert!(harness.state().copy_prompt.open);
    assert_eq!(harness.state().copy_prompt.dest, fake_path(&["other"]));
    harness.state_mut().dispatch(Command::CancelCopy);
    assert!(!harness.state().copy_prompt.open);

    harness
        .state_mut()
        .dispatch(Command::RequestMove { panel: 0 });
    harness.run();
    assert!(harness.state().copy_prompt.open);
    assert!(harness.state().copy_prompt.move_mode);
    harness.state_mut().dispatch(Command::CancelCopy);
    assert!(!harness.state().copy_prompt.open);

    harness
        .state_mut()
        .dispatch(Command::OpenNewFolder { panel: 0 });
    harness.state_mut().dispatch(Command::CancelNewFolder);
    assert!(!harness.state().new_folder.open);

    harness
        .state_mut()
        .dispatch(Command::RequestDelete { panel: 0 });
    assert!(harness.state().delete_prompt.open);
    assert_eq!(harness.state().delete_prompt.title, "Confirm File Delete");
    harness.state_mut().dispatch(Command::CancelDelete);
    assert!(!harness.state().delete_prompt.open);
}

#[test]
fn recording_fs_ops_records_the_dispatched_op_and_the_chosen_overwrite() {
    let records = Arc::new(Mutex::new(Vec::new()));
    let mut app = panel_app();
    app.fs_ops = recording_fs_ops(&records, 1);
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    press_key(&mut harness, egui::Key::F5);
    harness.root().get_by_label("OK").click();
    wait_for(&mut harness, |app| app.file_overwrite_prompt.open);
    harness.root().get_by_label("Yes to All").click();
    wait_for(&mut harness, |app| app.status.as_deref() == Some("copied"));
    let recorded = records.lock().unwrap().clone();
    assert_eq!(
        recorded,
        vec![RecordedFsOp {
            op: FsOp::Copy {
                sources: vec![fake_path(&["root", "alpha.txt"])],
                dest: fake_path(&["other"]),
                move_mode: false,
            },
            choices: vec![FileOverwrite::YesToAll],
        }]
    );
}

#[test]
fn f5_f6_f7_and_delete_accelerators_open_their_dialogs_parity_m_copy_to_parity_m_move_to_parity_m_create_folder_parity_m_delete_parity_k_f5_parity_k_f6()
 {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();

    press_key(&mut harness, egui::Key::F5);
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestCopy { panel: 0 })
    );
    harness.state_mut().dispatch(Command::CancelCopy);

    press_key(&mut harness, egui::Key::F6);
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestMove { panel: 0 })
    );
    harness.state_mut().dispatch(Command::CancelCopy);

    press_key(&mut harness, egui::Key::F7);
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenNewFolder { panel: 0 })
    );
    harness.state_mut().dispatch(Command::CancelNewFolder);

    press_key(&mut harness, egui::Key::Delete);
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestDelete { panel: 0 })
    );
    harness.state_mut().dispatch(Command::CancelDelete);
}

#[test]
fn toolbar_and_file_menu_file_operations_dispatch_for_the_focused_panel_parity_tb_copy_to_parity_tb_move_to_parity_tb_delete()
 {
    let mut harness = Harness::builder()
        .with_size([900.0, 400.0])
        .with_max_steps(16)
        .build_ui_state(|ui, app: &mut App| app.render(ui), panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());

    harness.root().get_by_label("Copy").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestCopy { panel: 0 })
    );
    harness.state_mut().dispatch(Command::CancelCopy);

    harness.root().get_by_label("Move").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestMove { panel: 0 })
    );
    harness.state_mut().dispatch(Command::CancelCopy);

    harness.root().get_by_label("Delete").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestDelete { panel: 0 })
    );
    harness.state_mut().dispatch(Command::CancelDelete);

    harness.root().get_by_label("File").click();
    harness.run();
    harness.root().get_by_label("Copy To…").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestCopy { panel: 0 })
    );
}

fn right_click_row(harness: &mut Harness<'static, App>, label: &str) {
    harness.root().get_by_label(label).click_secondary();
    harness.run();
}

fn right_click_at(harness: &mut Harness<'static, App>, pos: egui::Pos2) {
    harness.event(egui::Event::PointerMoved(pos));
    harness.event(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    harness.event(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
}

fn click_context_entry(harness: &mut Harness<'static, App>, label: &str) {
    harness
        .root()
        .query_all_by_label(label)
        .last()
        .unwrap_or_else(|| panic!("{label} is not in the context menu"))
        .scroll_to_me();
    harness.run();
    harness
        .root()
        .query_all_by_label(label)
        .last()
        .unwrap_or_else(|| panic!("{label} is not in the context menu"))
        .click();
}

fn context_menu_app() -> App {
    let mut app = archive_panel_app();
    app.panel_count = 1;
    app
}

#[test]
fn right_clicking_a_panel_row_opens_the_upstream_file_entries_parity_ctx_open_inside_parity_ctx_copy_to_parity_ctx_move_to_parity_ctx_delete_parity_ctx_properties_parity_ctx_create_folder_parity_ctx_rename_parity_ctx_crc_parity_ctx_create_file()
 {
    let mut harness = state_harness(context_menu_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());

    let labels = [
        "Open",
        "Open Inside",
        "Open Outside",
        "Rename",
        "Copy To…",
        "Move To…",
        "Delete",
        "Split file...",
        "Combine files...",
        "Properties",
        "CRC",
        "Create Folder",
        "Create File",
        "7-Zip",
    ];
    let before: Vec<usize> = labels
        .iter()
        .map(|label| harness.root().query_all_by_label(label).count())
        .collect();
    let absent = [
        "Open Inside *",
        "Open Inside #",
        "View",
        "Edit",
        "Comment...",
        "Diff",
        "Link...",
        "Alternate streams",
        "Exit",
        "Columns",
        "System",
        "Test",
        "Test archive",
    ];
    let absent_before: Vec<usize> = absent
        .iter()
        .map(|label| harness.root().query_all_by_label(label).count())
        .collect();

    right_click_row(&mut harness, "arc.7z");

    let root = harness.root();
    for (label, count) in labels.iter().zip(before) {
        assert_eq!(
            root.query_all_by_label(label).count(),
            count + 1,
            "{label} must be offered exactly once in the context menu"
        );
    }
    for (label, count) in absent.iter().zip(absent_before) {
        assert_eq!(
            root.query_all_by_label(label).count(),
            count,
            "{label} has no command here and must not be offered"
        );
    }
}

#[test]
fn right_clicking_an_unselected_row_selects_it_and_opens_its_file_menu() {
    let mut harness = state_harness(context_menu_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "sub".to_owned(),
        ctrl: false,
        shift: false,
    });
    assert_eq!(harness.state().focused_panel, 0);

    right_click_row(&mut harness, "readme.txt");

    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SelectPanelRow {
            panel: 0,
            name: "readme.txt".to_owned(),
            ctrl: false,
            shift: false,
        })
    );
    let selection = &harness.state().panels[0].selection;
    assert!(selection.selected.contains("readme.txt"));
    assert!(!selection.selected.contains("sub"));
    harness.root().get_by_label("Copy To…");
    click_context_entry(&mut harness, "7-Zip");
    harness.run();
    harness.root().get_by_label("Add to \"readme.7z\"");
}

#[test]
fn right_clicking_a_value_cell_opens_the_same_file_menu_and_selects_its_row() {
    let mut harness = state_harness(context_menu_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    let name = harness.root().get_by_label("arc.7z").rect();
    let value = harness.root().get_by_label("500").rect();
    assert!(
        value.min.x >= name.max.x,
        "500 must be a value cell outside the name cell: {name:?} {value:?}"
    );
    let before = harness.root().query_all_by_label("Copy To…").count();

    harness.root().get_by_label("500").click_secondary();
    harness.run();

    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SelectPanelRow {
            panel: 0,
            name: "arc.7z".to_owned(),
            ctrl: false,
            shift: false,
        })
    );
    assert!(
        harness.state().panels[0]
            .selection
            .selected
            .contains("arc.7z")
    );
    assert_eq!(
        harness.root().query_all_by_label("Copy To…").count(),
        before + 1,
        "the whole-row right-click must open the file menu"
    );
    click_context_entry(&mut harness, "7-Zip");
    harness.run();
    harness.root().get_by_label("Add to \"arc.7z\"");
}

#[test]
fn right_clicking_empty_space_opens_no_file_menu_and_keeps_the_selection() {
    let mut harness = tall_harness(context_menu_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "readme.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    let before = harness.state().last_command().cloned();
    let row = harness.root().get_by_label("readme.txt").rect();
    let status = harness
        .root()
        .get_by_label_contains("object(s) selected")
        .rect();
    let pos = egui::pos2(row.center().x, (row.max.y + status.min.y) / 2.0);
    assert!(pos.y > row.max.y + 4.0);
    let file_entries = harness.root().query_all_by_label("Copy To…").count();

    right_click_at(&mut harness, pos);

    assert_eq!(
        harness.root().query_all_by_label("Copy To…").count(),
        file_entries,
        "empty space must not open the file menu"
    );
    assert_eq!(harness.state().panels[0].selection.selected.len(), 1);
    assert_eq!(harness.state().last_command(), before.as_ref());
}

#[test]
fn right_clicking_a_header_keeps_only_the_column_menu_and_leaves_selection_alone() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    wait_panel_ready(&mut harness, 0);
    let before = harness.state().last_command().cloned();

    harness.root().get_by_label("Name").click_secondary();
    harness.run();

    assert!(
        harness.root().query_all_by_label("Created").count() > 1,
        "the column popup must still open on a header right-click"
    );
    assert_eq!(harness.root().query_all_by_label("Copy To…").count(), 0);
    assert!(harness.state().panels[0].selection.selected.is_empty());
    assert_eq!(harness.state().last_command(), before.as_ref());
}

#[test]
fn ctrl_and_shift_right_click_use_the_same_selection_modes_as_left_click() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());

    harness
        .root()
        .get_by_label("alpha.txt")
        .click_modifiers(egui::Modifiers::CTRL);
    harness.run();
    harness.root().get_by_label("beta.txt").click();
    harness.run();
    assert_eq!(harness.state().panels[0].selection.selected.len(), 1);
    harness
        .root()
        .get_by_label("middle.txt")
        .click_button_modifiers(egui::PointerButton::Secondary, egui::Modifiers::CTRL);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SelectPanelRow {
            panel: 0,
            name: "middle.txt".to_owned(),
            ctrl: true,
            shift: false,
        })
    );
    assert_eq!(harness.state().panels[0].selection.selected.len(), 2);

    press_key(&mut harness, egui::Key::Escape);
    harness
        .root()
        .get_by_label("sub")
        .click_button_modifiers(egui::PointerButton::Secondary, egui::Modifiers::SHIFT);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SelectPanelRow {
            panel: 0,
            name: "sub".to_owned(),
            ctrl: false,
            shift: true,
        })
    );
}

#[test]
fn right_clicking_selects_the_row_in_every_icon_and_list_view() {
    for mode in [ViewMode::LargeIcons, ViewMode::SmallIcons, ViewMode::List] {
        let mut harness = icon_mode_harness(mode);
        assert!(harness.state().panels[0].selection.selected.is_empty());

        harness.root().get_by_label("beta.txt").click_secondary();
        harness.run();

        assert_eq!(
            harness.state().last_command(),
            Some(&Command::SelectPanelRow {
                panel: 0,
                name: "beta.txt".to_owned(),
                ctrl: false,
                shift: false,
            }),
            "{mode:?}"
        );
        assert!(
            harness.state().panels[0]
                .selection
                .selected
                .contains("beta.txt"),
            "{mode:?} right-click must select the row"
        );
    }
}

#[test]
fn context_menu_open_navigates_a_directory_in_the_clicked_panel_parity_ctx_open() {
    let mut harness = state_harness(archive_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());

    right_click_row(&mut harness, "sub");
    click_context_entry(&mut harness, "Open");
    harness.run();

    assert_eq!(
        harness.state().last_command(),
        Some(&Command::NavigatePanel {
            panel: 0,
            path: fake_path(&["root", "sub"]),
        })
    );
    assert_eq!(harness.state().focused_panel, 0);
}

#[test]
fn context_menu_open_inside_mounts_an_archive_in_the_clicked_panel_parity_ctx_open_inside() {
    let mut harness = state_harness(archive_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());

    right_click_row(&mut harness, "arc.7z");
    click_context_entry(&mut harness, "Open Inside");
    harness.run();

    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenPanelEntry {
            panel: 0,
            name: "arc.7z".to_owned(),
        })
    );
    assert_eq!(harness.state().focused_panel, 0);
}

#[test]
fn context_menu_file_operations_dispatch_for_the_right_clicked_panel_parity_ctx_copy_to_parity_ctx_move_to_parity_ctx_delete_parity_ctx_properties_parity_ctx_create_folder()
 {
    for (label, expected) in [
        ("Copy To…", Command::RequestCopy { panel: 1 }),
        ("Move To…", Command::RequestMove { panel: 1 }),
        ("Delete", Command::RequestDelete { panel: 1 }),
        ("Properties", Command::ShowInfo { panel: 1 }),
        ("Create Folder", Command::OpenNewFolder { panel: 1 }),
    ] {
        let mut harness = state_harness(archive_panel_app());
        harness.run();
        wait_for(&mut harness, |app| !app.panels[1].entries.is_empty());
        assert_eq!(harness.state().focused_panel, 0);

        right_click_row(&mut harness, "gamma.txt");
        click_context_entry(&mut harness, label);
        harness.run();

        assert_eq!(harness.state().last_command(), Some(&expected), "{label}");
        assert_eq!(harness.state().focused_panel, 1, "{label}");
    }
}

#[test]
fn context_menu_rename_dispatches_for_the_right_clicked_panel_parity_ctx_rename() {
    let mut harness = state_harness(archive_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[1].entries.is_empty());
    assert_eq!(harness.state().focused_panel, 0);

    right_click_row(&mut harness, "gamma.txt");
    click_context_entry(&mut harness, "Rename");
    harness.run();

    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenRename { panel: 1 })
    );
}

#[test]
fn context_menu_create_file_dispatches_for_the_right_clicked_panel_parity_ctx_create_file() {
    let mut harness = state_harness(archive_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[1].entries.is_empty());
    assert_eq!(harness.state().focused_panel, 0);

    right_click_row(&mut harness, "gamma.txt");
    click_context_entry(&mut harness, "Create File");
    harness.run();

    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenCreateFile { panel: 1 })
    );
}

#[test]
fn context_menu_crc_submenu_dispatches_every_upstream_algorithm_parity_ctx_crc() {
    let mut harness = state_harness(archive_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[1].entries.is_empty());
    assert_eq!(harness.state().focused_panel, 0);

    for (label, algorithm) in [
        ("CRC-32", HashAlgorithm::Crc32),
        ("CRC-64", HashAlgorithm::Crc64),
        ("XXH64", HashAlgorithm::Xxh64),
        ("MD5", HashAlgorithm::Md5),
        ("SHA-1", HashAlgorithm::Sha1),
        ("SHA-256", HashAlgorithm::Sha256),
        ("SHA-384", HashAlgorithm::Sha384),
        ("SHA-512", HashAlgorithm::Sha512),
        ("SHA3-256", HashAlgorithm::Sha3_256),
        ("BLAKE2sp", HashAlgorithm::Blake2Sp),
        ("*", HashAlgorithm::All),
    ] {
        right_click_row(&mut harness, "gamma.txt");
        click_context_entry(&mut harness, "CRC");
        harness.run();
        harness.run();
        click_context_entry(&mut harness, label);
        harness.run();
        assert_eq!(
            harness.state().last_command(),
            Some(&Command::RequestHash { algorithm }),
            "{label}"
        );
    }
}

#[test]
fn context_menu_view_edit_and_open_outside_launch_the_configured_tools_parity_ctx_file_view_parity_ctx_file_edit_parity_ctx_open_outside()
 {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let recorded = calls.clone();
    let mut app = context_menu_app();
    app.options.editor.viewer = "/bin/view".to_owned();
    app.options.editor.editor = "/bin/edit".to_owned();
    app.external_tool = Arc::new(move |program, paths| {
        recorded.lock().unwrap().push((program, paths));
        Ok(())
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());

    for (label, kind) in [
        ("View", ExternalTool::Viewer),
        ("Edit", ExternalTool::Editor),
        ("Open Outside", ExternalTool::OpenOutside),
    ] {
        right_click_row(&mut harness, "readme.txt");
        click_context_entry(&mut harness, label);
        harness.run();
        assert_eq!(
            harness.state().last_command(),
            Some(&Command::LaunchTool { kind, panel: 0 }),
            "{label}"
        );
    }

    let calls = calls.lock().unwrap();
    assert_eq!(calls.len(), 3);
    assert_eq!(calls[0].0, "/bin/view");
    assert_eq!(calls[1].0, "/bin/edit");
    assert_eq!(calls[2].0, sevenz_fm_core::open_outside_program());
    assert!(calls[1].1.contains(&fake_path(&["root", "readme.txt"])));
}

#[test]
fn context_menu_hides_view_and_edit_without_a_tool_and_for_directories() {
    let mut harness = state_harness(context_menu_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    let views_before = harness.root().query_all_by_label("View").count();
    let edits_before = harness.root().query_all_by_label("Edit").count();

    right_click_row(&mut harness, "readme.txt");
    assert_eq!(
        harness.root().query_all_by_label("View").count(),
        views_before,
        "View needs a configured viewer"
    );
    assert_eq!(
        harness.root().query_all_by_label("Edit").count(),
        edits_before,
        "Edit needs a configured editor"
    );
    assert_eq!(
        harness.root().query_all_by_label("Open Outside").count(),
        1,
        "Open Outside uses the system default and stays available"
    );
    press_key(&mut harness, egui::Key::Escape);

    right_click_row(&mut harness, "sub");
    assert_eq!(
        harness.root().query_all_by_label("View").count(),
        views_before,
        "directories cannot be viewed"
    );
    assert_eq!(
        harness.root().query_all_by_label("Edit").count(),
        edits_before,
        "directories cannot be edited"
    );
    assert_eq!(
        harness.root().query_all_by_label("Open Outside").count(),
        0,
        "directories cannot be opened outside"
    );
}

#[test]
fn context_menu_seven_zip_submenu_prefills_or_runs_the_add_flow_parity_ctx_7z() {
    let mut app = context_menu_app();
    app.op_runner = Arc::new(|_op, _control| Ok(OpOutcome::Completed));
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());

    right_click_row(&mut harness, "readme.txt");
    click_context_entry(&mut harness, "7-Zip");
    harness.run();
    for label in [
        "Add to archive...",
        "Add to \"readme.7z\"",
        "Add to \"readme.zip\"",
    ] {
        assert_eq!(
            harness.root().query_all_by_label(label).count(),
            1,
            "{label} must be in the 7-Zip submenu"
        );
    }
    click_context_entry(&mut harness, "Add to archive...");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenAddDialogForPanel { panel: 0 })
    );
    assert!(harness.state().add.open);
    assert_eq!(
        harness.state().add.archive_path,
        fake_path(&["root", "readme.7z"])
    );
    assert_eq!(
        harness.state().add.paths,
        vec![fake_path(&["root", "readme.txt"])]
    );

    let mut app = context_menu_app();
    app.op_runner = Arc::new(|_op, _control| Ok(OpOutcome::Completed));
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    right_click_row(&mut harness, "readme.txt");
    click_context_entry(&mut harness, "7-Zip");
    harness.run();
    click_context_entry(&mut harness, "Add to \"readme.zip\"");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::AddPanelToArchive {
            panel: 0,
            format: sevenz_fm_core::Format::Zip,
        })
    );
    assert_eq!(
        harness.state().add.archive_path,
        fake_path(&["root", "readme.zip"])
    );
    assert_eq!(
        harness.state().add.paths,
        vec![fake_path(&["root", "readme.txt"])]
    );
}

#[test]
fn context_menu_split_dialog_renders_and_dispatches_a_real_file_parity_ctx_split() {
    let tree = TempTree::new("context-split");
    std::fs::write(tree.path().join("payload.bin"), [0u8; 20]).expect("write payload");
    let volumes = tree.path().join("volumes");
    let records = Arc::new(Mutex::new(Vec::new()));
    let mut app = App::new(None);
    app.panels[0].path = tree.path().display().to_string();
    app.panels[0].address_input = tree.path().display().to_string();
    app.panel_count = 1;
    app.fs_ops = recording_fs_ops(&records, 0);
    let mut harness = state_harness(app);
    harness.run();
    wait_panel_ready(&mut harness, 0);

    right_click_row(&mut harness, "payload.bin");
    click_context_entry(&mut harness, "Split file...");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestSplit { panel: 0 })
    );
    assert!(harness.state().split.open);
    harness.root().get_by_label_contains("Split File");
    harness.root().get_by_label("Split to volumes,  bytes:");

    harness.state_mut().split.volume = "4".to_owned();
    harness.state_mut().split.destination = volumes.display().to_string();
    harness.run();
    harness
        .root()
        .get_by_label_contains("Split File")
        .get_by_label("OK")
        .click();
    harness.run();
    assert_eq!(harness.state().last_command(), Some(&Command::SubmitSplit));
    wait_for(&mut harness, |_| !records.lock().unwrap().is_empty());
    let records = records.lock().unwrap();
    assert_eq!(
        records[0].op,
        FsOp::Split {
            path: tree.path().join("payload.bin").display().to_string(),
            dest: volumes.display().to_string(),
            volumes: vec![4],
        }
    );
}

#[test]
fn context_menu_combine_dialog_renders_and_dispatches_the_selected_volumes_parity_ctx_combine() {
    let tree = TempTree::new("context-combine");
    std::fs::write(tree.path().join("payload.bin.001"), b"one").expect("part one");
    std::fs::write(tree.path().join("payload.bin.002"), b"two").expect("part two");
    let restored = tree.path().join("restored");
    let records = Arc::new(Mutex::new(Vec::new()));
    let mut app = App::new(None);
    app.panels[0].path = tree.path().display().to_string();
    app.panels[0].address_input = tree.path().display().to_string();
    app.panel_count = 1;
    app.fs_ops = recording_fs_ops(&records, 0);
    let mut harness = state_harness(app);
    harness.run();
    wait_panel_ready(&mut harness, 0);

    right_click_row(&mut harness, "payload.bin.001");
    click_context_entry(&mut harness, "Combine files...");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestCombine { panel: 0 })
    );
    assert!(harness.state().combine.open);
    harness.root().get_by_label_contains("Combine Files");
    harness.root().get_by_label("Combine to:");

    harness.state_mut().combine.destination = restored.display().to_string();
    harness.run();
    harness
        .root()
        .get_by_label_contains("Combine Files")
        .get_by_label("OK")
        .click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SubmitCombine)
    );
    wait_for(&mut harness, |_| !records.lock().unwrap().is_empty());
    let records = records.lock().unwrap();
    assert_eq!(
        records[0].op,
        FsOp::Combine {
            parts: vec![
                tree.path().join("payload.bin.001").display().to_string(),
                tree.path().join("payload.bin.002").display().to_string(),
            ],
            dest: restored.display().to_string(),
        }
    );
}

#[test]
fn context_menu_combine_reports_a_file_it_cannot_detect_as_a_split_volume_parity_ctx_combine() {
    let tree = TempTree::new("context-combine-invalid");
    std::fs::write(tree.path().join("notes.txt"), b"plain").expect("write notes");
    let mut app = App::new(None);
    app.panels[0].path = tree.path().display().to_string();
    app.panels[0].address_input = tree.path().display().to_string();
    app.panel_count = 1;
    let mut harness = state_harness(app);
    harness.run();
    wait_panel_ready(&mut harness, 0);

    right_click_row(&mut harness, "notes.txt");
    click_context_entry(&mut harness, "Combine files...");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestCombine { panel: 0 })
    );
    assert_eq!(
        harness.state().error.as_deref(),
        Some(Str::CombineCantDetect.text(Locale::En))
    );
}

#[test]
fn dismissing_the_context_menu_keeps_the_right_click_selection_and_adds_no_command() {
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    let mut app = archive_panel_app();
    app.dialogs = Arc::new(move |_kind| {
        counter.fetch_add(1, Ordering::SeqCst);
        None
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().panels[0]
        .selection
        .selected
        .insert("alpha.txt".to_owned());
    harness
        .state_mut()
        .dispatch(Command::FocusPanel { panel: 1 });

    right_click_row(&mut harness, "readme.txt");
    assert!(
        harness.root().query_by_label("Create Folder").is_some(),
        "the menu should be open before dismissal"
    );
    assert_eq!(harness.state().focused_panel, 0);
    let selected = harness.state().panels[0].selection.selected.clone();
    assert!(selected.contains("readme.txt"));
    assert!(!selected.contains("alpha.txt"));
    let before = harness.state().last_command().cloned();
    press_key(&mut harness, egui::Key::Escape);

    assert!(
        harness.root().query_by_label("Create Folder").is_none(),
        "Escape should dismiss the menu"
    );
    assert_eq!(harness.state().focused_panel, 0);
    assert_eq!(harness.state().panels[0].selection.selected, selected);
    assert_eq!(harness.state().last_command(), before.as_ref());
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

fn small_window_harness() -> Harness<'static, App> {
    Harness::builder()
        .with_size([380.0, 300.0])
        .with_max_steps(16)
        .with_context_setup(sevenz_fm::install_cjk_font)
        .build_ui_state(|ui, app: &mut App| app.render(ui), app())
}

fn popup_menu<'a>(harness: &'a Harness<'static, App>, caption: &'a str) -> Node<'a> {
    harness
        .root()
        .get_by_label(caption)
        .children()
        .find(|node| node.accesskit_node().role() == Role::Menu)
        .unwrap_or_else(|| panic!("{caption} menu is not open"))
}

fn collect_menu_buttons(node: Node<'_>, items: &mut Vec<(String, egui::Rect)>) {
    for child in node.children() {
        if child.accesskit_node().role() == Role::Button
            && let Some(label) = child.accesskit_node().label()
        {
            items.push((label.to_owned(), child.rect()));
        }
        collect_menu_buttons(child, items);
    }
}

fn menu_item_rects(harness: &Harness<'static, App>, caption: &str) -> Vec<(String, egui::Rect)> {
    let mut items = Vec::new();
    collect_menu_buttons(popup_menu(harness, caption), &mut items);
    items
}

fn collect_scroll_bars(node: Node<'_>, rects: &mut Vec<egui::Rect>) {
    for child in node.children() {
        if child.accesskit_node().role() == Role::ScrollBar {
            rects.push(child.rect());
        }
        collect_scroll_bars(child, rects);
    }
}

fn assert_popup_surface_inside(harness: &Harness<'static, App>, caption: &str, popup: Node<'_>) {
    let viewport = harness.ctx.content_rect();
    let mut bars = Vec::new();
    collect_scroll_bars(popup, &mut bars);
    if bars.is_empty() {
        let mut items = Vec::new();
        collect_menu_buttons(popup, &mut items);
        for (label, rect) in items {
            assert!(
                viewport.contains_rect(rect),
                "{caption} item {label} sits outside the {viewport:?} viewport: {rect:?}"
            );
        }
    }
    for rect in bars {
        assert!(
            viewport.contains_rect(rect),
            "{caption} scroll surface sits outside the {viewport:?} viewport: {rect:?}"
        );
    }
}

fn assert_every_item_reachable(
    harness: &mut Harness<'static, App>,
    caption: &str,
    labels: Vec<String>,
) {
    assert!(!labels.is_empty(), "{caption} menu has no items");
    let viewport = harness.ctx.content_rect();
    for label in labels {
        popup_menu(harness, caption)
            .get_by_label(&label)
            .scroll_to_me();
        harness.run();
        let rect = popup_menu(harness, caption).get_by_label(&label).rect();
        assert!(
            viewport.contains_rect(rect),
            "{caption} item {label} cannot be brought inside the {viewport:?} viewport: {rect:?}"
        );
    }
}

fn open_top_menu(harness: &mut Harness<'static, App>, label: &str) {
    harness.root().get_by_label(label).click();
    harness.run();
}

fn open_small_window_menu(harness: &mut Harness<'static, App>, label: &str) {
    open_top_menu(harness, label);
    harness.run();
}

fn click_menu_entry(harness: &mut Harness<'static, App>, label: &str) {
    harness.root().get_by_label(label).scroll_to_me();
    harness.run();
    harness.root().get_by_label(label).click();
}

#[test]
fn every_top_level_menu_stays_inside_a_small_window_and_scrolls_to_all_items() {
    let mut harness = small_window_harness();
    harness.run();
    for caption in ["File", "Edit", "View", "Favorites", "Tools", "Help"] {
        open_small_window_menu(&mut harness, caption);
        assert_popup_surface_inside(&harness, caption, popup_menu(&harness, caption));
        let labels: Vec<String> = menu_item_rects(&harness, caption)
            .into_iter()
            .map(|(label, _)| label)
            .collect();
        assert_every_item_reachable(&mut harness, caption, labels);
        harness.root().get_by_label(caption).click();
        harness.run();
    }
}

#[test]
fn crc_toolbars_theme_and_mode_submenus_stay_inside_a_small_window() {
    let mut harness = small_window_harness();
    harness.run();
    for (parent, caption) in [
        ("File", "CRC"),
        ("View", "Toolbars"),
        ("View", "Theme"),
        ("View", "Mode"),
    ] {
        open_small_window_menu(&mut harness, parent);
        popup_menu(&harness, parent)
            .get_by_label(caption)
            .scroll_to_me();
        harness.run();
        popup_menu(&harness, parent).get_by_label(caption).click();
        harness.run();
        harness.run();
        let submenu = popup_menu(&harness, parent)
            .get_by_label(caption)
            .children()
            .find(|node| node.accesskit_node().role() == Role::Menu)
            .unwrap_or_else(|| panic!("{caption} submenu is not open"));
        assert_popup_surface_inside(&harness, caption, submenu);
        let mut items = Vec::new();
        collect_menu_buttons(submenu, &mut items);
        let labels: Vec<String> = items.into_iter().map(|(label, _)| label).collect();
        assert!(!labels.is_empty(), "{caption} submenu has no items");
        let viewport = harness.ctx.content_rect();
        for label in labels {
            submenu_label(&harness, parent, caption, &label).scroll_to_me();
            harness.run();
            let rect = submenu_label(&harness, parent, caption, &label).rect();
            assert!(
                viewport.contains_rect(rect),
                "{caption} item {label} cannot be brought inside the {viewport:?} viewport: {rect:?}"
            );
        }
        harness.root().get_by_label(parent).click();
        harness.run();
    }
}

fn submenu_label<'a>(
    harness: &'a Harness<'static, App>,
    parent: &'a str,
    caption: &'a str,
    label: &'a str,
) -> Node<'a> {
    popup_menu(harness, parent)
        .get_by_label(caption)
        .children()
        .find(|node| node.accesskit_node().role() == Role::Menu)
        .unwrap_or_else(|| panic!("{caption} submenu is not open"))
        .get_by_label(label)
}

#[test]
fn view_favorites_and_help_menus_render_only_actions_that_exist_parity_m_view_parity_m_favorites_parity_m_help()
 {
    let mut harness = state_harness(panel_app());
    harness.run();
    for label in ["View", "Favorites", "Help"] {
        harness.root().get_by_label(label);
    }
    open_top_menu(&mut harness, "View");
    for entry in [
        "Refresh",
        "Folders History...",
        "Flat View",
        "List",
        "Details",
        "Open Root Folder",
        "Up One Level",
        "2 Panels",
    ] {
        harness.root().get_by_label(entry);
    }
    harness.run();
    press_key(&mut harness, egui::Key::Escape);
    open_top_menu(&mut harness, "Favorites");
    harness.root().get_by_label("Add folder to Favorites as");
    harness.run();
    press_key(&mut harness, egui::Key::Escape);
    open_top_menu(&mut harness, "Help");
    harness.root().get_by_label("About 7-Zip...");
}

#[test]
fn view_menu_refresh_and_ctrl_r_restart_the_panel_listing_parity_m_view_refresh() {
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    let mut app = panel_app();
    app.fs_lister = Arc::new(move |path: String| {
        counter.fetch_add(1, Ordering::SeqCst);
        fs_map()(path)
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| {
        !app.panels[0].entries.is_empty()
            && app
                .panels
                .iter()
                .take(app.panel_count)
                .all(|p| p.list_rx.is_none())
    });
    let before = calls.load(Ordering::SeqCst);
    open_top_menu(&mut harness, "View");
    click_menu_entry(&mut harness, "Refresh");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&sevenz_fm::Command::RefreshPanels)
    );
    wait_for(&mut harness, |_| calls.load(Ordering::SeqCst) >= before + 2);
    assert_eq!(calls.load(Ordering::SeqCst), before + 2);
    wait_for(&mut harness, |app| app.panels[0].list_rx.is_none());
    harness.key_down_modifiers(
        egui::Modifiers {
            ctrl: true,
            ..Default::default()
        },
        egui::Key::R,
    );
    harness.key_up(egui::Key::R);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&sevenz_fm::Command::RefreshPanels)
    );
}

#[test]
fn folder_history_remembers_navigation_and_opens_a_visited_folder_parity_m_folders_history_parity_k_f12_parity_a_vk_f12()
 {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::NavigatePanel {
        panel: 0,
        path: fake_path(&["root", "sub"]),
    });
    wait_for(&mut harness, |app| {
        app.panels[0].path == fake_path(&["root", "sub"]) && app.panels[0].list_rx.is_none()
    });
    assert!(
        harness
            .state()
            .folder_history
            .contains(&fake_path(&["root"]))
    );
    harness.key_down_modifiers(
        egui::Modifiers {
            alt: true,
            ..Default::default()
        },
        egui::Key::F12,
    );
    harness.key_up(egui::Key::F12);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenFoldersHistory)
    );
    harness.root().get_by_label("Folders History");
    harness
        .root()
        .query_all_by_label(&fake_path(&["root"]))
        .last()
        .expect("history entry")
        .click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::NavigatePanel {
            panel: 0,
            path: fake_path(&["root"])
        })
    );
}

#[test]
fn folder_history_window_uses_the_upstream_caption_parity_s_folders_history() {
    let mut harness = state_harness(panel_app());
    harness.run();
    harness.state_mut().dispatch(Command::OpenFoldersHistory);
    harness.run();
    harness.root().get_by_label("Folders History");
    harness.state_mut().dispatch(Command::SetLocale {
        locale: Locale::PtBr,
    });
    harness.run();
    harness
        .root()
        .get_by_label(Str::FoldersHistoryTitle.text(Locale::PtBr));
}

#[test]
fn rename_failure_shows_the_upstream_error_caption_parity_s_error_renaming() {
    let mut app = panel_app();
    app.fs_ops = Arc::new(|op, _control| match op {
        FsOp::Rename { path, .. } => Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("denied for {path}"),
        )),
        _ => Ok(OpOutcome::Completed),
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    press_key(&mut harness, egui::Key::F2);
    harness.state_mut().rename.input = "renamed.txt".to_owned();
    harness.run();
    harness.root().get_by_label("OK").click();
    wait_for(&mut harness, |app| app.error.is_some());
    let error = harness.state().error.as_deref().unwrap_or_default();
    assert!(
        error.starts_with("Error Renaming File or Folder"),
        "unexpected error: {error}"
    );
    assert!(error.contains(&format!("denied for {}", fake_path(&["root", "alpha.txt"]))));
    harness
        .root()
        .get_by_label_contains("Error Renaming File or Folder");
}

#[test]
fn favorites_menu_adds_the_focused_folder_and_navigates_to_a_saved_one_parity_m_add_to_favorites_parity_m_favorites_dynamic()
 {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    open_top_menu(&mut harness, "Favorites");
    click_menu_entry(&mut harness, "Add folder to Favorites as");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::AddFavorite { panel: 0 })
    );
    assert!(harness.state().favorites.contains(&fake_path(&["root"])));
    harness.root().get_by_label("folder added to Favorites");
    harness.state_mut().dispatch(Command::NavigatePanel {
        panel: 0,
        path: fake_path(&["other"]),
    });
    wait_for(&mut harness, |app| {
        app.panels[0].path == fake_path(&["other"])
    });
    open_top_menu(&mut harness, "Favorites");
    harness
        .root()
        .query_all_by_label(&fake_path(&["root"]))
        .last()
        .expect("favorite entry")
        .scroll_to_me();
    harness.run();
    harness
        .root()
        .query_all_by_label(&fake_path(&["root"]))
        .last()
        .expect("favorite entry")
        .click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::NavigatePanel {
            panel: 0,
            path: fake_path(&["root"])
        })
    );
}

#[test]
fn f1_and_help_contents_open_the_host_documentation_parity_a_vk_f1_parity_m_help_contents() {
    let opened = Arc::new(Mutex::new(Vec::new()));
    let recorder = opened.clone();
    let mut app = app();
    app.help = Arc::new(move || {
        recorder.lock().unwrap().push(HELP_URL.to_owned());
        Ok(())
    });
    let mut harness = state_harness(app);
    harness.run();
    press_key(&mut harness, egui::Key::F1);
    assert_eq!(harness.state().last_command(), Some(&Command::ShowHelp));
    assert_eq!(opened.lock().unwrap().as_slice(), [HELP_URL]);
    open_top_menu(&mut harness, "Help");
    click_menu_entry(&mut harness, "Contents...");
    harness.run();
    assert_eq!(harness.state().last_command(), Some(&Command::ShowHelp));
    assert_eq!(opened.lock().unwrap().as_slice(), [HELP_URL, HELP_URL]);
}

#[test]
fn help_failure_surfaces_in_the_error_banner_parity_a_vk_f1() {
    let mut app = app();
    app.help = Arc::new(|| Err(io::Error::other("no host browser")));
    let mut harness = state_harness(app);
    harness.run();
    press_key(&mut harness, egui::Key::F1);
    harness.root().get_by_label_contains("no host browser");
}

#[test]
fn help_about_entry_opens_a_window_parity_m_about() {
    let mut harness = state_harness(panel_app());
    harness.run();
    open_top_menu(&mut harness, "Help");
    click_menu_entry(&mut harness, "About 7-Zip...");
    harness.run();
    assert_eq!(harness.state().last_command(), Some(&Command::ShowAbout));
    harness.root().get_by_label("About 7-Zip");
    harness.root().get_by_label("7-Zip is free software");
}

#[test]
fn about_dialog_renders_upstream_captions_version_and_buttons_parity_d_aboutdialog_render() {
    let mut harness = state_harness(panel_app());
    harness.run();
    harness.state_mut().dispatch(Command::ShowAbout);
    harness.run();
    let root = harness.root();
    root.get_by_label("About 7-Zip");
    root.get_by_label("7-Zip 26.06");
    root.get_by_label("2026-11-06");
    root.get_by_label("Copyright (c) 1999-2026 Igor Pavlov");
    root.get_by_label("7-Zip is free software");
    let ok = root.get_by_label("OK").rect();
    let homepage = root.get_by_label("www.7-zip.org").rect();
    assert!(
        ok.max.x < homepage.min.x,
        "upstream DEFPUSHBUTTON OK precedes the homepage button"
    );
    root.get_by_label("OK").click();
    harness.run();
    assert_eq!(harness.state().last_command(), Some(&Command::CloseAbout));
    assert!(!harness.state().about_open);
}

#[test]
fn f2_renames_the_selected_item_through_the_file_worker_parity_m_rename_parity_k_f2() {
    let records = Arc::new(Mutex::new(Vec::new()));
    let mut app = panel_app();
    app.fs_ops = recording_fs_ops(&records, 0);
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    press_key(&mut harness, egui::Key::F2);
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenRename { panel: 0 })
    );
    assert!(
        harness.root().query_all_by_label("New name:").count() >= 1,
        "the rename dialog labels its name field"
    );
    harness.state_mut().rename.input = "renamed.txt".to_owned();
    harness.root().get_by_label("OK").click();
    harness.run();
    assert_eq!(harness.state().last_command(), Some(&Command::SubmitRename));
    wait_for(&mut harness, |_| records.lock().unwrap().len() == 1);
    assert_eq!(
        records.lock().unwrap().clone(),
        vec![RecordedFsOp {
            op: FsOp::Rename {
                path: fake_path(&["root", "alpha.txt"]),
                new_name: "renamed.txt".to_owned(),
            },
            choices: Vec::new(),
        }]
    );
}

#[test]
fn select_and_deselect_by_mask_and_type_change_the_focused_panel_selection_parity_m_select_parity_m_deselect_parity_m_select_by_type_parity_m_deselect_by_type_parity_m_deselect_all_parity_k_add_parity_k_subtract()
 {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    open_top_menu(&mut harness, "Edit");
    click_menu_entry(&mut harness, "Select...");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenSelectionDialog {
            panel: 0,
            select: true
        })
    );
    assert!(
        harness.root().query_all_by_label("Mask:").count() >= 1,
        "the selection dialog uses the upstream Mask: label"
    );
    harness.state_mut().selection_dialog.mask = "*.txt".to_owned();
    harness.root().get_by_label("OK").click();
    harness.run();
    let selected = harness.state().panels[0].selection.selected.clone();
    assert_eq!(
        selected,
        ["alpha.txt", "beta.txt", "middle.txt"]
            .into_iter()
            .map(str::to_owned)
            .collect()
    );
    open_top_menu(&mut harness, "Edit");
    click_menu_entry(&mut harness, "Deselect...");
    harness.run();
    harness.state_mut().selection_dialog.mask = "beta*".to_owned();
    harness.root().get_by_label("OK").click();
    harness.run();
    assert!(
        !harness.state().panels[0]
            .selection
            .selected
            .contains("beta.txt")
    );
    open_top_menu(&mut harness, "Edit");
    click_menu_entry(&mut harness, "Select by Type");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SelectByType {
            panel: 0,
            select: true
        })
    );
    open_top_menu(&mut harness, "Edit");
    click_menu_entry(&mut harness, "Deselect by Type");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SelectByType {
            panel: 0,
            select: false
        })
    );
    open_top_menu(&mut harness, "Edit");
    click_menu_entry(&mut harness, "Deselect All");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::DeselectAllPanel { panel: 0 })
    );
    assert!(harness.state().panels[0].selection.selected.is_empty());
    press_key(&mut harness, egui::Key::Plus);
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenSelectionDialog {
            panel: 0,
            select: true
        })
    );
    harness.state_mut().dispatch(Command::CancelSelection);
    press_key(&mut harness, egui::Key::Minus);
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenSelectionDialog {
            panel: 0,
            select: false
        })
    );
    harness.state_mut().dispatch(Command::CancelSelection);
}

#[test]
fn flat_view_lists_nested_files_and_toggles_back_parity_m_view_flat_view() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let recorded = calls.clone();
    let mut app = panel_app();
    app.flat_lister = Arc::new(move |path: String| {
        recorded.lock().unwrap().push(path.clone());
        sevenz_fm_core::flat_entries(&path, |path| {
            Ok(match path {
                p if p == fake_path(&["root"]) => root_entries(),
                p if p == fake_path(&["root", "sub"]) => sub_entries(),
                p if p == fake_path(&["other"]) => other_entries(),
                _ => Vec::new(),
            })
        })
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    open_top_menu(&mut harness, "View");
    click_menu_entry(&mut harness, "Flat View");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::ToggleFlatView { panel: 0 })
    );
    assert!(harness.state().panels[0].flat);
    wait_for(&mut harness, |app| {
        app.panels[0]
            .entries
            .iter()
            .any(|entry| entry.name == "sub/inner.txt")
    });
    harness.root().get_by_label("sub/inner.txt");
    harness
        .state_mut()
        .dispatch(Command::ToggleFlatView { panel: 0 });
    harness.run();
    assert!(!harness.state().panels[0].flat);
    wait_for(&mut harness, |app| {
        app.panels[0]
            .entries
            .iter()
            .any(|entry| entry.name == "alpha.txt")
    });
}

#[test]
fn list_and_details_view_modes_change_the_rendered_columns_parity_m_view_list_parity_m_view_details()
 {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.root().get_by_label("Size");
    open_top_menu(&mut harness, "View");
    click_menu_entry(&mut harness, "List");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetViewMode {
            panel: 0,
            mode: sevenz_fm::ViewMode::List
        })
    );
    assert!(harness.root().query_by_label("Size").is_none());
    harness.root().get_by_label("alpha.txt");
    open_top_menu(&mut harness, "View");
    click_menu_entry(&mut harness, "Details");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetViewMode {
            panel: 0,
            mode: sevenz_fm::ViewMode::Details
        })
    );
    harness.root().get_by_label("Size");
}

#[test]
fn arrow_keys_move_focus_and_shift_extends_the_selection_parity_k_up_parity_k_down() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    press_key(&mut harness, egui::Key::ArrowDown);
    assert_eq!(
        harness.state().panels[0].selection.focused_row.as_deref(),
        Some("beta.txt")
    );
    harness
        .state_mut()
        .dispatch(Command::DeselectAllPanel { panel: 0 });
    harness.key_down_modifiers(
        egui::Modifiers {
            shift: true,
            ..Default::default()
        },
        egui::Key::ArrowUp,
    );
    harness.key_up(egui::Key::ArrowUp);
    harness.run();
    assert_eq!(
        harness.state().panels[0].selection.focused_row.as_deref(),
        Some("alpha.txt")
    );
    assert!(
        harness.state().panels[0]
            .selection
            .selected
            .contains("alpha.txt")
    );
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "sub".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    press_key(&mut harness, egui::Key::ArrowUp);
    assert_eq!(
        harness.state().panels[0].selection.focused_row.as_deref(),
        Some("sub"),
        "the hidden parent row must not take keyboard focus"
    );
    show_dots_on(&mut harness);
    press_key(&mut harness, egui::Key::ArrowUp);
    assert_eq!(
        harness.state().panels[0].selection.focused_row.as_deref(),
        Some(".."),
        "the enabled parent row joins keyboard navigation"
    );
}

#[test]
fn insert_toggles_the_focused_row_and_advances_focus_parity_k_insert() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    press_key(&mut harness, egui::Key::Insert);
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::ToggleFocusedPanelRow { panel: 0 })
    );
    let selection = &harness.state().panels[0].selection;
    assert!(!selection.selected.contains("alpha.txt"));
    assert_eq!(selection.focused_row.as_deref(), Some("beta.txt"));
    press_key(&mut harness, egui::Key::Insert);
    assert!(
        harness.state().panels[0]
            .selection
            .selected
            .contains("beta.txt")
    );
    assert_eq!(
        harness.state().panels[0].selection.focused_row.as_deref(),
        Some("middle.txt")
    );
}

#[test]
fn shift_arrows_extend_the_selection_to_the_left_and_right_parity_k_left_parity_k_right() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    harness.key_down_modifiers(egui::Modifiers::SHIFT, egui::Key::ArrowRight);
    harness.key_up(egui::Key::ArrowRight);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::MovePanelFocus {
            panel: 0,
            delta: 1,
            shift: true,
        })
    );
    assert_eq!(
        harness.state().panels[0].selection.focused_row.as_deref(),
        Some("beta.txt")
    );
    assert!(
        harness.state().panels[0]
            .selection
            .selected
            .contains("beta.txt")
    );
    harness.key_down_modifiers(egui::Modifiers::SHIFT, egui::Key::ArrowLeft);
    harness.key_up(egui::Key::ArrowLeft);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::MovePanelFocus {
            panel: 0,
            delta: -1,
            shift: true,
        })
    );
    assert_eq!(
        harness.state().panels[0].selection.focused_row.as_deref(),
        Some("alpha.txt")
    );
}

#[test]
fn alt_arrows_point_the_other_panel_at_the_focused_folder_parity_k_left_parity_k_right() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "sub".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    harness.key_down_modifiers(egui::Modifiers::ALT, egui::Key::ArrowRight);
    harness.key_up(egui::Key::ArrowRight);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::NavigateOtherPanel {
            panel: 1,
            path: fake_path(&["root", "sub"]),
        })
    );
    wait_for(&mut harness, |app| {
        app.panels[1].path == fake_path(&["root", "sub"])
    });
    assert_eq!(harness.state().focused_panel, 0);
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "sub".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    harness.key_down_modifiers(egui::Modifiers::ALT, egui::Key::ArrowLeft);
    harness.key_up(egui::Key::ArrowLeft);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::NavigateOtherPanel {
            panel: 1,
            path: fake_path(&["root", "sub"]),
        })
    );
}

#[test]
fn page_down_moves_the_focus_to_the_last_row_parity_k_next() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    press_key(&mut harness, egui::Key::PageDown);
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::MovePanelFocus {
            panel: 0,
            delta: 10,
            shift: false,
        })
    );
    assert_eq!(
        harness.state().panels[0].selection.focused_row.as_deref(),
        Some("middle.txt")
    );
}

#[test]
fn unbound_divide_keys_dispatch_nothing_parity_k_divide() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    for key in [egui::Key::Slash, egui::Key::Backslash] {
        press_key(&mut harness, key);
    }
    assert!(
        harness.state().last_command().is_none(),
        "VK_DIVIDE and VK_OEM_5 are commented out upstream and must stay unbound"
    );
}

#[test]
fn open_root_folder_and_up_one_level_navigate_the_focused_panel_parity_m_open_root_folder() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    wait_for(&mut harness, |app| app.panels[0].list_rx.is_none());
    open_top_menu(&mut harness, "View");
    click_menu_entry(&mut harness, "Open Root Folder");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::NavigatePanel {
            panel: 0,
            path: "/".to_owned()
        })
    );
    wait_for(&mut harness, |app| app.panels[0].list_rx.is_none());
    harness.state_mut().dispatch(Command::NavigatePanel {
        panel: 0,
        path: fake_path(&["root"]),
    });
    wait_for(&mut harness, |app| {
        app.panels[0].path == fake_path(&["root"])
    });
    open_top_menu(&mut harness, "View");
    click_menu_entry(&mut harness, "Up One Level");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::NavigatePanel {
            panel: 0,
            path: "/fake".to_owned()
        })
    );
}

#[test]
fn tools_options_entry_opens_the_upstream_options_window_parity_m_options_parity_s_options() {
    let mut harness = cjk_harness(panel_app());
    harness.run();
    open_top_menu(&mut harness, "Tools");
    click_menu_entry(&mut harness, "Options...");
    harness.run();
    assert_eq!(harness.state().last_command(), Some(&Command::OpenOptions));
    let root = harness.root();
    let options = root.get_by_label("Options");
    options.get_by_label("Folders");
    options.get_by_label("Settings");
    options.get_by_label("Language");
    options.get_by_label("Close").click();
    harness.run();
    assert_eq!(harness.state().last_command(), Some(&Command::CloseOptions));
    assert!(!harness.state().options.open);
}

#[test]
fn options_folders_page_switches_pages_and_persists_the_working_folder_parity_d_folderspage_render()
{
    let requests = Arc::new(Mutex::new(Vec::new()));
    let recorded = requests.clone();
    let mut app = panel_app();
    app.mount = Arc::new(move |request| {
        recorded.lock().unwrap().push(request.temp_base.clone());
        Ok(sevenz_fm::MountOutcome {
            source: request.source,
            entries: Vec::new(),
            temp_dir: None,
        })
    });
    app.dialogs = Arc::new(|kind| match kind {
        DialogKind::OptionsWorkFolder => Some(vec![PathBuf::from("/tmp/fm-work")]),
        _ => None,
    });
    let mut harness = cjk_harness(app);
    harness.run();
    harness.state_mut().dispatch(Command::OpenOptions);
    harness.run();
    harness
        .root()
        .get_by_label("Options")
        .get_by_label("Folders")
        .click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SelectOptionsPage {
            page: OptionsPage::Folders
        })
    );
    let root = harness.root();
    root.get_by_label("Working folder");
    root.get_by_label("System temp folder");
    root.get_by_label("Current");
    root.get_by_label("Specified:");
    root.get_by_label("...");
    root.get_by_label("Current").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetWorkFolderMode {
            mode: WorkFolderMode::Current
        })
    );
    assert_eq!(harness.state().work_folder.mode, WorkFolderMode::Current);
    harness.root().get_by_label("...").click();
    wait_for(&mut harness, |app| app.work_folder.path == "/tmp/fm-work");
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetWorkFolderPath {
            path: "/tmp/fm-work".to_owned()
        })
    );
    assert_eq!(harness.state().work_folder.mode, WorkFolderMode::Specified);
    harness.root().get_by_label("Close").click();
    harness.run();
    assert!(!harness.state().options.open);
    harness.state_mut().dispatch(Command::OpenOptions);
    harness.run();
    assert_eq!(harness.state().work_folder.path, "/tmp/fm-work");
    assert_eq!(harness.state().work_folder.mode, WorkFolderMode::Specified);
    harness.state_mut().panels[0].entries = vec![FsEntry {
        name: "sample.7z".to_owned(),
        is_dir: false,
        size: Some(1),
        modified: None,
        created: None,
        folders: None,
        files: None,
        archive: None,
    }];
    harness.state_mut().dispatch(Command::OpenPanelEntry {
        panel: 0,
        name: "sample.7z".to_owned(),
    });
    wait_for(&mut harness, |_| !requests.lock().unwrap().is_empty());
    assert_eq!(
        requests.lock().unwrap().last().cloned(),
        Some(Some("/tmp/fm-work".to_owned()))
    );
}

#[test]
fn options_folders_page_offers_the_session_temp_folder_setting_parity_m_temp_dir() {
    let mut harness = cjk_harness(panel_app());
    harness.run();
    harness.state_mut().dispatch(Command::OpenOptions);
    harness.run();
    let root = harness.root();
    root.get_by_label("Working folder");
    root.get_by_label("System temp folder");
    root.get_by_label("Current");
    root.get_by_label("Specified:");
    harness.root().get_by_label("System temp folder").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetWorkFolderMode {
            mode: WorkFolderMode::SystemTemp
        })
    );
    assert_eq!(harness.state().work_folder.mode, WorkFolderMode::SystemTemp);
}

#[test]
fn options_settings_page_time_levels_change_panel_timestamps_parity_m_view_time_parity_m_view_time_popup()
 {
    const NOW: u64 = 1_767_000_000;
    let mut app = default_panel_app();
    app.clock = Arc::new(|| NOW);
    let mut harness = cjk_harness(app);
    harness.run();
    wait_panel_ready(&mut harness, 0);
    harness.state_mut().panels[0].entries = vec![FsEntry {
        name: "alpha.txt".to_owned(),
        is_dir: false,
        size: Some(1),
        modified: Some(NOW),
        created: None,
        folders: None,
        files: None,
        archive: None,
    }];
    harness.run();
    let day = format_time(NOW, TimeDisplay::Day);
    let minute = format_time(NOW, TimeDisplay::Minute);
    let second = format_time(NOW, TimeDisplay::Second);
    harness.root().get_by_label(&minute);
    assert!(
        harness.root().query_by_label(&second).is_none(),
        "the panel defaults to upstream's minute precision"
    );
    harness.state_mut().dispatch(Command::OpenOptions);
    harness.run();
    harness.root().get_by_label("Settings").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SelectOptionsPage {
            page: OptionsPage::Settings
        })
    );
    let root = harness.root();
    root.get_by_label("Time");
    root.get_by_label(&day);
    assert!(
        root.query_all_by_label(&minute).count() >= 2,
        "the MIN radio and the panel cell must both show the minute caption"
    );
    root.get_by_label(&second);
    root.query_all_by_label(&day)
        .last()
        .expect("day radio")
        .click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetTimeDisplay {
            level: TimeDisplay::Day
        })
    );
    assert_eq!(harness.state().view_options.time_display, TimeDisplay::Day);
    harness.root().get_by_label("Close").click();
    harness.run();
    harness.root().get_by_label(&day);
    assert!(harness.root().query_by_label(&second).is_none());
}

#[test]
fn options_settings_page_toggles_view_options_and_changes_the_panel_parity_d_settingspage_dispatch()
{
    let mut harness = cjk_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    assert!(!harness.state().view_options.show_dots);
    assert!(
        !harness.state().view_options.show_grid,
        "grid lines are off by default like upstream's ShowGrid=false"
    );
    assert!(
        harness.root().query_by_label("..").is_none(),
        "the parent row is hidden by default"
    );
    harness.state_mut().dispatch(Command::OpenOptions);
    harness.run();
    harness.root().get_by_label("Settings").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SelectOptionsPage {
            page: OptionsPage::Settings
        })
    );
    let root = harness.root();
    root.get_by_label("Show \"..\" item");
    root.get_by_label("Show grid lines");
    root.get_by_label("Single-click to open an item");
    root.get_by_label("Show \"..\" item").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetViewOption {
            option: ViewOption::ShowDots,
            enabled: true
        })
    );
    assert!(harness.state().view_options.show_dots);
    harness.root().get_by_label("Show grid lines").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetViewOption {
            option: ViewOption::ShowGrid,
            enabled: true
        })
    );
    assert!(harness.state().view_options.show_grid);
    harness
        .root()
        .get_by_label("Single-click to open an item")
        .click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetViewOption {
            option: ViewOption::SingleClick,
            enabled: true
        })
    );
    assert!(harness.state().view_options.single_click);
    harness.root().get_by_label("Close").click();
    harness.run();
    assert_eq!(harness.state().last_command(), Some(&Command::CloseOptions));
    harness.run();
    assert_eq!(
        harness.root().query_all_by_label("..").count(),
        2,
        "each panel shows the parent row when the Show .. option is on"
    );
    harness.root().get_by_label("sub").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::NavigatePanel {
            panel: 0,
            path: fake_path(&["root", "sub"])
        })
    );
    harness.state_mut().dispatch(Command::OpenOptions);
    harness.run();
    assert!(harness.state().view_options.show_dots);
    assert!(harness.state().view_options.show_grid);
    assert!(harness.state().view_options.single_click);
    harness.root().get_by_label("Show \"..\" item").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetViewOption {
            option: ViewOption::ShowDots,
            enabled: false
        })
    );
    assert!(!harness.state().view_options.show_dots);
    harness.root().get_by_label("Close").click();
    harness.run();
    assert!(
        harness.root().query_by_label("..").is_none(),
        "the parent row must follow the Show .. option"
    );
}

#[test]
fn root_folder_does_not_render_a_parent_row_when_show_dots_is_on() {
    let mut app = App::new(None);
    app.fs_lister = fs_map();
    app.panels[0].path = "/".to_owned();
    app.panels[0].address_input = "/".to_owned();
    app.panels[1].path = fake_path(&["other"]);
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    show_dots_on(&mut harness);
    assert!(harness.state().view_options.show_dots);
    harness.root().get_by_label("fake");
    assert!(
        harness.root().query_by_label("..").is_none(),
        "upstream suppresses the parent row at the root folder"
    );
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "fake".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    press_key(&mut harness, egui::Key::ArrowUp);
    assert_eq!(
        harness.state().panels[0].selection.focused_row.as_deref(),
        Some("fake"),
        "the suppressed root parent row must not take keyboard focus"
    );
}

#[test]
fn dotfiles_and_dotdirectories_are_hidden_by_default() {
    let mut harness = state_harness(hidden_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    tree_on(&mut harness);
    wait_for(&mut harness, |app| {
        app.panels[0].tree.loaded.contains_key("/fake")
    });
    assert!(!harness.state().view_options.show_hidden);
    let root = harness.root();
    root.get_by_label("alpha.txt");
    assert!(root.query_by_label(".secret").is_none());
    assert!(root.query_by_label(".config").is_none());
    assert!(
        root.query_by_label(&format!("tree {}", fake_path(&[".hidden_dir"])))
            .is_none()
    );
    assert!(
        harness.state().panels[0]
            .entries
            .iter()
            .any(|entry| entry.name == ".secret"),
        "the listing keeps hidden entries so a toggle can reveal them"
    );
}

#[test]
fn ctrl_h_reveals_and_hides_dot_entries() {
    let mut harness = state_harness(hidden_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    tree_on(&mut harness);
    harness.key_press_modifiers(egui::Modifiers::CTRL, egui::Key::H);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetViewOption {
            option: ViewOption::ShowHidden,
            enabled: true
        })
    );
    assert!(harness.state().view_options.show_hidden);
    harness.root().get_by_label(".secret");
    harness.root().get_by_label(".config");
    assert!(
        harness
            .root()
            .query_all_by_label(&format!("tree {}", fake_path(&[".hidden_dir"])))
            .count()
            > 0
    );
    harness.key_press_modifiers(egui::Modifiers::CTRL, egui::Key::H);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetViewOption {
            option: ViewOption::ShowHidden,
            enabled: false
        })
    );
    assert!(!harness.state().view_options.show_hidden);
    assert!(harness.root().query_by_label(".secret").is_none());
}

#[test]
fn view_menu_show_hidden_files_reveals_dot_entries() {
    let mut harness = state_harness(hidden_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.root().get_by_label("View").click();
    harness.run();
    harness.root().get_by_label("Show hidden files").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetViewOption {
            option: ViewOption::ShowHidden,
            enabled: true
        })
    );
    assert!(harness.state().view_options.show_hidden);
    harness.root().get_by_label(".secret");
    harness.root().get_by_label(".config");
}

#[test]
fn hidden_toggle_never_filters_members_inside_a_mounted_archive() {
    let mut harness = state_harness(hidden_archive_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    enter_dir(&mut harness, "arc.7z");
    wait_for_mount(&mut harness, &fake_path(&["root", "arc.7z"]));
    assert!(!harness.state().view_options.show_hidden);
    let root = harness.root();
    root.get_by_label("hello.txt");
    root.get_by_label(".member.txt");
    root.get_by_label(".hdir");
    assert!(root.query_by_label(".secret").is_none());
    harness.key_press_modifiers(egui::Modifiers::CTRL, egui::Key::H);
    harness.run();
    assert!(harness.state().view_options.show_hidden);
    let root = harness.root();
    root.get_by_label("hello.txt");
    root.get_by_label(".member.txt");
    root.get_by_label(".hdir");
    assert!(root.query_by_label(".secret").is_none());
}

#[test]
fn options_language_page_switches_the_session_locale_parity_d_langpage_dispatch() {
    let mut harness = cjk_harness(panel_app());
    harness.run();
    harness.state_mut().dispatch(Command::OpenOptions);
    harness.run();
    harness.root().get_by_label("Language").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SelectOptionsPage {
            page: OptionsPage::Language
        })
    );
    harness.root().get_by_label("Language:");
    harness.root().get_by_label("Português (Brasil)").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetLocale {
            locale: Locale::PtBr
        })
    );
    assert_eq!(harness.state().locale(), Locale::PtBr);
    harness
        .root()
        .query_all_by_label("Pastas")
        .last()
        .expect("the options folder page must follow the selected language");
    harness.root().get_by_label("Idioma:");
    harness.root().get_by_label("Idioma").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SelectOptionsPage {
            page: OptionsPage::Language
        })
    );
}

#[test]
fn options_dialog_renders_the_upstream_tab_set_and_new_pages_parity_d_menupage() {
    let mut harness = state_harness(panel_app());
    harness.run();
    harness.state_mut().dispatch(Command::OpenOptions);
    harness.run();
    {
        let window = harness.root().get_by_label("Options");
        for caption in ["7-Zip", "Folders", "Editor", "Settings", "Language", "Help"] {
            window.get_by_label(caption);
        }
    }
    harness.root().get_by_label("7-Zip").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SelectOptionsPage {
            page: OptionsPage::SevenZip
        })
    );
    harness
        .root()
        .get_by_label("Eliminate duplication of root folder");
    harness.root().get_by_label("Editor").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SelectOptionsPage {
            page: OptionsPage::Editor
        })
    );
    for caption in ["View:", "Editor:", "Diff:"] {
        harness.root().get_by_label(caption);
    }
}

#[test]
fn options_editor_paths_browse_and_persist_parity_d_editpage() {
    let mut harness = state_harness(panel_app());
    harness.run();
    harness.state_mut().dispatch(Command::OpenOptions);
    harness.run();
    harness.root().get_by_label("Editor").click();
    harness.run();
    assert_eq!(
        harness.root().query_all_by_label("...").count(),
        3,
        "one browse button per editor setting"
    );
    harness
        .root()
        .query_all_by_label("...")
        .next()
        .expect("viewer browse")
        .click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestDialog {
            kind: DialogKind::EditorViewer
        })
    );
    harness.state_mut().dispatch(Command::SetEditorViewer {
        path: "/usr/bin/less".to_owned(),
    });
    harness.state_mut().dispatch(Command::SetEditorEditor {
        path: "/usr/bin/vi".to_owned(),
    });
    harness.state_mut().dispatch(Command::SetEditorDiff {
        path: "/usr/bin/diff".to_owned(),
    });
    harness.run();
    assert_eq!(harness.state().options.editor.viewer, "/usr/bin/less");
    assert_eq!(harness.state().options.editor.editor, "/usr/bin/vi");
    assert_eq!(harness.state().options.editor.diff, "/usr/bin/diff");
}

#[test]
fn options_sevenzip_page_changes_the_extract_dialog_default() {
    let mut harness = state_harness(panel_app());
    harness.run();
    harness.state_mut().dispatch(Command::OpenOptions);
    harness.run();
    harness.root().get_by_label("7-Zip").click();
    harness.run();
    harness
        .root()
        .get_by_label("Eliminate duplication of root folder")
        .click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetEliminateDup { enabled: false })
    );
    assert!(!harness.state().options.eliminate_dup);
    harness.state_mut().dispatch(Command::CloseOptions);
    harness.state_mut().fs_lister = hidden_fs_map();
    harness.state_mut().dispatch(Command::RefreshPanels);
    wait_for(&mut harness, |app| {
        app.panels[0]
            .entries
            .iter()
            .any(|entry| entry.name == "arc.7z")
    });
    harness.root().get_by_label("arc.7z").click();
    harness.run();
    harness
        .state_mut()
        .dispatch(Command::RequestExtractFromPanel { panel: 0 });
    harness.run();
    assert!(!harness.state().extract.eliminate_dup);
}

#[test]
fn f3_f4_and_edit_diff_launch_the_configured_external_tools_parity_m_diff() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let recorded = calls.clone();
    let mut app = default_panel_app();
    app.options.editor.viewer = "/bin/view".to_owned();
    app.options.editor.editor = "/bin/edit".to_owned();
    app.options.editor.diff = "/bin/compare".to_owned();
    app.external_tool = Arc::new(move |program, paths| {
        recorded.lock().unwrap().push((program, paths));
        Ok(())
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.root().get_by_label("alpha.txt").click();
    harness.run();
    for (key, kind) in [
        (egui::Key::F3, ExternalTool::Viewer),
        (egui::Key::F4, ExternalTool::Editor),
    ] {
        harness.key_down(key);
        harness.key_up(key);
        harness.run();
        assert_eq!(
            harness.state().last_command(),
            Some(&Command::LaunchTool { kind, panel: 0 })
        );
    }
    open_top_menu(&mut harness, "Edit");
    click_menu_entry(&mut harness, "Diff");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::LaunchTool {
            kind: ExternalTool::Diff,
            panel: 0
        })
    );
    let calls = calls.lock().unwrap();
    assert_eq!(calls.len(), 3);
    assert_eq!(calls[0].0, "/bin/view");
    assert_eq!(calls[1].0, "/bin/edit");
    assert_eq!(calls[2].0, "/bin/compare");
    assert!(calls[0].1.contains(&fake_path(&["root", "alpha.txt"])));
}

#[test]
fn open_outside_and_open_inside_accelerators_stay_bound() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let recorded = calls.clone();
    let mut app = default_panel_app();
    app.external_tool = Arc::new(move |program, paths| {
        recorded.lock().unwrap().push((program, paths));
        Ok(())
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.root().get_by_label("alpha.txt").click();
    harness.run();

    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Enter);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::LaunchTool {
            kind: ExternalTool::OpenOutside,
            panel: 0,
        })
    );
    let calls = calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, sevenz_fm_core::open_outside_program());
    assert!(calls[0].1.contains(&fake_path(&["root", "alpha.txt"])));

    let mut harness = state_harness(archive_panel_app());
    harness.run();
    wait_for(&mut harness, |app| {
        app.panels[0]
            .entries
            .iter()
            .any(|entry| entry.name == "arc.7z")
    });
    harness.root().get_by_label("arc.7z").click();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::CTRL, egui::Key::PageDown);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenPanelEntry {
            panel: 0,
            name: "arc.7z".to_owned(),
        })
    );
}

#[test]
fn messages_dialog_lists_real_operation_errors_and_closes_parity_d_messagesdialog_render() {
    let mut app = app();
    app.op_runner =
        Arc::new(|_op, _control| Err(io::Error::other("7zz exited with 2: cannot open")));
    let mut harness = cjk_harness(app);
    harness.run();
    start_extract(&mut harness);
    wait_for(&mut harness, |app| app.error.is_some());
    assert_eq!(
        harness.state().error.as_deref(),
        Some("7zz exited with 2: cannot open")
    );
    harness.run();
    assert!(
        harness
            .state()
            .messages
            .contains(&"7zz exited with 2: cannot open".to_owned())
    );
    open_top_menu(&mut harness, "Tools");
    click_menu_entry(&mut harness, "Diagnostic messages");
    harness.run();
    assert_eq!(harness.state().last_command(), Some(&Command::ShowMessages));
    let root = harness.root();
    root.get_by_label("7-Zip: Diagnostic messages");
    root.get_by_label("Message");
    root.get_by_label("7zz exited with 2: cannot open");
    root.get_by_label("Close").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::CloseMessages)
    );
    assert!(!harness.state().messages_open);
}

fn open_toolbars_submenu(harness: &mut Harness<'static, App>) {
    open_top_menu(harness, "View");
    harness.root().get_by_label("Toolbars").click();
    harness.run();
    harness.run();
}

#[test]
fn view_large_icons_switches_the_panel_to_large_icon_rows_parity_m_view_large_icons() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    open_top_menu(&mut harness, "View");
    click_menu_entry(&mut harness, "Large Icons");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetViewMode {
            panel: 0,
            mode: ViewMode::LargeIcons
        })
    );
    assert_eq!(harness.state().panels[0].view_mode, ViewMode::LargeIcons);
    let rect = harness.root().get_by_label("alpha.txt").rect();
    assert!(
        (70.0..=90.0).contains(&rect.width()) && (70.0..=90.0).contains(&rect.height()),
        "large icon rows must use the upstream large-icon metric, got {rect:?}"
    );
    assert!(harness.root().query_by_label("Size").is_none());
}

#[test]
fn view_small_icons_switches_to_smaller_icon_rows_than_large_icons_parity_m_view_small_icons() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SetViewMode {
        panel: 0,
        mode: ViewMode::LargeIcons,
    });
    harness.run();
    let large = harness.root().get_by_label("alpha.txt").rect();
    open_top_menu(&mut harness, "View");
    click_menu_entry(&mut harness, "Small Icons");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetViewMode {
            panel: 0,
            mode: ViewMode::SmallIcons
        })
    );
    assert_eq!(harness.state().panels[0].view_mode, ViewMode::SmallIcons);
    let small = harness.root().get_by_label("alpha.txt").rect();
    assert!(
        (40.0..=54.0).contains(&small.height()),
        "small icon rows must use a smaller metric, got {small:?}"
    );
    assert!(
        large.height() > small.height() + 20.0,
        "large icons must be visibly larger: {large:?} vs {small:?}"
    );
}

#[test]
fn view_type_sort_dispatches_the_core_type_key_parity_m_view_arange_by_type() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    open_top_menu(&mut harness, "View");
    click_menu_entry(&mut harness, "Type");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SortPanel {
            panel: 0,
            key: SortKey::Type
        })
    );
    assert_eq!(harness.state().panels[0].sort.key, SortKey::Type);
}

#[test]
fn view_unsorted_dispatches_the_core_unsorted_key_parity_m_view_arange_no_sort() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    open_top_menu(&mut harness, "View");
    click_menu_entry(&mut harness, "Unsorted");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SortPanel {
            panel: 0,
            key: SortKey::Unsorted
        })
    );
    assert_eq!(harness.state().panels[0].sort.key, SortKey::Unsorted);
}

#[test]
fn view_toolbars_submenu_offers_every_upstream_toggle_parity_m_view_toolbars() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    open_toolbars_submenu(&mut harness);
    for label in [
        "Archive Toolbar",
        "Standard Toolbar",
        "Large Buttons",
        "Show Buttons Text",
    ] {
        harness.root().get_by_label(label);
    }
}

#[test]
fn view_archive_toolbar_toggle_hides_and_restores_only_the_archive_group_parity_m_view_archive_toolbar()
 {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    open_toolbars_submenu(&mut harness);
    click_menu_entry(&mut harness, "Archive Toolbar");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetViewOption {
            option: ViewOption::ShowArchiveToolbar,
            enabled: false,
        })
    );
    assert!(!harness.state().view_options.show_archive_toolbar);
    assert!(harness.root().query_by_label("Extract").is_none());
    harness.root().get_by_label("Copy");
    open_toolbars_submenu(&mut harness);
    click_menu_entry(&mut harness, "Archive Toolbar");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetViewOption {
            option: ViewOption::ShowArchiveToolbar,
            enabled: true,
        })
    );
    harness.root().get_by_label("Extract");
}

#[test]
fn view_standard_toolbar_toggle_hides_and_restores_only_the_standard_group_parity_m_view_standard_toolbar()
 {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    open_toolbars_submenu(&mut harness);
    click_menu_entry(&mut harness, "Standard Toolbar");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetViewOption {
            option: ViewOption::ShowStandardToolbar,
            enabled: false,
        })
    );
    assert!(!harness.state().view_options.show_standard_toolbar);
    assert!(harness.root().query_by_label("Copy").is_none());
    harness.root().get_by_label("Extract");
    open_toolbars_submenu(&mut harness);
    click_menu_entry(&mut harness, "Standard Toolbar");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetViewOption {
            option: ViewOption::ShowStandardToolbar,
            enabled: true,
        })
    );
    harness.root().get_by_label("Copy");
}

#[test]
fn view_large_buttons_toggle_changes_the_toolbar_button_rect_parity_m_view_toolbars_large_buttons()
{
    let mut harness = state_harness(default_panel_app());
    harness.run();
    let small = harness.root().get_by_label("Extract").rect();
    open_toolbars_submenu(&mut harness);
    click_menu_entry(&mut harness, "Large Buttons");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetViewOption {
            option: ViewOption::LargeButtons,
            enabled: true,
        })
    );
    assert!(harness.state().view_options.large_buttons);
    let large = harness.root().get_by_label("Extract").rect();
    assert!(
        large.height() > small.height() + 8.0,
        "large buttons must change the toolbar metric numerically: {small:?} -> {large:?}"
    );
    assert!(large.width() > small.width());
}

#[test]
fn view_show_buttons_text_toggle_narrows_but_keeps_the_button_labels_parity_m_view_toolbars_show_buttons_text()
 {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    let with_text = harness.root().get_by_label("Extract").rect();
    open_toolbars_submenu(&mut harness);
    click_menu_entry(&mut harness, "Show Buttons Text");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetViewOption {
            option: ViewOption::ShowButtonsText,
            enabled: false,
        })
    );
    assert!(!harness.state().view_options.show_buttons_text);
    let without_text = harness.root().get_by_label("Extract").rect();
    assert!(
        with_text.width() > without_text.width() + 15.0,
        "hiding button text must narrow the toolbar buttons: {with_text:?} -> {without_text:?}"
    );
    assert_eq!(harness.state().icons_rendered.len(), 7);
}

#[test]
fn right_clicking_a_column_header_hides_and_restores_columns_parity_ctx_columns() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    let before = harness.root().query_all_by_label("Size").count();
    let header_rect = harness.root().get_by_label("Size").rect();
    harness.root().get_by_label("Name").click_secondary();
    harness.run();
    assert!(
        harness.root().query_all_by_label("Size").count() > before,
        "the column popup must offer every column"
    );
    assert!(
        harness
            .root()
            .query_all_by_label("Name")
            .last()
            .unwrap()
            .accesskit_node()
            .is_disabled(),
        "upstream grays out the first column"
    );
    harness
        .root()
        .query_all_by_label("Size")
        .find(|node| node.rect() != header_rect)
        .expect("the column popup must offer Size")
        .click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::ToggleColumn {
            panel: 0,
            column: Column::Size
        })
    );
    assert!(!harness.state().panels[0].columns.visible(Column::Size));
    assert!(harness.root().query_by_label("Size").is_none());
    assert!(harness.root().query_by_label("100").is_none());

    harness.root().get_by_label("Name").click_secondary();
    harness.run();
    click_context_entry(&mut harness, "Size");
    harness.run();
    assert!(harness.state().panels[0].columns.visible(Column::Size));
    harness.root().get_by_label("Size");
    harness.root().get_by_label("100");
}

#[test]
fn details_view_renders_all_seven_upstream_column_headers() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    wait_panel_ready(&mut harness, 0);
    for caption in [
        "Name", "Size", "Modified", "Created", "Comment", "Folders", "Files",
    ] {
        harness.root().get_by_label(caption);
    }
}

#[test]
fn column_popup_offers_and_toggles_the_added_columns() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    wait_panel_ready(&mut harness, 0);
    harness.root().get_by_label("Name").click_secondary();
    harness.run();
    for caption in ["Created", "Comment", "Folders", "Files"] {
        assert!(
            harness.root().query_all_by_label(caption).count() > 1,
            "the column popup must offer {caption}"
        );
    }
    harness
        .root()
        .query_all_by_label("Folders")
        .find(|node| node.accesskit_node().toggled().is_some())
        .expect("the column popup must offer Folders")
        .click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::ToggleColumn {
            panel: 0,
            column: Column::Folders
        })
    );
    assert!(!harness.state().panels[0].columns.visible(Column::Folders));
    assert!(harness.root().query_by_label("Folders").is_none());
    harness.root().get_by_label("Name").click_secondary();
    harness.run();
    harness
        .root()
        .query_all_by_label("Folders")
        .find(|node| node.accesskit_node().toggled().is_some())
        .expect("the column popup must offer Folders")
        .click();
    harness.run();
    assert!(harness.state().panels[0].columns.visible(Column::Folders));
    harness.root().get_by_label("Folders");
}

#[test]
fn real_folder_rows_render_created_and_child_counts_from_metadata() {
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    let root = std::env::temp_dir().join(format!(
        "sevenz-fm-columns-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    let child = root.join("child");
    std::fs::create_dir_all(child.join("nested")).expect("create child folder");
    std::fs::write(child.join("one.txt"), b"1").expect("create file");
    std::fs::write(child.join("two.txt"), b"22").expect("create file");
    std::fs::File::open(&child)
        .expect("open child folder")
        .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000))
        .expect("set child modification time");
    let _cleanup = Cleanup(root.clone());
    let expected_created = std::fs::metadata(&child)
        .expect("child metadata")
        .created()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs());

    let mut app = App::new(None);
    app.panels[0].path = root.display().to_string();
    app.panels[0].address_input = root.display().to_string();
    let mut harness = state_harness(app);
    wait_panel_ready(&mut harness, 0);
    let row = harness.state().panels[0]
        .entries
        .iter()
        .find(|entry| entry.name == "child")
        .expect("real folder row")
        .clone();
    assert_eq!(row.created, expected_created);
    assert_eq!(row.folders, Some(1));
    assert_eq!(row.files, Some(2));
    harness.run();
    if let Some(created) = expected_created {
        harness
            .root()
            .get_by_label(&format_time(created, TimeDisplay::Minute));
    }
    harness.root().get_by_label("1");
    harness.root().get_by_label("2");
}

#[test]
fn archive_rows_have_no_created_value_and_count_only_real_children() {
    let mut app = archive_panel_app();
    app.panel_count = 1;
    let mut harness = state_harness(app);
    harness.run();
    wait_panel_ready(&mut harness, 0);
    harness.state_mut().dispatch(Command::OpenPanelEntry {
        panel: 0,
        name: "arc.7z".to_owned(),
    });
    wait_for(&mut harness, |app| {
        !app.panels[0].archives.is_empty() && !app.panels[0].entries.is_empty()
    });
    let entries = harness.state().panels[0].entries.clone();
    assert!(entries.iter().all(|entry| entry.created.is_none()));
    let folder = entries
        .iter()
        .find(|entry| entry.name == "dir")
        .expect("folder row");
    assert_eq!((folder.folders, folder.files), (Some(0), Some(1)));
    let file = entries
        .iter()
        .find(|entry| entry.name == "hello.txt")
        .expect("file row");
    assert_eq!((file.folders, file.files), (None, None));
    harness.run();
    for caption in [
        "Packed Size",
        "Attributes",
        "CRC",
        "Encrypted",
        "Method",
        "Block",
    ] {
        assert!(
            harness.root().query_all_by_label(caption).count() > 0,
            "the archive view must show the {caption} column"
        );
    }
    assert!(harness.root().query_by_label("Created").is_none());
    assert!(harness.root().query_by_label("Comment").is_none());
}

fn engine_recorder() -> (App, Arc<Mutex<Vec<Op>>>, mpsc::Sender<()>) {
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let seen = Arc::new(Mutex::new(Vec::<Op>::new()));
    let recorded = seen.clone();
    let mut app = app();
    app.op_runner = Arc::new(move |op, control| {
        recorded.lock().unwrap().push(op.clone());
        control.emit_line("working".to_owned());
        let _ = gate.lock().unwrap().recv();
        Ok(OpOutcome::Completed)
    });
    (app, seen, release)
}

fn open_crc_submenu(harness: &mut Harness<'static, App>) {
    open_top_menu(harness, "File");
    harness
        .root()
        .query_all_by_label("CRC")
        .next()
        .expect("the File menu must offer CRC")
        .click();
    harness.run();
    harness.run();
}

#[test]
fn tools_benchmark_opens_the_options_dialog_and_dispatches_the_core_runner_parity_m_benchmark_parity_cli_b()
 {
    let (app, seen, release) = engine_recorder();
    let mut harness = cjk_harness(app);
    harness.run();
    open_top_menu(&mut harness, "Tools");
    click_menu_entry(&mut harness, "Benchmark");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenBenchmark)
    );
    assert!(harness.state().benchmark.open);
    harness.root().get_by_label("Iterations:");
    harness.root().get_by_label("Threads:");
    harness.root().get_by_label("Dictionary (MB):");
    harness.root().get_by_label("Time (ms):");
    harness.state_mut().benchmark.iterations = "1".to_owned();
    harness.state_mut().benchmark.threads = "2".to_owned();
    harness.state_mut().benchmark.dict_mb = "4".to_owned();
    harness.state_mut().benchmark.time_ms = "3".to_owned();
    harness.run();
    harness.root().get_by_label("OK").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SubmitBenchmark)
    );
    wait_for(&mut harness, |_| seen.lock().unwrap().len() == 1);
    assert_eq!(
        seen.lock().unwrap().as_slice(),
        &[Op::Benchmark(sevenz_fm_core::BenchmarkOptions {
            iterations: Some(1),
            threads: Some(2),
            dict_mb: Some(4),
            time_ms: Some(3),
        })]
    );
    let _ = release.send(());
    wait_for(&mut harness, |app| app.status.as_deref() == Some("done"));
}

#[test]
fn tools_benchmark_progress_reuses_the_shared_cancel_confirmation() {
    let cancelled = Arc::new(AtomicBool::new(false));
    let mut app = app();
    app.op_runner = cancelable(vec!["working".to_owned()], cancelled.clone());
    let mut harness = cjk_harness(app);
    harness.run();
    open_top_menu(&mut harness, "Tools");
    click_menu_entry(&mut harness, "Benchmark");
    harness.run();
    harness.root().get_by_label("OK").click();
    harness.run();
    assert_eq!(harness.state().status.as_deref(), Some("benchmarking"));
    wait_for_rendered(&mut harness, "working");
    harness
        .root()
        .get_by_label("Progress")
        .get_by_label("Cancel")
        .click();
    harness.run();
    confirm_cancel(&mut harness);
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("cancelled")
    });
    assert!(cancelled.load(Ordering::SeqCst));
    open_top_menu(&mut harness, "Tools");
    click_menu_entry(&mut harness, "Benchmark");
    harness.run();
    harness.root().get_by_label("OK").click();
    harness.run();
    assert_eq!(harness.state().status.as_deref(), Some("benchmarking"));
}

#[test]
fn file_crc_submenu_offers_every_upstream_algorithm_parity_m_crc_parity_m_crc32_parity_m_crc64_parity_m_md5_parity_m_sha1_parity_m_sha256_parity_m_sha384_parity_m_sha512_parity_m_sha3_256_parity_m_xxh64_parity_m_blake2sp_parity_m_hash_all_parity_cli_h()
 {
    let (app, seen, release) = engine_recorder();
    let mut harness = state_harness(app);
    harness.run();
    open_crc_submenu(&mut harness);
    for label in [
        "CRC-32", "CRC-64", "XXH64", "MD5", "SHA-1", "SHA-256", "SHA-384", "SHA-512", "SHA3-256",
        "BLAKE2sp", "*",
    ] {
        harness.root().get_by_label(label);
    }
    click_menu_entry(&mut harness, "SHA3-256");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestHash {
            algorithm: HashAlgorithm::Sha3_256
        })
    );
    wait_for(&mut harness, |_| seen.lock().unwrap().len() == 1);
    assert_eq!(
        seen.lock().unwrap().as_slice(),
        &[Op::Hash(sevenz_fm_core::HashOptions {
            algorithm: HashAlgorithm::Sha3_256,
            paths: vec!["sample.7z".to_owned()],
        })]
    );
    let _ = release.send(());
    wait_for(&mut harness, |app| app.status.as_deref() == Some("done"));
}

#[test]
fn crc_action_hashes_the_selected_archive_files_from_the_focused_panel_parity_cli_h() {
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let seen = Arc::new(Mutex::new(Vec::<Op>::new()));
    let recorded = seen.clone();
    let mut app = test_panel_app();
    app.op_runner = Arc::new(move |op, control| {
        recorded.lock().unwrap().push(op.clone());
        control.emit_line("working".to_owned());
        let _ = gate.lock().unwrap().recv();
        Ok(OpOutcome::Completed)
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "one.7z".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "two.7z".to_owned(),
        ctrl: true,
        shift: false,
    });
    harness.run();
    harness.state_mut().dispatch(Command::RequestHash {
        algorithm: HashAlgorithm::Crc32,
    });
    harness.run();
    wait_for(&mut harness, |_| seen.lock().unwrap().len() == 1);
    assert_eq!(
        seen.lock().unwrap().as_slice(),
        &[Op::Hash(sevenz_fm_core::HashOptions {
            algorithm: HashAlgorithm::Crc32,
            paths: vec![
                fake_path(&["root", "one.7z"]),
                fake_path(&["root", "two.7z"])
            ],
        })]
    );
    let _ = release.send(());
    wait_for(&mut harness, |app| app.status.as_deref() == Some("done"));
}

#[test]
fn crc_action_refuses_entries_inside_a_mounted_archive_parity_cli_h() {
    let mut app = archive_panel_app();
    app.op_runner = Arc::new(|_op, _control| panic!("no hash may start"));
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    enter_dir(&mut harness, "arc.7z");
    wait_for_mount(&mut harness, &fake_path(&["root", "arc.7z"]));
    harness.state_mut().dispatch(Command::RequestHash {
        algorithm: HashAlgorithm::Crc32,
    });
    harness.run();
    harness
        .root()
        .get_by_label_contains("hashing entries inside an archive is not supported");
    assert!(harness.state().status.is_none());
}

#[test]
fn checksum_window_shows_upstream_captions_and_the_digest_parity_s_checksum_calculating_parity_s_checksum_crc_data_parity_s_checksum_information()
 {
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let mut app = app();
    app.op_runner = Arc::new(move |_op, control| {
        control.emit_line("hashing sample.7z".to_owned());
        let _ = gate.lock().unwrap().recv();
        control.emit_result(vec!["1234ABCD for data: sample.7z".to_owned()]);
        Ok(OpOutcome::Completed)
    });
    let mut harness = state_harness(app);
    harness.run();
    open_crc_submenu(&mut harness);
    click_menu_entry(&mut harness, "CRC-32");
    harness.run();
    harness
        .root()
        .get_by_label("Checksum calculating...")
        .get_by_label("Cancel");
    let _ = release.send(());
    wait_for(&mut harness, |app| app.engine_output.open);
    let window = harness.root().get_by_label("Checksum information");
    window.get_by_label("CRC checksum for data:");
    window.get_by_label("1234ABCD for data: sample.7z");
    window.get_by_label("Close").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::CloseEngineOutput)
    );
    assert!(!harness.state().engine_output.open);
}

#[test]
fn hash_operation_reuses_the_progress_cancel_and_slot_parity_s_progress_ask_cancel() {
    let cancelled = Arc::new(AtomicBool::new(false));
    let mut app = app();
    app.op_runner = cancelable(vec!["working".to_owned()], cancelled.clone());
    let mut harness = state_harness(app);
    harness.run();
    open_crc_submenu(&mut harness);
    click_menu_entry(&mut harness, "CRC-32");
    harness.run();
    wait_for_rendered(&mut harness, "working");
    harness
        .root()
        .get_by_label("Checksum calculating...")
        .get_by_label("Cancel")
        .click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestCancel)
    );
    confirm_cancel(&mut harness);
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("cancelled")
    });
    assert!(cancelled.load(Ordering::SeqCst));
    open_crc_submenu(&mut harness);
    click_menu_entry(&mut harness, "CRC-32");
    harness.run();
    assert_eq!(harness.state().status.as_deref(), Some("hashing 1 items"));
}

#[test]
fn tools_format_info_dispatches_and_shows_the_formats_output_parity_cli_i() {
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let seen = Arc::new(Mutex::new(Vec::<Op>::new()));
    let recorded = seen.clone();
    let mut app = app();
    app.op_runner = Arc::new(move |op, control| {
        recorded.lock().unwrap().push(op.clone());
        let _ = gate.lock().unwrap().recv();
        control.emit_result(vec!["Formats:".to_owned(), "7z       7z".to_owned()]);
        Ok(OpOutcome::Completed)
    });
    let mut harness = cjk_harness(app);
    harness.run();
    open_top_menu(&mut harness, "Tools");
    click_menu_entry(&mut harness, "Show information about supported formats");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestFormatInfo)
    );
    wait_for(&mut harness, |_| seen.lock().unwrap().len() == 1);
    assert_eq!(seen.lock().unwrap().as_slice(), &[Op::FormatInfo]);
    let _ = release.send(());
    wait_for(&mut harness, |app| app.engine_output.open);
    let window = harness
        .root()
        .get_by_label("Show information about supported formats");
    window.get_by_label("Formats:");
    window.get_by_label("7z       7z");
}

#[test]
fn file_delete_from_archive_uses_selected_entries_in_a_mounted_archive_parity_cli_d() {
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let seen = Arc::new(Mutex::new(Vec::<Op>::new()));
    let recorded = seen.clone();
    let mut app = archive_panel_app();
    app.op_runner = Arc::new(move |op, control| {
        recorded.lock().unwrap().push(op.clone());
        control.emit_line("working".to_owned());
        let _ = gate.lock().unwrap().recv();
        Ok(OpOutcome::Completed)
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    enter_dir(&mut harness, "arc.7z");
    wait_for_mount(&mut harness, &fake_path(&["root", "arc.7z"]));
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "hello.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    open_top_menu(&mut harness, "File");
    click_menu_entry(&mut harness, "Delete files from archive");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestDeleteFromArchive { panel: 0 })
    );
    assert!(!harness.state().archive_edit.rename);
    assert_eq!(
        harness.state().archive_edit.archive,
        fake_path(&["root", "arc.7z"])
    );
    assert_eq!(
        harness.state().archive_edit.paths,
        vec!["hello.txt".to_owned()]
    );
    harness.root().get_by_label("Entry name:");
    harness.root().get_by_label("OK").click();
    wait_for(&mut harness, |_| seen.lock().unwrap().len() == 1);
    harness.run();
    assert_eq!(
        seen.lock().unwrap().as_slice(),
        &[Op::DeleteFromArchive {
            archive: fake_path(&["root", "arc.7z"]),
            paths: vec!["hello.txt".to_owned()],
        }]
    );
    let _ = release.send(());
    wait_for(&mut harness, |app| app.status.as_deref() == Some("done"));
}

#[test]
fn file_delete_from_archive_uses_a_selected_archive_file_parity_cli_d() {
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let seen = Arc::new(Mutex::new(Vec::<Op>::new()));
    let recorded = seen.clone();
    let mut app = test_panel_app();
    app.op_runner = Arc::new(move |op, _control| {
        recorded.lock().unwrap().push(op.clone());
        let _ = gate.lock().unwrap().recv();
        Ok(OpOutcome::Completed)
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "one.7z".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    open_top_menu(&mut harness, "File");
    click_menu_entry(&mut harness, "Delete files from archive");
    harness.run();
    assert_eq!(
        harness.state().archive_edit.archive,
        fake_path(&["root", "one.7z"])
    );
    assert!(harness.state().archive_edit.paths.is_empty());
    harness.state_mut().dispatch(Command::SetArchiveEditEntry {
        value: "-member.txt".to_owned(),
    });
    harness.run();
    harness.root().get_by_label("OK").click();
    wait_for(&mut harness, |_| seen.lock().unwrap().len() == 1);
    assert_eq!(
        seen.lock().unwrap().as_slice(),
        &[Op::DeleteFromArchive {
            archive: fake_path(&["root", "one.7z"]),
            paths: vec!["-member.txt".to_owned()],
        }]
    );
    let _ = release.send(());
    wait_for(&mut harness, |app| app.status.as_deref() == Some("done"));
}

#[test]
fn file_rename_in_archive_collects_the_new_name_and_dispatches_parity_cli_rn() {
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let seen = Arc::new(Mutex::new(Vec::<Op>::new()));
    let recorded = seen.clone();
    let mut app = archive_panel_app();
    app.op_runner = Arc::new(move |op, _control| {
        recorded.lock().unwrap().push(op.clone());
        let _ = gate.lock().unwrap().recv();
        Ok(OpOutcome::Completed)
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    enter_dir(&mut harness, "arc.7z");
    wait_for_mount(&mut harness, &fake_path(&["root", "arc.7z"]));
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "hello.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    open_top_menu(&mut harness, "File");
    click_menu_entry(&mut harness, "Rename files in archive");
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestRenameInArchive { panel: 0 })
    );
    assert!(harness.state().archive_edit.rename);
    harness.root().get_by_label("New name:");
    harness
        .state_mut()
        .dispatch(Command::SetArchiveEditNewName {
            value: "renamed.txt".to_owned(),
        });
    harness.run();
    harness.root().get_by_label("OK").click();
    wait_for(&mut harness, |_| seen.lock().unwrap().len() == 1);
    harness.run();
    assert_eq!(
        seen.lock().unwrap().as_slice(),
        &[Op::RenameInArchive {
            archive: fake_path(&["root", "arc.7z"]),
            pairs: vec![("hello.txt".to_owned(), "renamed.txt".to_owned())],
        }]
    );
    let _ = release.send(());
    wait_for(&mut harness, |app| app.status.as_deref() == Some("done"));
}

#[test]
fn archive_edit_operations_report_errors_without_a_password_prompt_parity_cli_d_parity_cli_rn() {
    let mut app = app();
    app.op_runner = Arc::new(|_op, _control| Err(io::Error::other("7zz exited with 2")));
    let mut harness = state_harness(app);
    harness.run();
    harness
        .state_mut()
        .dispatch(Command::RequestDeleteFromArchive { panel: 0 });
    harness.run();
    harness.state_mut().dispatch(Command::SetArchiveEditEntry {
        value: "hello.txt".to_owned(),
    });
    harness.run();
    harness.root().get_by_label("OK").click();
    harness.run();
    wait_for(&mut harness, |app| app.error.is_some());
    harness.root().get_by_label_contains("7zz exited with 2");
    assert!(!harness.state().password_prompt.open);
    assert!(!harness.state().overwrite_prompt.open);
    assert!(harness.state().status.is_none());
}

fn resizable_harness(app: App) -> Harness<'static, App> {
    Harness::builder()
        .with_size([900.0, 700.0])
        .with_max_steps(16)
        .build_ui_state(|ui, app: &mut App| app.render(ui), app)
}

fn assert_window_resizable(harness: &mut Harness<'static, App>, title: &str, expected: bool) {
    harness.step();
    harness.step();
    let before = harness
        .root()
        .get_by_role_and_label(Role::Window, title)
        .rect();
    let corner = before.max - egui::vec2(4.0, 4.0);
    harness.hover_at(corner);
    harness.step();
    harness.drag_at(corner);
    harness.step();
    let target = corner + egui::vec2(40.0, 0.0);
    harness.hover_at(target);
    harness.step();
    harness.drop_at(target);
    harness.run();
    let after = harness
        .root()
        .get_by_role_and_label(Role::Window, title)
        .rect();
    let grew = after.width() > before.width() + 1.0;
    assert_eq!(
        grew,
        expected,
        "{title} width {:.1} -> {:.1}",
        before.width(),
        after.width()
    );
}

#[test]
fn about_window_cannot_be_resized_by_dragging_its_corner() {
    let mut harness = resizable_harness(default_panel_app());
    harness.run();
    harness.state_mut().dispatch(Command::ShowAbout);
    harness.run();
    harness.root().get_by_label("About 7-Zip");
    assert_window_resizable(&mut harness, "About 7-Zip", false);
}

#[test]
fn progress_window_resizes_when_dragged() {
    let (release, gate) = mpsc::channel::<()>();
    let mut app = app();
    app.op_runner = emit_then_complete(Vec::new(), Some(gate), Arc::new(AtomicBool::new(false)));
    let mut harness = resizable_harness(app);
    harness.run();
    start_extract(&mut harness);
    assert_window_resizable(&mut harness, "Progress", true);
    let _ = release.send(());
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("extracted")
    });
}

#[test]
fn file_operation_progress_window_resizes_when_dragged() {
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let mut app = default_panel_app();
    app.fs_ops = Arc::new(move |_op, _control| {
        let _ = gate.lock().unwrap().recv();
        Ok(OpOutcome::Completed)
    });
    let mut harness = resizable_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    harness
        .state_mut()
        .dispatch(Command::RequestDelete { panel: 0 });
    harness.run();
    harness.root().get_by_label("Yes").click();
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("deleting 1 items")
    });
    assert_window_resizable(&mut harness, "Progress", true);
    let _ = release.send(());
    wait_for(&mut harness, |app| app.status.as_deref() == Some("deleted"));
}

#[test]
fn cancel_confirmation_window_cannot_be_resized_by_dragging_its_corner() {
    let cancelled = Arc::new(AtomicBool::new(false));
    let mut app = app();
    app.op_runner = cancelable(vec!["working".to_owned()], cancelled.clone());
    let mut harness = resizable_harness(app);
    harness.run();
    start_extract(&mut harness);
    harness.root().get_by_label("Cancel").click();
    harness.run();
    let question = Str::ProgressAskCancel.text(Locale::En);
    wait_for_rendered(&mut harness, question);
    assert_window_resizable(&mut harness, question, false);
    harness.root().get_by_label("Yes").click();
    harness.run();
    wait_for(&mut harness, |_| cancelled.load(Ordering::SeqCst));
}

#[test]
fn password_prompt_cannot_be_resized_by_dragging_its_corner() {
    let mut app = App::from_entries(None, Vec::new());
    app.lister = Arc::new(|_path, password| {
        if password.is_none() {
            Err(password_required_error())
        } else {
            Ok(Vec::new())
        }
    });
    let mut harness = resizable_harness(app);
    harness.run();
    harness.state_mut().dispatch(Command::OpenArchive {
        path: "enc.7z".to_owned(),
    });
    wait_for(&mut harness, |app| app.password_prompt.open);
    assert_window_resizable(&mut harness, "Enter password", false);
    harness.state_mut().dispatch(Command::CancelPassword);
    harness.run();
}

#[test]
fn archive_overwrite_prompt_cannot_be_resized_by_dragging_its_corner() {
    let mut app = app();
    app.op_runner = Arc::new(|_op, _control| Err(destination_exists_error()));
    let mut harness = resizable_harness(app);
    harness.run();
    start_extract(&mut harness);
    wait_for(&mut harness, |app| app.overwrite_prompt.open);
    assert_window_resizable(&mut harness, "Confirm File Replace", false);
    harness.state_mut().dispatch(Command::CancelOverwrite);
    harness.run();
}

#[test]
fn file_overwrite_prompt_cannot_be_resized_by_dragging_its_corner() {
    let records = Arc::new(Mutex::new(Vec::new()));
    let mut harness = resizable_harness(default_panel_app());
    harness.state_mut().fs_ops = recording_fs_ops(&records, 1);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    press_key(&mut harness, egui::Key::F5);
    harness.root().get_by_label("OK").click();
    wait_for(&mut harness, |app| app.file_overwrite_prompt.open);
    assert_window_resizable(&mut harness, "Confirm File Replace", false);
    harness.state_mut().dispatch(Command::SubmitFileOverwrite {
        choice: FileOverwrite::Cancel,
    });
    harness.run();
}

#[test]
fn copy_dialog_resizes_when_dragged() {
    let mut harness = resizable_harness(default_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    harness
        .state_mut()
        .dispatch(Command::RequestCopy { panel: 0 });
    harness.run();
    assert_window_resizable(&mut harness, "Copy", true);
}

#[test]
fn delete_confirmation_cannot_be_resized_by_dragging_its_corner() {
    let mut harness = resizable_harness(default_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    harness
        .state_mut()
        .dispatch(Command::RequestDelete { panel: 0 });
    harness.run();
    assert_window_resizable(&mut harness, "Confirm File Delete", false);
    harness.state_mut().dispatch(Command::CancelDelete);
    harness.run();
}

#[test]
fn create_folder_dialog_resizes_when_dragged() {
    let mut harness = resizable_harness(default_panel_app());
    wait_for(&mut harness, |app| {
        app.panels[0].list_rx.is_none() && !app.panels[0].entries.is_empty()
    });
    harness
        .state_mut()
        .dispatch(Command::OpenNewFolder { panel: 0 });
    harness.run();
    assert_window_resizable(&mut harness, "Create Folder", true);
}

#[test]
fn create_file_dialog_resizes_when_dragged() {
    let mut harness = resizable_harness(default_panel_app());
    wait_for(&mut harness, |app| {
        app.panels[0].list_rx.is_none() && !app.panels[0].entries.is_empty()
    });
    harness
        .state_mut()
        .dispatch(Command::OpenCreateFile { panel: 0 });
    harness.run();
    assert_window_resizable(&mut harness, "Create File", true);
}

#[test]
fn rename_prompt_cannot_be_resized_by_dragging_its_corner() {
    let mut harness = resizable_harness(default_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    harness
        .state_mut()
        .dispatch(Command::OpenRename { panel: 0 });
    harness.run();
    assert_window_resizable(&mut harness, "Rename", false);
    harness.state_mut().dispatch(Command::CancelRename);
    harness.run();
}

#[test]
fn selection_dialog_resizes_when_dragged() {
    let mut harness = resizable_harness(default_panel_app());
    harness.run();
    harness.state_mut().dispatch(Command::OpenSelectionDialog {
        panel: 0,
        select: true,
    });
    harness.run();
    assert_window_resizable(&mut harness, "Select...", true);
}

#[test]
fn folders_history_window_resizes_when_dragged() {
    let mut harness = resizable_harness(default_panel_app());
    harness.run();
    harness.state_mut().dispatch(Command::OpenFoldersHistory);
    harness.run();
    assert_window_resizable(&mut harness, "Folders History", true);
}

#[test]
fn options_window_cannot_be_resized_by_dragging_its_corner() {
    let mut harness = resizable_harness(default_panel_app());
    harness.run();
    harness.state_mut().dispatch(Command::OpenOptions);
    harness.run();
    assert_window_resizable(&mut harness, "Options", false);
    harness.state_mut().dispatch(Command::CloseOptions);
    harness.run();
}

#[test]
fn messages_window_resizes_when_dragged() {
    let mut harness = resizable_harness(default_panel_app());
    harness.run();
    harness.state_mut().dispatch(Command::ShowMessages);
    harness.run();
    assert_window_resizable(&mut harness, "7-Zip: Diagnostic messages", true);
}

#[test]
fn benchmark_dialog_resizes_when_dragged() {
    let mut harness = resizable_harness(default_panel_app());
    harness.run();
    harness.state_mut().dispatch(Command::OpenBenchmark);
    harness.run();
    assert_window_resizable(&mut harness, "Benchmark", true);
}

#[test]
fn archive_edit_prompt_cannot_be_resized_by_dragging_its_corner() {
    let mut app = app();
    app.archive_edit.open = true;
    let mut harness = resizable_harness(app);
    harness.run();
    assert_window_resizable(&mut harness, "Delete files from archive", false);
}

#[test]
fn checksum_result_window_cannot_be_resized_by_dragging_its_corner() {
    let mut app = app();
    app.engine_output.open = true;
    app.engine_output.title = "Checksum information".to_owned();
    let mut harness = resizable_harness(app);
    harness.run();
    assert_window_resizable(&mut harness, "Checksum information", false);
    harness.state_mut().dispatch(Command::CloseEngineOutput);
    harness.run();
}

#[test]
fn properties_window_resizes_when_dragged() {
    let mut app = app();
    app.info_dialog.open = true;
    app.info_dialog.title = "Properties".to_owned();
    let mut harness = resizable_harness(app);
    harness.run();
    assert_window_resizable(&mut harness, "Properties", true);
}

#[test]
fn add_dialog_cannot_be_resized_by_dragging_its_corner() {
    let mut harness = resizable_harness(default_panel_app());
    harness.run();
    harness.state_mut().dispatch(Command::OpenAddDialog);
    harness.run();
    assert_window_resizable(&mut harness, "Add to archive", false);
}

#[test]
fn extract_dialog_cannot_be_resized_by_dragging_its_corner() {
    let mut app = app();
    app.extract.open = true;
    app.extract.archive = "sample.7z".to_owned();
    let mut harness = resizable_harness(app);
    harness.run();
    assert_window_resizable(&mut harness, "Extract : sample.7z", false);
}

#[test]
fn address_bar_enter_navigates_to_the_typed_path_parity_nav_address_enter() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    single_panel(&mut harness);
    let typed = fake_path(&["root", "sub"]);
    harness.state_mut().panels[0].address_input = typed.clone();
    harness.run();
    harness
        .root()
        .get_by(|node| {
            node.role() == Role::TextInput && node.value().as_deref() == Some(typed.as_str())
        })
        .click();
    harness.run();
    harness.key_down(egui::Key::Enter);
    harness.key_up(egui::Key::Enter);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::NavigatePanel {
            panel: 0,
            path: fake_path(&["root", "sub"])
        })
    );
    wait_for(&mut harness, |app| {
        app.panels[0].path == fake_path(&["root", "sub"]) && !app.panels[0].entries.is_empty()
    });
    harness.root().get_by_label("inner.txt");
}

#[test]
fn address_bar_ancestor_menu_navigates_to_the_selected_ancestor_parity_nav_address_ancestors() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    single_panel(&mut harness);
    enter_dir(&mut harness, "sub");
    wait_for(&mut harness, |app| {
        app.panels[0].path == fake_path(&["root", "sub"]) && app.panels[0].list_rx.is_none()
    });
    harness
        .root()
        .get_by_label(Str::PathDropdown.text(Locale::En))
        .click();
    harness.run();
    harness.root().get_by_label("/fake").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::NavigatePanel {
            panel: 0,
            path: "/fake".to_owned()
        })
    );
    wait_for(&mut harness, |app| {
        app.panels[0].path == "/fake" && !app.panels[0].entries.is_empty()
    });
    harness.root().get_by_label("root");
}

#[test]
fn address_row_is_one_row_without_a_duplicate_path_line_or_go_button() {
    let harness = listed_panel_harness([900.0, 600.0], {
        let mut app = default_panel_app();
        app.panel_count = 1;
        app
    });
    let path = fake_path(&["root"]);
    path_lives_in_one_address_row(&harness, &path);
    assert!(
        harness
            .root()
            .query_by_label(Str::Go.text(Locale::En))
            .is_none(),
        "the Go button must be gone: Enter submits the address"
    );
    let input = harness
        .root()
        .get_all_by_value(&path)
        .find(|node| node.accesskit_node().role() == Role::TextInput)
        .unwrap()
        .rect();
    let up = harness
        .root()
        .get_by_label(Str::AddressUp.text(Locale::En))
        .rect();
    let dropdown = harness
        .root()
        .get_by_label(Str::PathDropdown.text(Locale::En))
        .rect();
    assert!(
        up.center().y >= input.min.y && up.center().y <= input.max.y,
        "the up affordance must share the address row: {:?} vs {:?}",
        up,
        input
    );
    assert!(
        dropdown.center().y >= input.min.y && dropdown.center().y <= input.max.y,
        "the dropdown must share the address row: {:?} vs {:?}",
        dropdown,
        input
    );
    assert!(
        up.max.x <= input.min.x && input.max.x <= dropdown.min.x,
        "the row must read up, icon, field, dropdown: {:?} {:?} {:?}",
        up,
        input,
        dropdown
    );
}

#[test]
fn address_field_holds_the_folder_icon_and_stays_flat() {
    let harness = listed_panel_harness([900.0, 600.0], {
        let mut app = default_panel_app();
        app.panel_count = 1;
        app
    });
    let path = fake_path(&["root"]);
    let field = harness
        .root()
        .get_by_role_and_label(Role::Group, "path field")
        .rect();
    let icon = harness
        .root()
        .get_by_role_and_label(Role::Image, "path folder icon")
        .rect();
    let input = harness
        .root()
        .get_all_by_value(&path)
        .find(|node| node.accesskit_node().role() == Role::TextInput)
        .unwrap()
        .rect();
    let up = harness
        .root()
        .get_by_label(Str::AddressUp.text(Locale::En))
        .rect();
    let dropdown = harness
        .root()
        .get_by_label(Str::PathDropdown.text(Locale::En))
        .rect();
    assert!(
        field.contains(icon.center())
            && icon.min.x >= field.min.x
            && icon.min.x <= field.min.x + 4.0,
        "the folder icon must sit at the left edge inside the path field: {field:?} {icon:?}"
    );
    assert!(
        input.min.x >= icon.max.x && input.min.x - icon.max.x <= 4.0,
        "the text must start immediately after the icon: {icon:?} {input:?}"
    );
    assert!(
        (icon.center().y - input.center().y).abs() <= 2.0
            && (dropdown.center().y - input.center().y).abs() <= 2.0,
        "icon, text and chevron must share one vertical center: {icon:?} {input:?} {dropdown:?}"
    );
    assert!(
        field.contains(dropdown.center())
            && dropdown.max.x <= field.max.x
            && up.max.x <= field.min.x + 2.0,
        "the chevron belongs inside the field and the parent arrow outside it: {up:?} {field:?} {dropdown:?}"
    );
    assert!(
        field.height() >= 18.0 && field.height() <= 24.0,
        "the address band must stay compact like upstream's combo: {field:?}"
    );
    let text = harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.job.text == path => Some(shape),
            _ => None,
        })
        .expect("the path text must be painted in the address field");
    assert!(
        text.galley.job.sections[0].format.font_id.size <= 12.5,
        "the address text must use the upstream-sized font: {:?}",
        text.galley.job.sections[0].format.font_id
    );
    let filled = harness
        .output()
        .shapes
        .iter()
        .any(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape.rect.contains(field.center())
                    && shape.rect.width() > 500.0
                    && shape.rect.height() < 40.0 =>
            {
                shape.fill != egui::Color32::TRANSPARENT
                    || shape.corner_radius != egui::CornerRadius::ZERO
            }
            _ => false,
        });
    assert!(
        !filled,
        "the path field must be one flat surface with no filled or rounded background"
    );
    let separator = harness.output().shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::LineSegment { points, .. }
            if (points[0].x - points[1].x).abs() < 0.5
                && points[0].x >= up.max.x - 2.0
                && points[0].x <= field.min.x + 2.0
                && points[0].y <= field.max.y
                && points[1].y >= field.min.y)
    });
    assert!(
        separator,
        "a thin separator must divide the parent arrow from the combo: {up:?} {field:?}"
    );
}

#[test]
fn address_dropdown_lists_ancestors_and_root_locations_below_the_field() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    single_panel(&mut harness);
    enter_dir(&mut harness, "sub");
    wait_for(&mut harness, |app| {
        app.panels[0].path == fake_path(&["root", "sub"]) && app.panels[0].list_rx.is_none()
    });
    harness.state_mut().folder_history = vec![fake_path(&["root", "sub", "x"])];
    harness.state_mut().favorites = vec![fake_path(&["root", "other"])];
    harness.state_mut().root_locations = vec!["/".to_owned(), fake_path(&["other"])];
    harness.run();
    harness
        .root()
        .get_by_label(Str::PathDropdown.text(Locale::En))
        .click();
    harness.run();
    let path = fake_path(&["root", "sub"]);
    let input = harness
        .root()
        .get_all_by_value(&path)
        .find(|node| node.accesskit_node().role() == Role::TextInput)
        .unwrap()
        .rect();
    let up = harness
        .root()
        .get_by_label(Str::AddressUp.text(Locale::En))
        .rect();
    let dropdown = harness
        .root()
        .get_by_label(Str::PathDropdown.text(Locale::En))
        .rect();
    let popup_surface = harness
        .root()
        .query_all_by_role(Role::List)
        .find(|node| node.rect().min.y >= input.max.y - 2.0)
        .unwrap_or_else(|| panic!("the path combo must allocate its full-width surface"))
        .rect();
    assert!(
        popup_surface.width() >= (dropdown.max.x - up.min.x) * 0.9,
        "the combo popup must fill the address row, not just its text: {popup_surface:?} row {:?}..{:?}",
        up.min.x,
        dropdown.max.x
    );
    let filesystem_root = harness.root().get_by_label("/").rect();
    let ancestor = harness.root().get_by_label("/fake").rect();
    let deep = harness.root().get_by_label(&path).rect();
    let location = harness.root().get_by_label(&fake_path(&["other"])).rect();
    assert!(
        filesystem_root.min.y >= input.max.y - 1.0
            && filesystem_root.min.y <= input.max.y + 24.0
            && location.min.y >= input.max.y - 1.0,
        "the combo must open just below the address field, not beside it: {input:?} {filesystem_root:?} {location:?}"
    );
    assert!(
        filesystem_root.min.x >= up.min.x - 2.0
            && filesystem_root.min.x <= up.min.x + 32.0
            && location.min.x <= up.min.x + 32.0
            && location.max.x <= dropdown.max.x + 2.0,
        "the combo must span the address row, not open a side panel: {up:?} {filesystem_root:?} {location:?} {dropdown:?}"
    );
    assert!(
        deep.min.x > ancestor.min.x + 8.0 && deep.min.y > ancestor.min.y,
        "ancestors must be indented by depth: {ancestor:?} {deep:?}"
    );
    assert!(
        location.min.y > deep.min.y,
        "root locations follow the ancestors: {deep:?} {location:?}"
    );
    assert_eq!(
        harness.root().query_all_by_label("/").count(),
        1,
        "the filesystem root must not appear twice"
    );
    assert!(
        harness
            .root()
            .query_by_label(&fake_path(&["root", "sub", "x"]))
            .is_none(),
        "folders history must not be in the path combo"
    );
    assert!(
        harness
            .root()
            .query_by_label(&fake_path(&["root", "other"]))
            .is_none(),
        "favorites must not be in the path combo"
    );
}

#[test]
fn address_dropdown_root_location_navigates_and_focuses_the_panel() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    single_panel(&mut harness);
    harness.state_mut().root_locations = vec![fake_path(&["other"]), "/".to_owned()];
    harness.run();
    harness
        .root()
        .get_by_label(Str::PathDropdown.text(Locale::En))
        .click();
    harness.run();
    harness.root().get_by_label(&fake_path(&["other"])).click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::NavigatePanel {
            panel: 0,
            path: fake_path(&["other"])
        })
    );
    wait_for(&mut harness, |app| {
        app.panels[0].path == fake_path(&["other"]) && !app.panels[0].entries.is_empty()
    });
    assert_eq!(harness.state().focused_panel, 0);
}

#[test]
fn address_row_up_button_navigates_to_the_parent_folder() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    single_panel(&mut harness);
    enter_dir(&mut harness, "sub");
    wait_for(&mut harness, |app| {
        app.panels[0].path == fake_path(&["root", "sub"]) && app.panels[0].list_rx.is_none()
    });
    assert!(
        harness.root().query_by_label("..").is_none(),
        "the parent row is hidden by default"
    );
    harness
        .root()
        .get_by_label(Str::AddressUp.text(Locale::En))
        .click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::NavigatePanel {
            panel: 0,
            path: fake_path(&["root"])
        })
    );
    wait_for(&mut harness, |app| {
        app.panels[0].path == fake_path(&["root"]) && !app.panels[0].entries.is_empty()
    });
}

#[test]
fn address_dropdown_navigation_supersedes_a_pending_panel_listing() {
    let (release, gate) = mpsc::channel();
    let gate = Mutex::new(gate);
    let mut app = panel_app();
    app.fs_lister = Arc::new(move |path: String| {
        Ok(match path.as_str() {
            "/" => vec![fs_entry("fake", true, None, None)],
            "/fake" => vec![
                fs_entry("root", true, None, None),
                fs_entry("other", true, None, None),
            ],
            p if p == fake_path(&["root"]) => root_entries(),
            p if p == fake_path(&["root", "sub"]) => {
                let _ = gate.lock().unwrap().recv();
                sub_entries()
            }
            p if p == fake_path(&["other"]) => other_entries(),
            _ => panic!("unexpected listing path: {path}"),
        })
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    single_panel(&mut harness);
    enter_dir(&mut harness, "sub");
    assert!(harness.state().panels[0].list_rx.is_some());
    harness
        .root()
        .get_by_label(Str::PathDropdown.text(Locale::En))
        .click();
    harness.run();
    harness.root().get_by_label(&fake_path(&["root"])).click();
    harness.run();
    assert!(
        harness.state().error.is_none(),
        "the dropdown must navigate even with a listing in flight"
    );
    assert_eq!(harness.state().panels[0].path, fake_path(&["root"]));
    let _ = release.send(());
    wait_for(&mut harness, |app| {
        app.panels[0].path == fake_path(&["root"])
            && app.panels[0].list_rx.is_none()
            && !app.panels[0].entries.is_empty()
    });
    harness.root().get_by_label("alpha.txt");
    assert!(harness.root().query_by_label("inner.txt").is_none());
}

#[test]
fn alt_shift_digit_stores_the_focused_panel_in_a_bookmark_parity_nav_bookmark_set() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.key_down_modifiers(
        egui::Modifiers {
            alt: true,
            shift: true,
            ..Default::default()
        },
        egui::Key::Num3,
    );
    harness.key_up(egui::Key::Num3);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetBookmark { panel: 0, index: 3 })
    );
    assert_eq!(
        harness.state().bookmarks[3].as_deref(),
        Some(fake_path(&["root"]).as_str())
    );
}

#[test]
fn favorites_bookmark_slot_opens_the_saved_folder_parity_nav_bookmark_open() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness
        .state_mut()
        .dispatch(Command::SetBookmark { panel: 0, index: 4 });
    harness.state_mut().dispatch(Command::NavigatePanel {
        panel: 0,
        path: fake_path(&["other"]),
    });
    wait_for(&mut harness, |app| {
        app.panels[0].path == fake_path(&["other"]) && app.panels[0].list_rx.is_none()
    });
    harness.root().get_by_label("Favorites").click();
    harness.run();
    let slot = format!("Bookmark 4: {}", fake_path(&["root"]));
    harness.root().get_by_label(&slot).scroll_to_me();
    harness.run();
    harness.root().get_by_label(&slot).click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenBookmark { panel: 0, index: 4 })
    );
    assert_eq!(harness.state().panels[0].path, fake_path(&["root"]));
}

#[test]
fn tab_moves_focus_to_the_other_panel_parity_nav_tab_focus() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| {
        !app.panels[0].entries.is_empty() && !app.panels[1].entries.is_empty()
    });
    press_key(&mut harness, egui::Key::Tab);
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::FocusPanel { panel: 1 })
    );
    assert_eq!(harness.state().focused_panel, 1);
}

#[test]
fn alt_f1_and_f2_request_address_bar_focus_parity_nav_address_focus() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.key_press_modifiers(
        egui::Modifiers {
            alt: true,
            ..Default::default()
        },
        egui::Key::F1,
    );
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::FocusAddressBar { panel: 0 })
    );
    assert_eq!(harness.state().address_focus, Some(0));
    harness.key_press_modifiers(
        egui::Modifiers {
            alt: true,
            ..Default::default()
        },
        egui::Key::F2,
    );
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::FocusAddressBar { panel: 1 })
    );
    assert_eq!(harness.state().address_focus, Some(1));
}

#[test]
fn folders_history_removes_a_selected_entry_parity_nav_history_delete() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().folder_history = vec![fake_path(&["root"]), fake_path(&["other"])];
    harness.state_mut().dispatch(Command::OpenFoldersHistory);
    harness.run();
    let label = format!("Delete {}", fake_path(&["other"]));
    harness.root().get_by_label(&label).click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RemoveFolderHistory {
            path: fake_path(&["other"])
        })
    );
    assert_eq!(harness.state().folder_history, vec![fake_path(&["root"])]);
}

fn outside_menu_click(harness: &Harness<'static, App>) {
    harness
        .root()
        .get_by_label_contains("object(s) selected")
        .click();
}

#[test]
fn menu_bar_file_popup_closes_on_escape_without_dispatching() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    let before = harness.state().last_command().cloned();
    open_top_menu(&mut harness, "File");
    harness
        .root()
        .get_by_label(Str::MenuOpenArchive.text(Locale::En));

    press_key(&mut harness, egui::Key::Escape);

    assert!(
        harness
            .root()
            .query_by_label(Str::MenuOpenArchive.text(Locale::En))
            .is_none(),
        "Escape must close the File menu"
    );
    assert_eq!(harness.state().last_command(), before.as_ref());
}

#[test]
fn menu_bar_file_popup_closes_on_outside_click_without_dispatching() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    let before = harness.state().last_command().cloned();
    open_top_menu(&mut harness, "File");
    harness
        .root()
        .get_by_label(Str::MenuOpenArchive.text(Locale::En));

    outside_menu_click(&harness);
    harness.run();

    assert!(
        harness
            .root()
            .query_by_label(Str::MenuOpenArchive.text(Locale::En))
            .is_none(),
        "an outside click must close the File menu"
    );
    assert_eq!(harness.state().last_command(), before.as_ref());
}

#[test]
fn toolbars_submenu_closes_on_escape_without_changing_view_options() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    let before = harness.state().view_options;
    let before_command = harness.state().last_command().cloned();
    open_toolbars_submenu(&mut harness);
    harness.root().get_by_label("Show Buttons Text");

    press_key(&mut harness, egui::Key::Escape);

    assert!(
        harness.root().query_by_label("Show Buttons Text").is_none(),
        "Escape must close the Toolbars submenu"
    );
    assert_eq!(harness.state().view_options, before);
    assert_eq!(harness.state().last_command(), before_command.as_ref());
}

#[test]
fn toolbars_submenu_closes_on_outside_click_without_changing_view_options() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    let before = harness.state().view_options;
    let before_command = harness.state().last_command().cloned();
    open_toolbars_submenu(&mut harness);
    harness.root().get_by_label("Show Buttons Text");

    outside_menu_click(&harness);
    harness.run();

    assert!(
        harness.root().query_by_label("Show Buttons Text").is_none(),
        "an outside click must close the Toolbars submenu"
    );
    assert_eq!(harness.state().view_options, before);
    assert_eq!(harness.state().last_command(), before_command.as_ref());
}

#[test]
fn crc_submenu_closes_on_escape_without_dispatching_a_hash() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    let before = harness.state().last_command().cloned();
    open_crc_submenu(&mut harness);
    harness.root().get_by_label("CRC-32");

    press_key(&mut harness, egui::Key::Escape);

    assert!(
        harness.root().query_by_label("CRC-32").is_none(),
        "Escape must close the CRC submenu"
    );
    assert_eq!(harness.state().last_command(), before.as_ref());
}

#[test]
fn crc_submenu_closes_on_outside_click_without_dispatching_a_hash() {
    let mut harness = state_harness(default_panel_app());
    harness.run();
    let before = harness.state().last_command().cloned();
    open_crc_submenu(&mut harness);
    harness.root().get_by_label("CRC-32");

    outside_menu_click(&harness);
    harness.run();

    assert!(
        harness.root().query_by_label("CRC-32").is_none(),
        "an outside click must close the CRC submenu"
    );
    assert_eq!(harness.state().last_command(), before.as_ref());
}

#[test]
fn context_menu_outside_click_keeps_the_right_click_selection_and_adds_no_command() {
    let mut harness = tall_harness(archive_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().panels[0]
        .selection
        .selected
        .insert("alpha.txt".to_owned());
    harness
        .state_mut()
        .dispatch(Command::FocusPanel { panel: 1 });

    right_click_row(&mut harness, "readme.txt");
    harness.root().get_by_label("Create Folder");
    assert_eq!(harness.state().focused_panel, 0);
    let selected = harness.state().panels[0].selection.selected.clone();
    assert!(selected.contains("readme.txt"));
    assert!(!selected.contains("alpha.txt"));
    let before = harness.state().last_command().cloned();

    outside_menu_click(&harness);
    harness.run();

    assert!(
        harness.root().query_by_label("Create Folder").is_none(),
        "an outside click must close the panel context menu"
    );
    assert_eq!(harness.state().focused_panel, 0);
    assert_eq!(harness.state().panels[0].selection.selected, selected);
    assert_eq!(harness.state().last_command(), before.as_ref());
}

#[test]
fn address_ancestor_popup_closes_on_escape_without_navigation() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    single_panel(&mut harness);
    enter_dir(&mut harness, "sub");
    wait_for(&mut harness, |app| {
        app.panels[0].path == fake_path(&["root", "sub"]) && app.panels[0].list_rx.is_none()
    });
    let before = harness.state().last_command().cloned();
    harness
        .root()
        .get_by_label(Str::PathDropdown.text(Locale::En))
        .click();
    harness.run();
    harness.root().get_by_label("/fake");

    press_key(&mut harness, egui::Key::Escape);

    assert!(
        harness.root().query_by_label("/fake").is_none(),
        "Escape must close the ancestor popup"
    );
    assert_eq!(harness.state().panels[0].path, fake_path(&["root", "sub"]));
    assert_eq!(harness.state().last_command(), before.as_ref());
}

#[test]
fn address_ancestor_popup_closes_on_outside_click_without_navigation() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    single_panel(&mut harness);
    enter_dir(&mut harness, "sub");
    wait_for(&mut harness, |app| {
        app.panels[0].path == fake_path(&["root", "sub"]) && app.panels[0].list_rx.is_none()
    });
    let before = harness.state().last_command().cloned();
    harness
        .root()
        .get_by_label(Str::PathDropdown.text(Locale::En))
        .click();
    harness.run();
    harness.root().get_by_label("/fake");

    outside_menu_click(&harness);
    harness.run();

    assert!(
        harness.root().query_by_label("/fake").is_none(),
        "an outside click must close the ancestor popup"
    );
    assert_eq!(harness.state().panels[0].path, fake_path(&["root", "sub"]));
    assert_eq!(harness.state().last_command(), before.as_ref());
}

#[test]
fn favorites_menu_closes_on_escape_without_dispatching() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness
        .state_mut()
        .dispatch(Command::SetBookmark { panel: 0, index: 4 });
    harness.run();
    let before = harness.state().last_command().cloned();
    let slot = format!("Bookmark 4: {}", fake_path(&["root"]));
    open_top_menu(&mut harness, "Favorites");
    harness.root().get_by_label(&slot);

    press_key(&mut harness, egui::Key::Escape);

    assert!(
        harness.root().query_by_label(&slot).is_none(),
        "Escape must close the Favorites menu"
    );
    assert_eq!(harness.state().last_command(), before.as_ref());
}

#[test]
fn favorites_menu_closes_on_outside_click_without_dispatching() {
    let mut harness = state_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness
        .state_mut()
        .dispatch(Command::SetBookmark { panel: 0, index: 4 });
    harness.run();
    let before = harness.state().last_command().cloned();
    let slot = format!("Bookmark 4: {}", fake_path(&["root"]));
    open_top_menu(&mut harness, "Favorites");
    harness.root().get_by_label(&slot);

    outside_menu_click(&harness);
    harness.run();

    assert!(
        harness.root().query_by_label(&slot).is_none(),
        "an outside click must close the Favorites menu"
    );
    assert_eq!(harness.state().last_command(), before.as_ref());
}

#[test]
fn folders_history_closes_on_escape_and_clears_the_open_flag() {
    let mut harness = state_harness(panel_app());
    harness.run();
    harness.state_mut().folder_history = vec![fake_path(&["root"])];
    harness.state_mut().dispatch(Command::OpenFoldersHistory);
    harness.run();
    assert!(harness.state().history_open);
    harness
        .root()
        .get_by_label(Str::FoldersHistoryTitle.text(Locale::En));

    press_key(&mut harness, egui::Key::Escape);

    assert!(
        !harness.state().history_open,
        "Escape must clear the history window's open flag"
    );
    assert!(
        harness
            .root()
            .query_by_label(Str::FoldersHistoryTitle.text(Locale::En))
            .is_none(),
        "Escape must close the history window"
    );
}

#[test]
fn context_menu_crc_submenu_closes_on_escape_without_dispatching() {
    let mut harness = state_harness(archive_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[1].entries.is_empty());
    right_click_row(&mut harness, "gamma.txt");
    click_context_entry(&mut harness, "CRC");
    harness.run();
    harness.run();
    harness.root().get_by_label("CRC-32");
    let before = harness.state().last_command().cloned();

    press_key(&mut harness, egui::Key::Escape);

    assert!(
        harness.root().query_by_label("CRC-32").is_none(),
        "Escape must close the context menu's CRC submenu"
    );
    assert!(
        harness.root().query_by_label("Create Folder").is_none(),
        "Escape must close the whole context menu"
    );
    assert_eq!(harness.state().last_command(), before.as_ref());
}

#[test]
fn context_menu_crc_submenu_closes_on_outside_click_without_dispatching() {
    let mut harness = state_harness(archive_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[1].entries.is_empty());
    right_click_row(&mut harness, "gamma.txt");
    click_context_entry(&mut harness, "CRC");
    harness.run();
    harness.run();
    harness.root().get_by_label("CRC-32");
    let before = harness.state().last_command().cloned();

    let outside = fake_path(&["root"]);
    harness
        .root()
        .get_by(|node| {
            node.role() == Role::TextInput && node.value().as_deref() == Some(outside.as_str())
        })
        .click();
    harness.run();

    assert!(
        harness.root().query_by_label("CRC-32").is_none(),
        "an outside click must close the context menu's CRC submenu"
    );
    assert!(
        harness.root().query_by_label("Create Folder").is_none(),
        "an outside click must close the whole context menu"
    );
    assert_eq!(harness.state().last_command(), before.as_ref());
}

#[test]
fn folders_history_stays_open_on_outside_click_with_no_stale_flag() {
    let mut harness = state_harness(panel_app());
    harness.run();
    harness.state_mut().folder_history = vec![fake_path(&["root"])];
    harness.state_mut().dispatch(Command::OpenFoldersHistory);
    harness.run();
    harness
        .root()
        .get_by_label(Str::FoldersHistoryTitle.text(Locale::En));

    outside_menu_click(&harness);
    harness.run();

    assert!(
        harness.state().history_open,
        "upstream's Folders History is a modal dialog: an outside click does not close it"
    );
    assert!(
        harness
            .root()
            .query_by_label(Str::FoldersHistoryTitle.text(Locale::En))
            .is_some(),
        "the window and its open flag must agree after an outside click"
    );
}

fn sized_harness(size: [f32; 2], app: App) -> Harness<'static, App> {
    Harness::builder()
        .with_size(egui::Vec2::from(size))
        .with_max_steps(16)
        .build_ui_state(|ui, app: &mut App| app.render(ui), app)
}

fn listed_panel_harness(size: [f32; 2], app: App) -> Harness<'static, App> {
    let mut harness = sized_harness(size, app);
    harness.run();
    wait_for(&mut harness, |app| {
        app.panels[0].list_rx.is_none() && !app.panels[0].entries.is_empty()
    });
    harness
}

fn resize_window(harness: &mut Harness<'static, App>, title: &str) -> (egui::Rect, egui::Rect) {
    harness.step();
    harness.step();
    let before = harness
        .root()
        .get_by_role_and_label(Role::Window, title)
        .rect();
    let corner = before.max - egui::vec2(4.0, 4.0);
    harness.hover_at(corner);
    harness.step();
    harness.drag_at(corner);
    harness.step();
    let target = corner + egui::vec2(200.0, 0.0);
    harness.hover_at(target);
    harness.step();
    harness.drop_at(target);
    harness.run();
    let after = harness
        .root()
        .get_by_role_and_label(Role::Window, title)
        .rect();
    (before, after)
}

#[test]
fn entry_list_and_tree_split_grow_with_the_window_width() {
    let mut narrow = listed_panel_harness([900.0, 600.0], {
        let mut app = default_panel_app();
        app.panel_count = 1;
        app
    });
    tree_on(&mut narrow);
    let mut wide = listed_panel_harness([1600.0, 900.0], {
        let mut app = default_panel_app();
        app.panel_count = 1;
        app
    });
    tree_on(&mut wide);
    let narrow_row = narrow.root().get_by_label("alpha.txt").rect();
    let wide_row = wide.root().get_by_label("alpha.txt").rect();
    assert!(
        wide_row.width() > narrow_row.width() + 100.0,
        "the entry list must widen with the window: {} -> {}",
        narrow_row.width(),
        wide_row.width()
    );
    let narrow_tree = narrow
        .root()
        .query_all_by_label_contains("collapse ")
        .next()
        .unwrap()
        .rect();
    let wide_tree = wide
        .root()
        .query_all_by_label_contains("collapse ")
        .next()
        .unwrap()
        .rect();
    assert!(
        wide_row.min.x - wide_tree.min.x > narrow_row.min.x - narrow_tree.min.x + 200.0,
        "the tree/list split must stay proportional: {} -> {}",
        narrow_row.min.x - narrow_tree.min.x,
        wide_row.min.x - wide_tree.min.x
    );
    let narrow_fraction = narrow_row.min.x / 900.0;
    let wide_fraction = wide_row.min.x / 1600.0;
    assert!(
        (narrow_fraction - wide_fraction).abs() < 0.1,
        "the tree/list split fraction must stay proportional: {narrow_fraction} vs {wide_fraction}"
    );
}

#[test]
fn panel_address_bar_grows_with_the_window_width() {
    let narrow = listed_panel_harness([900.0, 600.0], {
        let mut app = default_panel_app();
        app.panel_count = 1;
        app
    });
    let wide = listed_panel_harness([1600.0, 900.0], {
        let mut app = default_panel_app();
        app.panel_count = 1;
        app
    });
    let path = fake_path(&["root"]);
    let narrow_input = narrow
        .root()
        .get_all_by_value(&path)
        .find(|node| node.accesskit_node().role() == Role::TextInput)
        .unwrap()
        .rect();
    let wide_input = wide
        .root()
        .get_all_by_value(&path)
        .find(|node| node.accesskit_node().role() == Role::TextInput)
        .unwrap()
        .rect();
    assert!(
        wide_input.width() > narrow_input.width() + 300.0,
        "the address bar must stretch with the panel width like upstream: {} -> {}",
        narrow_input.width(),
        wide_input.width()
    );
}

#[test]
fn dual_panels_split_the_window_width_when_f9_is_pressed() {
    for size in [[900.0, 600.0], [1600.0, 900.0]] {
        let harness = listed_panel_harness(size, panel_app());
        let row = harness.root().get_by_label("gamma.txt").rect();
        assert!(
            row.min.x >= size[0] * 0.42,
            "the second panel must start near the window half: {} at {}",
            row.min.x,
            size[0]
        );
        assert!(
            row.max.x <= size[0],
            "the second panel must stay inside the window: {row:?} at {}",
            size[0]
        );
        if size[0] == 1600.0 {
            let narrow = listed_panel_harness([900.0, 600.0], panel_app());
            let narrow_row = narrow.root().get_by_label("gamma.txt").rect();
            assert!(
                row.width() > narrow_row.width() + 50.0,
                "each dual-panel list must widen with the window: {} -> {}",
                narrow_row.width(),
                row.width()
            );
        }
    }
}

#[test]
fn column_headers_reflow_with_the_window_width() {
    let narrow = listed_panel_harness([900.0, 600.0], {
        let mut app = default_panel_app();
        app.panel_count = 1;
        app
    });
    let wide = listed_panel_harness([1600.0, 900.0], {
        let mut app = default_panel_app();
        app.panel_count = 1;
        app
    });
    let narrow_name = narrow.root().get_by_label("Name").rect();
    let wide_name = wide.root().get_by_label("Name").rect();
    assert!(
        wide_name.width() > narrow_name.width() + 100.0,
        "the Name column must stretch with the window like upstream's full-width list view: {} -> {}",
        narrow_name.width(),
        wide_name.width()
    );
}

#[test]
fn status_bar_cells_stay_on_a_single_line_at_small_and_large_viewports() {
    for size in [[900.0, 600.0], [1600.0, 900.0]] {
        let mut app = default_panel_app();
        app.panel_count = 1;
        let mut harness = listed_panel_harness(size, app);
        harness.root().get_by_label("alpha.txt").click();
        harness.run();
        harness
            .root()
            .get_by_label("beta.txt")
            .click_modifiers(egui::Modifiers::CTRL);
        harness.run();
        let count = status_label_rect(&harness, "2 / 5 object(s) selected");
        let total = status_label_rect(&harness, "150");
        let focused = status_label_rect(&harness, "50");
        let date = status_label_rect(&harness, &format_time(300, TimeDisplay::Minute));
        for rect in [count, total, focused, date] {
            assert!(
                (rect.min.y - count.min.y).abs() < 1.0 && (rect.max.y - count.max.y).abs() < 1.0,
                "status parts must stay on one line at {size:?}: {rect:?}"
            );
            assert!(
                rect.max.x <= size[0],
                "status part outside the window: {rect:?}"
            );
        }
        let left = count.min.x;
        assert!((total.min.x - left - 220.0).abs() < 2.0);
        assert!((focused.min.x - left - 320.0).abs() < 2.0);
        assert!((date.min.x - left - 420.0).abs() < 2.0);
    }
}

#[test]
fn toolbar_button_groups_stay_visible_at_small_and_large_viewports() {
    for size in [[900.0, 600.0], [1600.0, 900.0]] {
        let harness = listed_panel_harness(size, panel_app());
        for label in ["Add", "Extract", "Test", "Copy", "Move", "Delete", "Info"] {
            let rect = harness.root().get_by_label(label).rect();
            assert!(
                rect.max.x <= size[0] && rect.min.x >= 0.0,
                "toolbar button {label} must stay inside the window at {size:?}: {rect:?}"
            );
        }
    }
}

fn dialog_window(harness: &Harness<'static, App>, title: &str) -> egui::Rect {
    harness
        .root()
        .get_by_role_and_label(Role::Window, title)
        .rect()
}

fn assert_dialog_row_fills_dialog_width(
    harness: &Harness<'static, App>,
    title: &str,
    rightmost: egui::Rect,
) {
    let window = dialog_window(harness, title);
    assert!(
        rightmost.max.x >= window.max.x - 14.0,
        "{title}'s text-field row must fill the dialog width with no dead space: field row ends at {:.1}, window ends at {:.1}",
        rightmost.max.x,
        window.max.x
    );
}

fn dialog_text_input(harness: &Harness<'static, App>, title: &str) -> egui::Rect {
    harness
        .root()
        .get_by_role_and_label(Role::Window, title)
        .get_by_role(Role::TextInput)
        .rect()
}

#[test]
fn copy_dialog_destination_field_fills_the_dialog_and_grows_when_resized() {
    let mut harness = resizable_harness(default_panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "alpha.txt".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    harness
        .state_mut()
        .dispatch(Command::RequestCopy { panel: 0 });
    harness.run();
    assert_dialog_row_fills_dialog_width(
        &harness,
        "Copy",
        harness.root().get_by_label("...").rect(),
    );
    let (before, after) = resize_window(&mut harness, "Copy");
    assert!(after.width() > before.width() + 1.0);
    let input = dialog_text_input(&harness, "Copy");
    assert!(
        input.width() > 300.0,
        "the Copy destination field must stretch with the dialog like upstream's ChangeSubWindowSizeX: width {}",
        input.width()
    );
    assert_dialog_row_fills_dialog_width(
        &harness,
        "Copy",
        harness.root().get_by_label("...").rect(),
    );
}

#[test]
fn create_folder_and_create_file_fields_fill_the_dialog_width() {
    let mut harness = resizable_harness(default_panel_app());
    wait_for(&mut harness, |app| {
        app.panels[0].list_rx.is_none() && !app.panels[0].entries.is_empty()
    });
    harness
        .state_mut()
        .dispatch(Command::OpenNewFolder { panel: 0 });
    harness.run();
    assert_dialog_row_fills_dialog_width(
        &harness,
        "Create Folder",
        dialog_text_input(&harness, "Create Folder"),
    );
    let (before, after) = resize_window(&mut harness, "Create Folder");
    assert!(after.width() > before.width() + 1.0);
    let input = dialog_text_input(&harness, "Create Folder");
    assert!(
        input.width() > 200.0,
        "the Create Folder field must stretch with the dialog like upstream's ComboDialog OnSize: width {}",
        input.width()
    );
    assert_dialog_row_fills_dialog_width(&harness, "Create Folder", input);
    harness
        .root()
        .get_by_label(Str::Cancel.text(Locale::En))
        .click();
    harness.run();
    harness
        .state_mut()
        .dispatch(Command::OpenCreateFile { panel: 0 });
    harness.run();
    assert_dialog_row_fills_dialog_width(
        &harness,
        "Create File",
        dialog_text_input(&harness, "Create File"),
    );
}

#[test]
fn selection_dialog_field_fills_the_dialog_width() {
    let mut harness = resizable_harness(default_panel_app());
    harness.run();
    harness.state_mut().dispatch(Command::OpenSelectionDialog {
        panel: 0,
        select: true,
    });
    harness.run();
    assert_dialog_row_fills_dialog_width(
        &harness,
        "Select...",
        dialog_text_input(&harness, "Select..."),
    );
}

#[test]
fn add_dialog_archive_path_fills_the_dialog_width() {
    let mut harness = resizable_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "one.7z".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    harness
        .state_mut()
        .dispatch(Command::OpenAddDialogForPanel { panel: 0 });
    harness.run();
    let window = harness
        .root()
        .get_by_label(Str::AddToArchive.text(Locale::En));
    let browse = window.get_by_label("Browse").rect();
    let window = window.rect();
    assert!(
        browse.max.x >= window.max.x - 14.0,
        "the Add archive path row must fill the dialog width like upstream's CompressDialog combo: field row ends at {:.1}, window ends at {:.1}",
        browse.max.x,
        window.max.x
    );
}

#[test]
fn extract_dialog_path_field_fills_the_dialog_width() {
    let mut harness = resizable_harness(panel_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness
        .state_mut()
        .dispatch(Command::RequestExtractFromPanel { panel: 0 });
    harness.run();
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "one.7z".to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
    harness
        .state_mut()
        .dispatch(Command::RequestExtractFromPanel { panel: 0 });
    harness.run();
    let title = format!("Extract : {}", fake_path(&["root", "one.7z"]));
    let window = harness.root().get_by_label_contains(&title).rect();
    let dots = harness.root().get_by_label("...").rect();
    assert!(
        dots.max.x >= window.max.x - 14.0,
        "the Extract destination row must fill the dialog width like upstream's ExtractDialog combo: field row ends at {:.1}, window ends at {:.1}",
        dots.max.x,
        window.max.x
    );
}

#[test]
fn options_editor_and_working_folder_fields_fill_the_dialog_width() {
    let mut harness = resizable_harness(default_panel_app());
    harness.run();
    harness.state_mut().dispatch(Command::OpenOptions);
    harness.run();
    harness
        .root()
        .get_all_by_label("Folders")
        .next()
        .unwrap()
        .click();
    harness.run();
    let window = harness
        .root()
        .get_by_role_and_label(Role::Window, "Options");
    assert_dialog_row_fills_dialog_width(&harness, "Options", window.get_by_label("...").rect());
    harness.root().get_by_label("Editor").click();
    harness.run();
    let window = harness
        .root()
        .get_by_role_and_label(Role::Window, "Options");
    assert_dialog_row_fills_dialog_width(
        &harness,
        "Options",
        window.get_all_by_label("...").next().unwrap().rect(),
    );
    let window = dialog_window(&harness, "Options");
    let input = harness
        .root()
        .get_all_by_role(Role::TextInput)
        .next()
        .unwrap()
        .rect();
    assert!(
        input.max.x >= window.max.x - 60.0,
        "the editor path field must stretch across the Options page like upstream's EditPage rows: field ends at {:.1}, window ends at {:.1}",
        input.max.x,
        window.max.x
    );
}

#[test]
fn progress_dialog_lines_reflow_within_the_window_when_resized() {
    let (release, gate) = mpsc::channel::<()>();
    let mut app = app();
    app.op_runner = emit_then_complete(
        vec![
            "a long operation line that must never be clipped outside the dialog window".to_owned(),
        ],
        Some(gate),
        Arc::new(AtomicBool::new(false)),
    );
    let mut harness = resizable_harness(app);
    harness.run();
    start_extract(&mut harness);
    let (before, after) = resize_window(&mut harness, "Progress");
    assert!(after.width() > before.width() + 1.0);
    let window = dialog_window(&harness, "Progress");
    let line = harness
        .root()
        .get_all_by(|node| {
            node.value()
                .is_some_and(|v| v.contains("a long operation line"))
        })
        .next()
        .unwrap()
        .rect();
    assert!(
        line.max.x <= window.max.x + 1.0,
        "streamed progress lines must reflow inside the dialog: line ends at {:.1}, window ends at {:.1}",
        line.max.x,
        window.max.x
    );
    let _ = release.send(());
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("extracted")
    });
}

#[test]
fn messages_dialog_rows_reflow_within_the_window_when_resized() {
    let mut harness = resizable_harness(default_panel_app());
    harness.run();
    harness.state_mut().messages = vec![
        "a long diagnostic message that must never be clipped outside the messages window"
            .to_owned(),
    ];
    harness.state_mut().dispatch(Command::ShowMessages);
    harness.run();
    let (before, after) = resize_window(&mut harness, Str::MessagesTitle.text(Locale::En));
    assert!(after.width() > before.width() + 1.0);
    let window = dialog_window(&harness, Str::MessagesTitle.text(Locale::En));
    let message = harness
        .root()
        .query_all_by_label_contains("a long diagnostic message")
        .next()
        .unwrap()
        .rect();
    assert!(
        message.max.x <= window.max.x + 1.0,
        "message rows must reflow inside the window: message ends at {:.1}, window ends at {:.1}",
        message.max.x,
        window.max.x
    );
}

fn rgb(r: u8, g: u8, b: u8) -> egui::Color32 {
    egui::Color32::from_rgb(r, g, b)
}

fn render_with_system_theme(app: &mut App, system: egui::Theme) -> egui::Context {
    let ctx = egui::Context::default();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(500.0, 400.0),
        )),
        system_theme: Some(system),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| app.render(ui));
    output.textures_delta.clear();
    ctx
}

#[test]
fn the_default_theme_is_segoe_with_automatic_mode() {
    let app = app();
    assert_eq!(app.theme, ThemeId::Segoe);
    assert_eq!(app.theme_mode, ThemeMode::Automatic);
    let mut harness = state_harness(app);
    harness.run();
    assert_eq!(
        harness.ctx.options(|options| options.theme_preference),
        egui::ThemePreference::System,
        "Automatic must select egui's system-following preference"
    );
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let style = harness.ctx.style_of(theme);
        assert_eq!(style.text_styles[&egui::TextStyle::Body].size, 15.0);
        assert_eq!(style.text_styles[&egui::TextStyle::Button].size, 15.0);
        assert_eq!(style.text_styles[&egui::TextStyle::Small].size, 11.5);
        assert_eq!(style.text_styles[&egui::TextStyle::Heading].size, 21.0);
        assert_eq!(style.text_styles[&egui::TextStyle::Monospace].size, 13.5);
        assert_eq!(style.spacing.extra_text_line_spacing, 1.0);
        assert_eq!(
            style.visuals.widgets.inactive.corner_radius,
            egui::CornerRadius::same(3)
        );
        assert_eq!(style.visuals.window_shadow.blur, 14);
        assert_eq!(
            style.visuals.selection.bg_fill,
            if theme == egui::Theme::Dark {
                rgb(0x6C, 0xA8, 0xF0)
            } else {
                rgb(0x00, 0x5A, 0x9E)
            }
        );
    }
    assert_eq!(&theme::SEGOE_SANS_FONT[..4], &[0, 1, 0, 0]);
    assert_eq!(&theme::SEGOE_MONO_FONT[..4], &[0, 1, 0, 0]);
}

#[test]
fn switching_the_theme_applies_its_palette_in_the_selected_mode() {
    for (theme, mode, expected_fill, expected_selection) in [
        (
            ThemeId::HighContrast,
            ThemeMode::Light,
            egui::Color32::WHITE,
            egui::Color32::BLACK,
        ),
        (
            ThemeId::AccentBlue,
            ThemeMode::Dark,
            rgb(0x0F, 0x17, 0x2A),
            rgb(0x1D, 0x4E, 0xD8),
        ),
    ] {
        let mut harness = state_harness(app());
        harness.run();
        harness
            .state_mut()
            .dispatch(Command::SetTheme { theme, mode });
        harness.run();
        assert_eq!(harness.state().theme, theme);
        assert_eq!(harness.state().theme_mode, mode);
        let active = if mode == ThemeMode::Dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        let style = harness.ctx.style_of(active);
        assert_eq!(
            style.visuals.panel_fill, expected_fill,
            "{theme:?} {mode:?}"
        );
        assert_eq!(
            style.visuals.selection.bg_fill, expected_selection,
            "{theme:?} {mode:?}"
        );
        assert_eq!(
            harness.ctx.options(|options| options.theme_preference),
            mode.preference()
        );
    }
}

#[test]
fn the_mode_override_wins_over_the_system_theme() {
    let automatic = render_with_system_theme(&mut app(), egui::Theme::Dark);
    assert_eq!(automatic.theme(), egui::Theme::Dark);
    assert_eq!(
        automatic.global_style().visuals.selection.bg_fill,
        rgb(0x6C, 0xA8, 0xF0)
    );

    let mut forced_light = app();
    forced_light.theme_mode = ThemeMode::Light;
    let light = render_with_system_theme(&mut forced_light, egui::Theme::Dark);
    assert_eq!(light.theme(), egui::Theme::Light);
    assert_eq!(
        light.global_style().visuals.selection.bg_fill,
        rgb(0x00, 0x5A, 0x9E)
    );

    let mut forced_dark = app();
    forced_dark.theme_mode = ThemeMode::Dark;
    let dark = render_with_system_theme(&mut forced_dark, egui::Theme::Light);
    assert_eq!(dark.theme(), egui::Theme::Dark);
    assert_eq!(
        dark.global_style().visuals.selection.bg_fill,
        rgb(0x6C, 0xA8, 0xF0)
    );
}

#[test]
fn switching_to_the_classic_theme_applies_the_win32_classic_palette() {
    let mut app = app();
    app.theme = ThemeId::Classic;
    let ctx = egui::Context::default();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(500.0, 400.0),
        )),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| app.render(ui));
    output.textures_delta.clear();
    let style = ctx.style_of(egui::Theme::Light);
    assert_eq!(style.visuals.panel_fill, theme::FACE);
    assert_eq!(style.visuals.window_fill, theme::FACE);
    assert_eq!(style.visuals.faint_bg_color, rgb(0xC8, 0xC8, 0xC8));
    assert_eq!(style.visuals.extreme_bg_color, theme::WHITE);
    assert_eq!(style.visuals.selection.bg_fill, theme::NAVY);
    assert_eq!(style.visuals.selection.stroke.color, theme::WHITE);
    assert_eq!(style.visuals.widgets.inactive.fg_stroke.color, theme::DARK);
    assert_eq!(style.visuals.window_corner_radius, egui::CornerRadius::ZERO);
    assert_eq!(style.visuals.widgets.inactive.weak_bg_fill, theme::FACE);
    let dark = ctx.style_of(egui::Theme::Dark);
    assert_eq!(dark.visuals.panel_fill, rgb(0x2B, 0x2B, 0x2B));
    assert_eq!(dark.visuals.selection.bg_fill, rgb(0x10, 0x3A, 0x8C));
}

#[test]
fn the_classic_theme_paints_bevel_seams_and_the_default_does_not() {
    let paint = |theme_id: ThemeId| {
        let mut app = app();
        app.theme = theme_id;
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(500.0, 400.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| app.render(ui));
        output.textures_delta.clear();
        output.shapes
    };
    let horizontal_seam = |shapes: &[egui::epaint::ClippedShape], color: egui::Color32| -> bool {
        shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, stroke } => {
                stroke.color == color && points[0].y == points[1].y && points[0].y < 60.0
            }
            _ => false,
        })
    };
    let vertical_seam = |shapes: &[egui::epaint::ClippedShape], color: egui::Color32| -> bool {
        shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, stroke } => {
                stroke.color == color
                    && ((points[0].x == points[1].x && points[0].y > 20.0 && points[0].y < 140.0)
                        || (points[0].y == points[1].y
                            && points[0].y > 20.0
                            && points[0].y < 140.0))
            }
            _ => false,
        })
    };
    let classic = paint(ThemeId::Classic);
    assert!(
        horizontal_seam(&classic, theme::WHITE),
        "classic menubar raised bevel must paint a white horizontal seam"
    );
    assert!(
        horizontal_seam(&classic, theme::SHADOW),
        "classic menubar raised bevel must paint a shadow horizontal seam"
    );
    assert!(
        vertical_seam(&classic, theme::SHADOW),
        "classic toolbar buttons must paint a shadow bevel seam"
    );
    let segoe = paint(ThemeId::Segoe);
    assert!(
        !horizontal_seam(&segoe, theme::WHITE) && !horizontal_seam(&segoe, theme::SHADOW),
        "the default theme must not paint bevel seams on the menu bar"
    );
    assert!(
        !vertical_seam(&segoe, theme::SHADOW),
        "the default theme must not paint bevel seams on the toolbar"
    );
}

#[test]
fn switching_back_to_the_default_theme_restores_the_segoe_visuals() {
    let mut harness = state_harness({
        let mut app = app();
        app.theme = ThemeId::Classic;
        app
    });
    harness.run();
    harness.state_mut().dispatch(Command::SetTheme {
        theme: ThemeId::Segoe,
        mode: ThemeMode::Automatic,
    });
    harness.run();
    assert_eq!(
        harness.ctx.options(|options| options.theme_preference),
        egui::ThemePreference::System
    );
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let visuals = harness.ctx.style_of(theme).visuals.clone();
        let expected = theme::style(ThemeId::Segoe, theme).visuals;
        assert_eq!(visuals.panel_fill, expected.panel_fill);
        assert_eq!(visuals.window_fill, expected.window_fill);
        assert_eq!(visuals.selection.bg_fill, expected.selection.bg_fill);
        assert_eq!(visuals.widgets.inactive, expected.widgets.inactive);
    }
}

#[test]
fn every_registered_theme_applies_both_palette_pairs_and_every_mode() {
    assert_eq!(ThemeId::default(), ThemeId::Segoe);
    assert_eq!(ThemeMode::default(), ThemeMode::Automatic);
    assert_eq!(ThemeId::ALL.len(), 10, "the registry lists every theme");
    assert_eq!(ThemeMode::ALL.len(), 3, "the registry lists every mode");
    for theme in ThemeId::ALL {
        for mode in ThemeMode::ALL {
            let ctx = egui::Context::default();
            theme::apply(&ctx, theme, mode);
            for variant in [egui::Theme::Light, egui::Theme::Dark] {
                let applied = ctx.style_of(variant);
                let expected = theme::style(theme, variant);
                assert_eq!(applied.visuals, expected.visuals, "{theme:?} {variant:?}");
                assert_eq!(applied.spacing, expected.spacing, "{theme:?} {variant:?}");
            }
            assert_eq!(
                ctx.options(|options| options.theme_preference),
                mode.preference(),
                "{theme:?} {mode:?}"
            );
            assert_eq!(
                theme::bevels_enabled(&ctx),
                theme.bevels(),
                "{theme:?} {mode:?}"
            );
        }
    }
}

fn open_theme_submenu(harness: &mut Harness<'static, App>) {
    open_top_menu(harness, "View");
    harness.root().get_by_label("Theme").scroll_to_me();
    harness.run();
    harness.root().get_by_label("Theme").click();
    harness.run();
    harness.run();
}

fn open_mode_submenu(harness: &mut Harness<'static, App>) {
    open_top_menu(harness, "View");
    harness.root().get_by_label("Mode").scroll_to_me();
    harness.run();
    harness.root().get_by_label("Mode").click();
    harness.run();
    harness.run();
}

#[test]
fn view_theme_and_mode_submenus_check_the_current_theme_and_mode() {
    let mut harness = tall_harness(app());
    harness.run();
    open_theme_submenu(&mut harness);
    for theme in ThemeId::ALL {
        let label = theme.label().text(Locale::En);
        let node = harness.root().get_by_label(label);
        assert_eq!(
            node.accesskit_node().toggled(),
            Some(if theme == ThemeId::Segoe {
                Toggled::True
            } else {
                Toggled::False
            }),
            "{label} must show whether it is the current theme"
        );
    }
    press_key(&mut harness, egui::Key::Escape);
    harness.run();
    open_mode_submenu(&mut harness);
    for mode in ThemeMode::ALL {
        let label = mode.label().text(Locale::En);
        let node = harness.root().get_by_label(label);
        assert_eq!(
            node.accesskit_node().toggled(),
            Some(if mode == ThemeMode::Automatic {
                Toggled::True
            } else {
                Toggled::False
            }),
            "{label} must show whether it is the current mode"
        );
    }
}

#[test]
fn view_theme_and_mode_entries_dispatch_the_selected_pair() {
    let mut harness = tall_harness(app());
    harness.run();
    open_theme_submenu(&mut harness);
    click_menu_entry(&mut harness, Str::ThemeHighContrast.text(Locale::En));
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetTheme {
            theme: ThemeId::HighContrast,
            mode: ThemeMode::Automatic,
        })
    );
    assert_eq!(harness.state().theme, ThemeId::HighContrast);
    assert_eq!(harness.state().theme_mode, ThemeMode::Automatic);

    open_mode_submenu(&mut harness);
    click_menu_entry(&mut harness, Str::ThemeDark.text(Locale::En));
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SetTheme {
            theme: ThemeId::HighContrast,
            mode: ThemeMode::Dark,
        })
    );
    assert_eq!(harness.state().theme, ThemeId::HighContrast);
    assert_eq!(harness.state().theme_mode, ThemeMode::Dark);
    let style = harness.ctx.style_of(egui::Theme::Dark);
    assert_eq!(style.visuals.panel_fill, egui::Color32::BLACK);
    assert_eq!(style.visuals.selection.bg_fill, rgb(0xFF, 0xFF, 0x00));
}

#[test]
fn status_strip_keeps_the_upstream_part_boundaries_in_every_theme() {
    let mut harness = state_harness(app());
    harness.run();
    harness.root().get_by_label("hello.txt").click();
    harness.run();
    harness
        .root()
        .get_by_label("dir/nested.txt")
        .click_modifiers(egui::Modifiers::CTRL);
    harness.run();
    for theme in ThemeId::ALL {
        harness.state_mut().dispatch(Command::SetTheme {
            theme,
            mode: ThemeMode::Light,
        });
        harness.run();
        harness.run();
        let count = status_label_rect(&harness, "2 / 7 object(s) selected");
        let total = status_label_rect(&harness, "30");
        let focused = status_label_rect(&harness, "7");
        let date = status_label_rect(&harness, "2026-12-08 10:56");
        let left = count.min.x;
        for (rect, boundary) in [
            (count, 0.0),
            (total, 220.0),
            (focused, 320.0),
            (date, 420.0),
        ] {
            assert!(
                (rect.min.x - left - boundary).abs() < 2.0,
                "{theme:?} status part at {boundary}: {rect:?}"
            );
        }
    }
}

#[test]
fn directory_argument_opens_the_panel_browser() {
    let tree = TempTree::new("t47-dir");
    std::fs::write(tree.path().join("alpha.txt"), b"a").expect("write alpha");
    std::fs::write(tree.path().join("beta.log"), b"b").expect("write beta");
    std::fs::create_dir_all(tree.path().join("sub")).expect("create sub");
    std::fs::write(tree.path().join("sub").join("inner.txt"), b"i").expect("write inner");
    let start = tree.path().display().to_string();
    let mut harness = state_harness(App::new(Some(start.clone())));
    wait_for(&mut harness, |app| {
        app.panels[0].listed_once && app.panels[0].list_rx.is_none()
    });
    let names: Vec<&str> = harness.state().panels[0]
        .entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert!(names.contains(&"alpha.txt"), "names: {names:?}");
    assert!(names.contains(&"beta.log"), "names: {names:?}");
    assert!(names.contains(&"sub"), "names: {names:?}");
    harness.root().get_by_label_contains("alpha.txt");
    harness.state_mut().dispatch(Command::NavigatePanel {
        panel: 0,
        path: tree.path().join("sub").display().to_string(),
    });
    wait_for(&mut harness, |app| {
        app.panels[0].list_rx.is_none()
            && app.panels[0]
                .entries
                .iter()
                .any(|entry| entry.name == "inner.txt")
    });
    harness.state_mut().dispatch(Command::NavigatePanel {
        panel: 0,
        path: start,
    });
    wait_for(&mut harness, |app| {
        app.panels[0].list_rx.is_none()
            && app.panels[0]
                .entries
                .iter()
                .any(|entry| entry.name == "alpha.txt")
    });
}

#[test]
fn archive_candidate_argument_still_opens_the_archive_view() {
    let archive = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/sample.7z"
    );
    let mut harness = state_harness(App::new(Some(archive.to_owned())));
    wait_for(&mut harness, |app| !app.entries.is_empty());
    harness.root().get_by_label_contains("hello.txt");
}

#[test]
fn nonexistent_path_argument_keeps_the_error_banner() {
    let missing = std::env::temp_dir().join("sevenz-fm-ui-t47-missing");
    let _ = std::fs::remove_file(&missing);
    let missing = missing.display().to_string();
    let mut harness = state_harness(App::new(Some(missing.clone())));
    wait_for(&mut harness, |app| {
        app.entries.is_empty() && app.error.is_some()
    });
}

fn structural_shapes(app: &mut App, size: [f32; 2]) -> Vec<egui::epaint::ClippedShape> {
    let ctx = egui::Context::default();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(size[0], size[1]),
        )),
        system_theme: Some(egui::Theme::Light),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| app.render(ui));
    let shapes = std::mem::take(&mut output.shapes);
    output.textures_delta.clear();
    shapes
}

fn selected_panel_app() -> App {
    let mut app = default_panel_app();
    app.panel_count = 1;
    app.panels[0].path = fake_path(&["root", "arc.7z", "bundle"]);
    app.panels[0].address_input = app.panels[0].path.clone();
    app.panels[0].entries = root_entries();
    app.panels[0].listed_once = true;
    app.panels[0]
        .selection
        .selected
        .insert("alpha.txt".to_owned());
    app
}

#[test]
fn segoe_leads_the_theme_registry_and_the_view_theme_menu() {
    assert_eq!(ThemeId::ALL[0], ThemeId::Segoe);
    let mut harness = tall_harness(app());
    harness.run();
    open_theme_submenu(&mut harness);
    let mut entries: Vec<(f32, String)> = ThemeId::ALL
        .iter()
        .map(|theme| {
            let label = theme.label().text(Locale::En);
            let rect = harness.root().get_by_label(label).rect();
            (rect.min.y, label.to_owned())
        })
        .collect();
    entries.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(
        entries.first().map(|entry| entry.1.as_str()),
        Some(ThemeId::Segoe.label().text(Locale::En))
    );
}

#[test]
fn only_the_approved_themes_raise_window_and_popup_shadows() {
    for theme in ThemeId::ALL {
        for variant in [egui::Theme::Light, egui::Theme::Dark] {
            let visuals = theme::style(theme, variant).visuals;
            let shadowless = matches!(
                theme,
                ThemeId::Classic | ThemeId::FlatMinimal | ThemeId::Compact | ThemeId::HighContrast
            );
            assert_eq!(
                visuals.window_shadow,
                if shadowless {
                    egui::Shadow::NONE
                } else {
                    visuals.window_shadow
                },
                "{theme:?} {variant:?} window elevation"
            );
            assert_eq!(
                visuals.popup_shadow,
                if shadowless {
                    egui::Shadow::NONE
                } else {
                    visuals.popup_shadow
                },
                "{theme:?} {variant:?} popup elevation"
            );
            if shadowless {
                assert_eq!(visuals.window_shadow.blur, 0, "{theme:?}");
                assert_eq!(visuals.popup_shadow.blur, 0, "{theme:?}");
            } else {
                assert!(visuals.window_shadow.blur > 0, "{theme:?}");
                assert!(visuals.popup_shadow.blur > 0, "{theme:?}");
            }
        }
    }
}

#[test]
fn selected_rows_paint_full_width_bands_with_contrast_text() {
    let mut app = selected_panel_app();
    app.view_options.show_grid = true;
    let shapes = structural_shapes(&mut app, [900.0, 600.0]);
    let fill = rgb(0x00, 0x5A, 0x9E);
    let band = shapes.iter().any(|clipped| {
        matches!(
            &clipped.shape,
            egui::Shape::Rect(shape)
                if shape.fill == fill && shape.rect.width() > 300.0 && shape.rect.height() > 8.0
        )
    });
    assert!(
        band,
        "the selected row must paint a band across every column"
    );
    let contrast = shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Text(shape) if shape.fallback_color == egui::Color32::WHITE)
    });
    assert!(
        contrast,
        "the band must re-render cell text in the contrast color"
    );
    let separator = shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::LineSegment { stroke, .. } if stroke.color == rgb(0xE6, 0xE6, 0xE6))
    });
    assert!(separator, "rows must carry per-theme separators");
}

#[test]
fn structural_borders_wrap_the_menu_panel_and_status_cells() {
    let mut app = selected_panel_app();
    app.status = Some("done".to_owned());
    let shapes = structural_shapes(&mut app, [900.0, 600.0]);
    let line = rgb(0xCE, 0xCE, 0xCE);
    let bordered = shapes.iter().any(|clipped| match &clipped.shape {
        egui::Shape::LineSegment { stroke, .. } => stroke.color == line,
        egui::Shape::Path(path) => path.stroke.color == egui::epaint::ColorMode::Solid(line),
        egui::Shape::Rect(shape) => shape.stroke.color == line,
        _ => false,
    });
    assert!(
        bordered,
        "non-bevel themes must paint their hairline borders"
    );
    let classic = structural_shapes(
        &mut {
            let mut app = selected_panel_app();
            app.theme = ThemeId::Classic;
            app
        },
        [900.0, 600.0],
    );
    assert!(
        classic.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::LineSegment { stroke, .. } if stroke.color == theme::WHITE)
        }),
        "classic must keep its raised bevel seams"
    );
}

#[test]
fn navigation_controls_have_no_boxes_and_the_address_band_keeps_its_edges() {
    let mut app = selected_panel_app();
    let shapes = structural_shapes(&mut app, [900.0, 600.0]);
    let field = shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape.stroke.width == 0.0
                    && shape.rect.width() > 500.0
                    && (18.0..=24.0).contains(&shape.rect.height())
                    && shape.rect.min.y > 60.0
                    && shape.rect.min.y < 160.0 =>
            {
                Some(shape)
            }
            _ => None,
        })
        .expect("the editable address field must paint its surface");
    assert_eq!(
        field.fill,
        egui::Color32::TRANSPARENT,
        "the address field must not keep egui's dark edit background"
    );
    assert_eq!(
        field.corner_radius,
        egui::CornerRadius::ZERO,
        "the address field must be flat, not rounded"
    );
    let field = field.rect;
    let boxed = shapes.iter().any(|clipped| match &clipped.shape {
        egui::Shape::Rect(shape) if shape.stroke.width > 0.0 => {
            let rect = shape.rect;
            rect.height() <= 40.0
                && rect.min.y >= field.min.y - 5.0
                && rect.max.y <= field.max.y + 5.0
                && rect.min.x >= field.min.x - 60.0
                && rect.max.x <= field.max.x + 40.0
        }
        _ => false,
    });
    assert!(
        !boxed,
        "the path field, up arrow and dropdown must not be boxed"
    );
    assert!(
        !shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if shape.stroke.width > 0.0 => {
                shape.rect.height() > 200.0 && shape.rect.contains(field.center())
            }
            _ => false,
        }),
        "the file-browsing surface must not be framed"
    );
    let edge = shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::LineSegment { points, .. }
            if (points[0].y - points[1].y).abs() < 0.5
                && points[0].y > field.max.y
                && points[0].y < field.max.y + 15.0
                && (points[0].x - points[1].x).abs() > 500.0)
    });
    assert!(edge, "the flat address band must keep its horizontal edge");
}

#[test]
fn the_navigation_sidebar_and_address_path_render_in_the_panel() {
    let mut harness = state_harness(selected_panel_app());
    harness.run();
    tree_on(&mut harness);
    let root = harness.root();
    for section in [
        Str::SidebarArchive.text(Locale::En),
        Str::SidebarBookmarks.text(Locale::En),
        Str::SidebarFilesystem.text(Locale::En),
        Str::SidebarHistory.text(Locale::En),
        Str::SidebarOpen.text(Locale::En),
    ] {
        root.get_by_label(section);
    }
    let mut harness = sized_harness([900.0, 600.0], selected_panel_app());
    harness.input_mut().system_theme = Some(egui::Theme::Light);
    harness.run();
    let path = fake_path(&["root", "arc.7z", "bundle"]);
    path_lives_in_one_address_row(&harness, &path);
    harness
        .root()
        .get_by_label(Str::PathDropdown.text(Locale::En))
        .click();
    harness.run();
    for entry in [
        "/fake".to_owned(),
        fake_path(&["root"]),
        fake_path(&["root", "arc.7z"]),
        path,
    ] {
        harness.root().get_by_label(&entry);
    }
}

#[test]
fn toolbar_is_one_compact_row_with_icon_above_label_and_no_per_button_boxes_parity_cfg_toolbar_spacing()
 {
    let mut harness = state_harness(app());
    harness.run();
    let root = harness.root();
    let rects: Vec<_> = ["Add", "Extract", "Test", "Copy", "Move", "Delete", "Info"]
        .iter()
        .map(|label| root.get_by_label(label).rect())
        .collect();
    for rect in &rects {
        assert!(
            (36.0..=44.0).contains(&rect.height()),
            "upstream's toolbar is one ~40px row; got {rect:?}"
        );
    }
    let gaps: Vec<f32> = rects
        .windows(2)
        .map(|pair| pair[1].min.x - pair[0].max.x)
        .collect();
    for gap in &gaps {
        assert!((6.0..=10.0).contains(gap), "uniform toolbar gap {gap}");
        assert!(
            (gaps[0] - gap).abs() < 0.5,
            "all seven buttons share one spacing, no group gap: {gaps:?}"
        );
    }
    let shapes = &harness.output().shapes;
    let per_button_box = shapes.iter().any(|clipped| {
        if let egui::Shape::Rect(shape) = &clipped.shape {
            shape.fill_texture_id() == egui::TextureId::default()
                && shape.rect.width() > 0.0
                && shape.rect.width() < rects[0].width() * 2.0
                && shape.rect.min.y > 35.0
                && shape.rect.max.y < 90.0
                && rects.iter().any(|rect| rect.intersects(shape.rect))
        } else {
            false
        }
    });
    assert!(
        !per_button_box,
        "toolbar buttons must have no padded/bevelled boxes"
    );
    let mesh_rect = |mesh: &egui::Mesh| -> Option<egui::Rect> {
        if mesh.vertices.is_empty() {
            return None;
        }
        let (min_x, max_x, min_y, max_y) = mesh.vertices.iter().fold(
            (
                f32::INFINITY,
                f32::NEG_INFINITY,
                f32::INFINITY,
                f32::NEG_INFINITY,
            ),
            |(min_x, max_x, min_y, max_y), v| {
                (
                    min_x.min(v.pos.x),
                    max_x.max(v.pos.x),
                    min_y.min(v.pos.y),
                    max_y.max(v.pos.y),
                )
            },
        );
        Some(egui::Rect::from_min_max(
            egui::pos2(min_x, min_y),
            egui::pos2(max_x, max_y),
        ))
    };
    let icon = shapes.iter().find_map(|clipped| {
        let rect = match &clipped.shape {
            egui::Shape::Mesh(mesh) => mesh_rect(mesh)?,
            egui::Shape::Rect(shape) if shape.fill_texture_id() != egui::TextureId::default() => {
                shape.rect
            }
            _ => return None,
        };
        rects
            .iter()
            .any(|button| button.contains(rect.center()))
            .then_some(rect)
    });
    let icon = icon.expect("each toolbar button paints its 24x24 bitmap");
    assert!(
        (23.0..=25.0).contains(&icon.width()),
        "the standard button bitmap stays 24x24: {icon:?}"
    );
    let label_below = shapes.iter().any(|clipped| {
        if let egui::Shape::Text(shape) = &clipped.shape {
            rects
                .iter()
                .any(|rect| rect.contains(shape.pos) && shape.pos.y > icon.max.y)
        } else {
            false
        }
    });
    assert!(label_below, "the caption must sit below the icon");
}

#[test]
fn toolbar_button_feedback_appears_only_on_hover() {
    let mut harness = state_harness(app());
    harness.run();
    let rect = harness.root().get_by_label("Extract").rect();
    let button_fill = |harness: &Harness<'static, App>| {
        harness.output().shapes.iter().any(|clipped| {
            if let egui::Shape::Rect(shape) = &clipped.shape {
                shape.fill_texture_id() == egui::TextureId::default()
                    && shape.rect.width() > 0.0
                    && shape.rect.width() <= rect.width()
                    && rect.contains(shape.rect.center())
            } else {
                false
            }
        })
    };
    assert!(!button_fill(&harness), "a resting button has no box");
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(rect.center()));
    harness.run();
    assert!(
        button_fill(&harness),
        "hovering paints the button feedback only, without changing layout"
    );
    assert_eq!(harness.root().get_by_label("Extract").rect(), rect);
}

#[test]
fn toolbar_row_stays_compact_in_every_theme() {
    for theme in ThemeId::ALL {
        let mut harness = state_harness({
            let mut app = app();
            app.theme = theme;
            app
        });
        harness.run();
        let rect = harness.root().get_by_label("Extract").rect();
        assert!(
            (30.0..=46.0).contains(&rect.height()),
            "{theme:?} must not inflate the toolbar row with a frame: {rect:?}"
        );
    }
}

fn panel_harness_at(size: [f32; 2]) -> Harness<'static, App> {
    let mut app = default_panel_app();
    app.panel_count = 1;
    listed_panel_harness(size, app)
}

fn icon_mode_harness(mode: ViewMode) -> Harness<'static, App> {
    let mut app = default_panel_app();
    app.panel_count = 1;
    app.panels[0].view_mode = mode;
    listed_panel_harness([1280.0, 800.0], app)
}

fn row_glyph_rects(
    harness: &Harness<'static, App>,
    row: egui::Rect,
    label: &str,
) -> Vec<egui::Rect> {
    harness
        .root()
        .query_all_by_role_and_label(Role::Image, label)
        .map(|node| node.rect())
        .filter(|icon| row.contains(icon.center()))
        .collect()
}

fn row_text_shape<'a>(
    harness: &'a Harness<'static, App>,
    row: egui::Rect,
    name: &str,
) -> &'a egui::epaint::TextShape {
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) => Some(shape),
            _ => None,
        })
        .find(|shape| shape.galley.job.text == name && row.contains(shape.pos))
        .unwrap_or_else(|| panic!("{name} must render its label inside {row:?}"))
}

#[test]
fn icon_rows_keep_selection_and_context_menu_paths() {
    for mode in [ViewMode::LargeIcons, ViewMode::SmallIcons, ViewMode::List] {
        let mut harness = icon_mode_harness(mode);
        let row = harness.root().get_by_label("sub").rect();
        let glyph = harness
            .root()
            .query_all_by_role_and_label(Role::Image, "folder icon")
            .find(|node| row.contains(node.rect().center()))
            .unwrap_or_else(|| panic!("{mode:?} must expose the folder glyph"))
            .rect();
        harness
            .root()
            .query_all_by_role_and_label(Role::Image, "folder icon")
            .find(|node| node.rect() == glyph)
            .expect("the glyph must remain clickable")
            .click();
        harness.run();
        assert!(
            harness.state().panels[0].selection.selected.contains("sub"),
            "clicking the glyph must select its row in {mode:?}"
        );
        let menu_entries = harness.root().query_all_by_label("Copy To…").count();
        right_click_row(&mut harness, "sub");
        assert!(
            harness.root().query_all_by_label("Copy To…").count() > menu_entries,
            "the row context menu must still open in {mode:?}"
        );
    }
}

#[test]
fn large_icon_rows_paint_a_large_glyph_above_the_label() {
    let harness = icon_mode_harness(ViewMode::LargeIcons);
    for name in ["sub", "zdir", "alpha.txt", "beta.txt", "middle.txt"] {
        let row = harness.root().get_by_label(name).rect();
        assert!(
            (row.width() - 80.0).abs() <= 0.5 && (row.height() - 80.0).abs() <= 0.5,
            "the 80px large-icon cell must stay intact: {row:?}"
        );
        let label = if name.ends_with(".txt") {
            "document icon"
        } else {
            "folder icon"
        };
        let glyphs = row_glyph_rects(&harness, row, label);
        assert_eq!(glyphs.len(), 1, "{name} must paint one {label}: {glyphs:?}");
        let glyph = glyphs[0];
        assert!(
            (glyph.width() - 32.0).abs() <= 0.5 && (glyph.height() - 32.0).abs() <= 0.5,
            "the large-icon glyph must be 32px: {glyph:?}"
        );
        assert!(
            glyph.min.x >= row.min.x && glyph.max.x <= row.max.x && glyph.min.y >= row.min.y,
            "the glyph must sit inside the cell: {glyph:?} {row:?}"
        );
        let text = row_text_shape(&harness, row, name);
        assert!(
            text.pos.y >= glyph.max.y + 2.0 && text.pos.y + text.galley.rect.height() <= row.max.y,
            "the label must sit below the glyph without overlap: {glyph:?} {text:?}"
        );
        assert!(
            text.pos.x >= row.min.x - 0.5
                && text.pos.x + text.galley.rect.width() <= row.max.x + 0.5,
            "the label must fit the 80px cell: {name} {row:?}"
        );
    }
}

#[test]
fn small_icon_rows_paint_a_small_glyph_above_the_label() {
    let harness = icon_mode_harness(ViewMode::SmallIcons);
    for name in ["sub", "zdir", "alpha.txt", "beta.txt", "middle.txt"] {
        let row = harness.root().get_by_label(name).rect();
        assert!(
            (40.0..=54.0).contains(&row.width()) && (40.0..=54.0).contains(&row.height()),
            "the 44px small-icon cell must stay intact: {row:?}"
        );
        let label = if name.ends_with(".txt") {
            "document icon"
        } else {
            "folder icon"
        };
        let glyphs = row_glyph_rects(&harness, row, label);
        assert_eq!(glyphs.len(), 1, "{name} must paint one {label}: {glyphs:?}");
        let glyph = glyphs[0];
        assert!(
            (glyph.width() - 16.0).abs() <= 0.5 && (glyph.height() - 16.0).abs() <= 0.5,
            "the small-icon glyph must stay 16px: {glyph:?}"
        );
        assert!(
            glyph.min.x >= row.min.x && glyph.max.x <= row.max.x && glyph.min.y >= row.min.y,
            "the glyph must sit inside the cell: {glyph:?} {row:?}"
        );
        let text = row_text_shape(&harness, row, name);
        assert!(
            text.pos.y >= glyph.max.y + 2.0 && text.pos.y + text.galley.rect.height() <= row.max.y,
            "the label must sit below the glyph without overlap: {glyph:?} {text:?}"
        );
        assert!(
            text.pos.x >= row.min.x - 0.5
                && text.pos.x + text.galley.rect.width() <= row.max.x + 0.5,
            "the label must fit the 44px cell: {name} {row:?}"
        );
    }
}

#[test]
fn list_rows_paint_a_small_glyph_before_the_label() {
    let harness = icon_mode_harness(ViewMode::List);
    for name in ["sub", "zdir", "alpha.txt", "beta.txt", "middle.txt"] {
        let row = harness.root().get_by_label(name).rect();
        assert!(
            (16.0..=28.0).contains(&row.height()),
            "the list row must keep its compact cell: {row:?}"
        );
        let label = if name.ends_with(".txt") {
            "document icon"
        } else {
            "folder icon"
        };
        let glyphs = row_glyph_rects(&harness, row, label);
        assert_eq!(glyphs.len(), 1, "{name} must paint one {label}: {glyphs:?}");
        let glyph = glyphs[0];
        assert!(
            (glyph.width() - 16.0).abs() <= 0.5 && (glyph.height() - 16.0).abs() <= 0.5,
            "the list glyph must stay 16px: {glyph:?}"
        );
        assert!(
            glyph.min.x >= row.min.x && glyph.max.x <= row.min.x + 20.0,
            "the glyph must lead the name cell: {glyph:?} {row:?}"
        );
        let text = row_text_shape(&harness, row, name);
        assert!(
            (text.pos.x - row.min.x - 20.0).abs() <= 0.5 && text.pos.x >= glyph.max.x,
            "the label must start after the glyph without overlap: {glyph:?} {text:?} {row:?}"
        );
        assert!(
            (text.pos.y + text.galley.rect.height() / 2.0 - row.center().y).abs() <= 1.0,
            "the glyph and label must share the row center: {text:?} {row:?}"
        );
    }
}

#[test]
fn detail_rows_have_upstream_pitch_at_two_viewports() {
    for size in [[1000.0, 700.0], [1280.0, 800.0]] {
        let harness = panel_harness_at(size);
        let rects: Vec<egui::Rect> = ["sub", "zdir", "alpha.txt", "beta.txt", "middle.txt"]
            .iter()
            .map(|name| harness.root().get_by_label(name).rect())
            .collect();
        for pitch in rects.windows(2).map(|pair| pair[1].min.y - pair[0].min.y) {
            assert!(
                (15.0..=19.0).contains(&pitch),
                "row pitch must match upstream's 17px within 2px at {size:?}: {pitch} rects={rects:?}"
            );
        }
        assert!(
            (12.0..=18.0).contains(&rects[0].height()),
            "rows must stay legible without the old 30px padding: {:?}",
            rects[0]
        );
    }
}

fn row_bottom_separators(harness: &Harness<'static, App>, rows: &[egui::Rect]) -> usize {
    rows.iter()
        .filter(|row| {
            harness.output().shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::LineSegment { points, stroke }
                    if stroke.width == 1.0
                        && stroke.color != egui::Color32::TRANSPARENT
                        && (points[0].y - row.max.y).abs() <= 0.5
                        && (points[1].y - row.max.y).abs() <= 0.5
                        && points[0].x <= row.min.x + 1.0
                        && points[1].x >= row.max.x - 1.0)
            })
        })
        .count()
}

fn detail_grid_decorations(harness: &Harness<'static, App>) -> (usize, usize) {
    let rows: Vec<egui::Rect> = ["sub", "zdir", "alpha.txt", "beta.txt", "middle.txt"]
        .iter()
        .map(|name| harness.root().get_by_label(name).rect())
        .collect();
    let bands = rows
        .iter()
        .enumerate()
        .filter(|(index, _)| index % 2 == 1)
        .filter(|(_, row)| {
            harness.output().shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::Rect(shape)
                    if shape.fill != egui::Color32::TRANSPARENT
                        && (shape.rect.min.y - row.min.y).abs() <= 1.0
                        && (shape.rect.max.y - row.max.y).abs() <= 1.0
                        && (shape.rect.height() - row.height()).abs() <= 1.0
                        && shape.rect.width() >= row.width() - 1.0)
            })
        })
        .count();
    (bands, row_bottom_separators(harness, &rows))
}

#[test]
fn detail_grid_decorations_follow_show_grid_from_the_upstream_default() {
    let mut harness = panel_harness_at([1280.0, 800.0]);
    assert!(
        !harness.state().view_options.show_grid,
        "upstream defaults ShowGrid=false (RegistryUtils.cpp:144)"
    );
    assert_eq!(
        detail_grid_decorations(&harness),
        (0, 0),
        "the default list has neither alternating bands nor row separators"
    );
    let row_rects: Vec<egui::Rect> = ["sub", "zdir", "alpha.txt", "beta.txt", "middle.txt"]
        .iter()
        .map(|name| harness.root().get_by_label(name).rect())
        .collect();
    for pitch in row_rects
        .windows(2)
        .map(|pair| pair[1].min.y - pair[0].min.y)
    {
        assert!(
            (pitch - 17.0).abs() < 0.01,
            "upstream's pitch is 17px with a 16px icon: {pitch}"
        );
    }
    for icon in harness
        .root()
        .query_all_by_role_and_label(Role::Image, "folder icon")
    {
        assert!(
            (icon.rect().width() - 16.0).abs() <= 0.5,
            "the icon stays 16px: {:?}",
            icon.rect()
        );
    }
    harness.state_mut().dispatch(Command::SetViewOption {
        option: ViewOption::ShowGrid,
        enabled: true,
    });
    harness.run();
    assert!(harness.state().view_options.show_grid);
    let (bands, separators) = detail_grid_decorations(&harness);
    assert_eq!(bands, 2, "ShowGrid restores the alternating bands");
    assert_eq!(separators, 5, "ShowGrid restores every row separator");
    harness.state_mut().dispatch(Command::SetViewOption {
        option: ViewOption::ShowGrid,
        enabled: false,
    });
    harness.run();
    assert_eq!(
        detail_grid_decorations(&harness),
        (0, 0),
        "turning ShowGrid off removes both decorations again"
    );
}

#[test]
fn archive_rows_get_separators_only_when_show_grid_is_on() {
    let mut harness = state_harness(app());
    harness.run();
    let rows: Vec<egui::Rect> = ["dir", "empty", "hello.txt", "line1_line2.txt"]
        .iter()
        .map(|name| harness.root().get_by_label(name).rect())
        .collect();
    assert_eq!(
        row_bottom_separators(&harness, &rows),
        0,
        "the default archive list has no row separators"
    );
    harness.state_mut().dispatch(Command::SetViewOption {
        option: ViewOption::ShowGrid,
        enabled: true,
    });
    harness.run();
    assert!(
        harness.state().view_options.show_grid,
        "ShowGrid must apply to the archive list too"
    );
    assert_eq!(
        row_bottom_separators(&harness, &rows),
        rows.len(),
        "ShowGrid restores the archive row separators"
    );
}

#[test]
fn column_headers_are_flat_left_aligned_and_show_the_sort_indicator() {
    let harness = panel_harness_at([1280.0, 800.0]);
    let name = harness.root().get_by_label("Name").rect();
    let size = harness.root().get_by_label("Size").rect();
    assert!(
        name.height() <= 18.0,
        "the header row must be short like upstream: {name:?}"
    );
    let texts: Vec<&egui::epaint::TextShape> = harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) => Some(shape),
            _ => None,
        })
        .collect();
    let caption = |text: &str| {
        texts
            .iter()
            .find(|shape| shape.galley.job.text == text)
            .unwrap_or_else(|| panic!("missing {text} caption"))
    };
    assert!(
        (caption("Name").pos.x - name.min.x).abs() < 8.0,
        "Name caption must be left aligned"
    );
    assert!(
        (caption("Size").pos.x - size.min.x).abs() < 8.0,
        "Size caption must be left aligned"
    );
    let rounded = harness.output().shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Rect(shape)
            if shape.corner_radius != egui::CornerRadius::ZERO
                && name.contains(shape.rect.center())
                && shape.rect.height() <= name.height() + 2.0)
    });
    assert!(!rounded, "headers must be flat, not rounded pills");
    let separator = harness.output().shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::LineSegment { points, stroke }
            if stroke.width <= 1.0
                && (points[0].x - name.max.x).abs() < 0.75
                && (points[1].x - name.max.x).abs() < 0.75
                && points[0].y <= name.min.y + 1.0
                && points[1].y >= name.max.y - 1.0)
    });
    assert!(separator, "headers must have 1px separators");
    let indicator = harness.output().shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Path(path)
            if path.visual_bounding_rect().center().x >= name.max.x - 14.0
                && path.visual_bounding_rect().center().x <= name.max.x + 2.0
                && name.contains(path.visual_bounding_rect().center()))
    });
    assert!(indicator, "the sorted Name column must carry an indicator");
}

#[test]
fn numeric_cells_are_right_aligned_with_tabular_digits() {
    let harness = panel_harness_at([1280.0, 800.0]);
    let rows: Vec<&egui::epaint::TextShape> = harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape)
                if shape.galley.job.text == "alpha.txt" || shape.galley.job.text == "100" =>
            {
                Some(shape)
            }
            _ => None,
        })
        .collect();
    let name_text = rows
        .iter()
        .find(|shape| shape.galley.job.text == "alpha.txt")
        .expect("the Name cell must render its text");
    let size_text = rows
        .iter()
        .find(|shape| shape.galley.job.text == "100")
        .expect("the Size cell must render its text");
    let name_cell = harness.root().get_by_label("alpha.txt").rect();
    let size_cell = harness.root().get_by_label("Size").rect();
    assert!(
        (name_text.pos.x - name_cell.min.x - 20.0).abs() < 0.5,
        "the Name text must start after the 16px icon plus 2px padding: {name_text:?}"
    );
    assert!(
        (size_text.pos.x + size_text.galley.rect.width() - size_cell.max.x).abs() < 8.0,
        "the Size cell must be right aligned"
    );
    assert_eq!(
        size_text.galley.job.sections[0].format.font_id.family,
        egui::FontFamily::Monospace
    );
}

#[test]
fn detail_rows_paint_a_folder_icon_for_directories() {
    let harness = panel_harness_at([1280.0, 800.0]);
    let folder_rects: Vec<egui::Rect> = harness
        .root()
        .query_all_by_role_and_label(Role::Image, "folder icon")
        .map(|node| node.rect())
        .collect();
    assert_eq!(
        folder_rects.len(),
        2,
        "both directory rows must paint the folder icon: {folder_rects:?}"
    );
    for name in ["sub", "zdir"] {
        let row = harness.root().get_by_label(name).rect();
        assert!(
            folder_rects.iter().any(|icon| icon.min.x >= row.min.x
                && icon.max.x <= row.min.x + 20.0
                && icon.min.y >= row.min.y
                && icon.max.y <= row.max.y),
            "{name} must carry the folder icon inside its name cell: {row:?}"
        );
    }
    assert!(
        harness
            .root()
            .query_all_by_role_and_label(Role::Image, "document icon")
            .count()
            >= 3,
        "the .txt rows must not be mistaken for folders"
    );
}

#[test]
fn detail_rows_derive_file_icons_from_extensions() {
    let mut app = default_panel_app();
    app.panel_count = 1;
    app.panels[0].entries = vec![
        fs_entry("pictures", true, None, None),
        fs_entry("notes.txt", false, Some(12), None),
        fs_entry("main.rs", false, Some(12), None),
        fs_entry("photo.png", false, Some(12), None),
        fs_entry("arc.7z", false, Some(12), None),
        fs_entry("run.exe", false, Some(12), None),
        fs_entry("data.dat", false, Some(12), None),
    ];
    app.panels[0].listed_once = true;
    let mut harness = state_harness(app);
    harness.run();
    for (name, label) in [
        ("pictures", "folder icon"),
        ("notes.txt", "document icon"),
        ("main.rs", "code icon"),
        ("photo.png", "image icon"),
        ("arc.7z", "archive icon"),
        ("run.exe", "executable icon"),
        ("data.dat", "file icon"),
    ] {
        let row = harness.root().get_by_label(name).rect();
        let icons: Vec<egui::Rect> = harness
            .root()
            .query_all_by_role_and_label(Role::Image, label)
            .map(|node| node.rect())
            .collect();
        assert_eq!(
            icons.len(),
            1,
            "{name} must paint exactly one {label}: {icons:?}"
        );
        let icon = icons[0];
        assert!(
            (icon.width() - 16.0).abs() < 0.5 && (icon.height() - 16.0).abs() < 0.5,
            "{name}'s icon must be the 16px small-icon metric: {icon:?}"
        );
        assert!(
            icon.min.x >= row.min.x && icon.max.x <= row.min.x + 20.0,
            "{name}'s icon must lead its name cell: {icon:?} {row:?}"
        );
    }
}

#[test]
fn detail_rows_use_the_core_archive_candidate_set_for_archive_icons() {
    let mut app = default_panel_app();
    app.panel_count = 1;
    app.panels[0].entries = vec![
        fs_entry("movie.wim", false, Some(12), None),
        fs_entry("photo.zipx", false, Some(12), None),
        fs_entry("volume.002", false, Some(12), None),
    ];
    app.panels[0].listed_once = true;
    let mut harness = state_harness(app);
    harness.run();
    for (name, label) in [
        ("movie.wim", "archive icon"),
        ("photo.zipx", "file icon"),
        ("volume.002", "archive icon"),
    ] {
        let row = harness.root().get_by_label(name).rect();
        let icons: Vec<egui::Rect> = harness
            .root()
            .query_all_by_role_and_label(Role::Image, label)
            .map(|node| node.rect())
            .filter(|icon| {
                icon.min.x >= row.min.x
                    && icon.max.x <= row.min.x + 20.0
                    && icon.min.y >= row.min.y
                    && icon.max.y <= row.max.y
            })
            .collect();
        assert_eq!(
            icons.len(),
            1,
            "{name} must paint one {label} in its row: {icons:?}"
        );
    }
}

#[test]
fn clicking_a_row_icon_selects_that_row() {
    let mut harness = panel_harness_at([1280.0, 800.0]);
    harness
        .root()
        .query_all_by_role_and_label(Role::Image, "folder icon")
        .nth(1)
        .expect("the second directory row must expose its icon")
        .click();
    harness.run();
    assert!(
        harness.state().panels[0]
            .selection
            .selected
            .contains("zdir"),
        "the icon is part of the row's click target"
    );
}

#[test]
fn detail_icons_leave_the_row_pitch_and_numeric_columns_untouched() {
    let harness = panel_harness_at([1280.0, 800.0]);
    let names = ["sub", "zdir", "alpha.txt", "beta.txt", "middle.txt"];
    let rows: Vec<egui::Rect> = names
        .iter()
        .map(|name| harness.root().get_by_label(name).rect())
        .collect();
    for pitch in rows.windows(2).map(|pair| pair[1].min.y - pair[0].min.y) {
        assert!(
            (15.0..=19.0).contains(&pitch),
            "icons must not change the 17px row pitch: {pitch}"
        );
    }
    let texts: Vec<&egui::epaint::TextShape> = harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if names.contains(&shape.galley.job.text.as_str()) => {
                Some(shape)
            }
            _ => None,
        })
        .collect();
    for (name, row) in names.iter().zip(rows.iter()) {
        let text = texts
            .iter()
            .find(|shape| shape.galley.job.text == *name)
            .unwrap_or_else(|| panic!("missing {name} text"));
        assert!(
            (text.pos.x - row.min.x - 20.0).abs() < 0.5,
            "{name} must start 20px into the cell after its icon: {text:?}"
        );
    }
}

#[test]
fn all_seven_columns_fit_without_clipping_at_1280() {
    let harness = panel_harness_at([1280.0, 800.0]);
    let rects: Vec<egui::Rect> = [
        "Name", "Size", "Modified", "Created", "Comment", "Folders", "Files",
    ]
    .iter()
    .map(|caption| harness.root().get_by_label(caption).rect())
    .collect();
    for rect in &rects {
        assert!(
            rect.min.x >= 0.0 && rect.max.x <= 1280.0,
            "every column must fit inside the viewport: {rect:?}"
        );
    }
    assert!(
        rects[0].width() > 100.0,
        "Name must still take the remaining width: {:?}",
        rects[0]
    );
}

fn drag_between(harness: &mut Harness<'static, App>, from: egui::Pos2, to: egui::Pos2) {
    harness.hover_at(from);
    harness.step();
    harness.drag_at(from);
    harness.step();
    harness.hover_at(to);
    harness.step();
    harness.drop_at(to);
    harness.run();
}

fn double_click_at(harness: &mut Harness<'static, App>, pos: egui::Pos2) {
    for _ in 0..2 {
        harness.event(egui::Event::PointerMoved(pos));
        harness.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        harness.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        harness.step();
    }
    harness.run();
}

fn column_geometry(harness: &Harness<'static, App>, captions: &[&str]) -> Vec<(f32, f32)> {
    captions
        .iter()
        .map(|caption| {
            let rect = harness.root().get_by_label(caption).rect();
            (rect.min.x, rect.width())
        })
        .collect()
}

fn assert_shifted_with_unchanged_widths(
    before: &[(f32, f32)],
    after: &[(f32, f32)],
    delta: f32,
    context: &str,
) {
    for (index, ((x0, w0), (x1, w1))) in before.iter().zip(after).enumerate() {
        assert!(
            (w1 - w0).abs() <= 2.0,
            "{context}: column {index} width {w0} -> {w1} must stay unchanged"
        );
        assert!(
            (x1 - x0 - delta).abs() <= 2.0,
            "{context}: column {index} min.x {x0} -> {x1} must shift by {delta}"
        );
    }
}

#[test]
fn dragging_a_column_divider_shifts_later_columns_without_resizing_them() {
    let mut harness = panel_harness_at([1280.0, 800.0]);
    let name = harness.root().get_by_label("Name").rect();
    drag_between(
        &mut harness,
        egui::pos2(name.max.x, name.center().y),
        egui::pos2(name.max.x - 100.0, name.center().y),
    );
    let size_before = harness.root().get_by_label("Size").rect();
    let name_before = harness.root().get_by_label("Name").rect();
    let value_before = harness.root().get_by_label("100").rect();
    let later_before = column_geometry(
        &harness,
        &["Modified", "Created", "Comment", "Folders", "Files"],
    );
    assert!((value_before.width() - size_before.width()).abs() < 1.0);

    let divider = egui::pos2(size_before.max.x, size_before.center().y);
    drag_between(&mut harness, divider, divider + egui::vec2(40.0, 0.0));

    let size_after = harness.root().get_by_label("Size").rect();
    let value_after = harness.root().get_by_label("100").rect();
    assert!(
        (size_after.width() - size_before.width() - 40.0).abs() <= 2.0,
        "dragging the divider must widen only the column: {size_before:?} -> {size_after:?}"
    );
    assert!(
        (value_after.width() - size_after.width()).abs() < 1.0,
        "the value cells must follow the header width: {value_after:?} vs {size_after:?}"
    );
    let name_after = harness.root().get_by_label("Name").rect();
    assert!(
        (name_after.width() - name_before.width()).abs() <= 2.0,
        "a non-Name resize must leave Name alone: {name_before:?} -> {name_after:?}"
    );
    let later_after = column_geometry(
        &harness,
        &["Modified", "Created", "Comment", "Folders", "Files"],
    );
    assert_shifted_with_unchanged_widths(
        &later_before[..4],
        &later_after[..4],
        40.0,
        "after widening Size",
    );
    assert!(
        (later_after[4].1 - later_before[4].1 + 40.0).abs() <= 2.0,
        "the last column must absorb the opposite delta: {:?} -> {:?}",
        later_before[4],
        later_after[4]
    );
    assert_columns_fill_row(&harness, "after widening Size");
}

#[test]
fn double_clicking_a_divider_fits_the_longest_displayed_value() {
    let mut app = default_panel_app();
    app.panel_count = 1;
    let mut harness = Harness::builder()
        .with_size([1280.0, 800.0])
        .with_step_dt(1.0 / 120.0)
        .with_max_steps(64)
        .build_ui_state(|ui, app: &mut App| app.render(ui), app);
    harness.run();
    wait_for(&mut harness, |app| {
        app.panels[0].list_rx.is_none() && !app.panels[0].entries.is_empty()
    });
    let original = harness.root().get_by_label("Modified").rect();
    let stamp = format_time(300, TimeDisplay::Minute);
    let texts: Vec<&egui::epaint::TextShape> = harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) => Some(shape),
            _ => None,
        })
        .collect();
    let value_width = texts
        .iter()
        .find(|shape| shape.galley.job.text == stamp)
        .unwrap_or_else(|| panic!("missing {stamp} value"))
        .galley
        .rect
        .width();
    let header_width = texts
        .iter()
        .find(|shape| shape.galley.job.text == "Modified")
        .unwrap_or_else(|| panic!("missing Modified caption"))
        .galley
        .rect
        .width();
    assert!(
        value_width > header_width,
        "the value must be the widest content in the column"
    );

    let divider = egui::pos2(original.max.x, original.center().y);
    drag_between(&mut harness, divider, divider - egui::vec2(300.0, 0.0));
    let shrunk = harness.root().get_by_label("Modified").rect();
    assert!(
        shrunk.width() < 30.0,
        "the column must shrink first: {shrunk:?}"
    );

    let divider = egui::pos2(shrunk.max.x, shrunk.center().y);
    double_click_at(&mut harness, divider);
    let fitted = harness.root().get_by_label("Modified").rect();
    assert!(
        (fitted.width() - original.width()).abs() < 2.0,
        "auto-fit must restore the widest content: {shrunk:?} -> {fitted:?}, expected {original:?}"
    );
    assert!(
        fitted.width() >= value_width + 9.0 && fitted.width() < value_width + 12.0,
        "auto-fit measures the longest value, not the header: {fitted:?}, text {value_width}"
    );
}

#[test]
fn dragging_a_header_reorders_columns_but_keeps_name_first() {
    let mut harness = panel_harness_at([1280.0, 800.0]);
    let size_before = harness.root().get_by_label("Size").rect();
    let modified_before = harness.root().get_by_label("Modified").rect();
    assert!(size_before.max.x <= modified_before.min.x + 1.0);

    drag_between(&mut harness, size_before.center(), modified_before.center());

    let size_after = harness.root().get_by_label("Size").rect();
    let modified_after = harness.root().get_by_label("Modified").rect();
    assert!(
        modified_after.max.x <= size_after.min.x + 1.0,
        "dragging Size onto Modified must swap them: {size_after:?} / {modified_after:?}"
    );
    let stamp = format_time(100, TimeDisplay::Minute);
    let value = harness.root().get_by_label("100").rect();
    let date = harness.root().get_by_label(&stamp).rect();
    assert!(
        date.max.x <= value.min.x + 1.0,
        "row cells must follow the header order: {date:?} / {value:?}"
    );

    let name_before = harness.root().get_by_label("Name").rect();
    drag_between(&mut harness, name_before.center(), modified_after.center());
    let name_after = harness.root().get_by_label("Name").rect();
    let first = harness.root().get_by_label("Modified").rect();
    assert!(
        (name_after.min.x - name_before.min.x).abs() < 1.0 && name_after.max.x <= first.min.x,
        "Name must stay first: {name_before:?} -> {name_after:?}"
    );
}

fn header_captions_in_order(harness: &Harness<'static, App>) -> Vec<&'static str> {
    let mut rects: Vec<(&'static str, egui::Rect)> = [
        "Name", "Size", "Modified", "Created", "Comment", "Folders", "Files",
    ]
    .into_iter()
    .map(|caption| (caption, harness.root().get_by_label(caption).rect()))
    .collect();
    rects.sort_by(|left, right| left.1.min.x.total_cmp(&right.1.min.x));
    rects.into_iter().map(|(caption, _)| caption).collect()
}

fn assert_no_header_overlap(harness: &Harness<'static, App>, context: &str) {
    let mut rects: Vec<egui::Rect> = [
        "Name", "Size", "Modified", "Created", "Comment", "Folders", "Files",
    ]
    .into_iter()
    .map(|caption| harness.root().get_by_label(caption).rect())
    .collect();
    rects.sort_by(|left, right| left.min.x.total_cmp(&right.min.x));
    for pair in rects.windows(2) {
        assert!(
            pair[1].min.x >= pair[0].max.x - 1.0,
            "{context}: headers overlap: {rects:?}"
        );
    }
}

#[test]
fn a_header_drag_commits_on_release_and_shifts_the_intervening_columns() {
    let mut harness = panel_harness_at([1280.0, 800.0]);
    let initial = header_captions_in_order(&harness);
    assert_no_header_overlap(&harness, "before the drag");
    let size = harness.root().get_by_label("Size").rect().center();
    let created = harness.root().get_by_label("Created").rect().center();

    harness.hover_at(size);
    harness.step();
    harness.drag_at(size);
    harness.step();
    harness.hover_at(created);
    harness.step();
    harness.step();
    assert_eq!(
        header_captions_in_order(&harness),
        initial,
        "the order must not change while the header is held down"
    );
    assert_no_header_overlap(&harness, "during the drag");

    harness.drop_at(created);
    harness.run();
    let expected = vec![
        Column::Name,
        Column::Modified,
        Column::Created,
        Column::Size,
        Column::Comment,
        Column::Folders,
        Column::Files,
    ];
    let state = harness.state();
    let panel = &state.panels[0];
    assert_eq!(
        panel.fs_layout.ordered(&panel.columns.columns()),
        expected,
        "the drop must insert at the target, shifting the intervening columns and never duplicating one"
    );
    assert_eq!(
        header_captions_in_order(&harness),
        vec![
            "Name", "Modified", "Created", "Size", "Comment", "Folders", "Files"
        ],
        "the header rects must follow the committed order"
    );
    assert_no_header_overlap(&harness, "after the drop");
    let value = harness.root().get_by_label("100").rect();
    let date = harness
        .root()
        .get_by_label(&format_time(100, TimeDisplay::Minute))
        .rect();
    assert!(
        date.max.x <= value.min.x + 1.0,
        "row cells must follow the committed order: {date:?} / {value:?}"
    );
}

#[test]
fn dragging_a_header_left_shifts_the_intervening_columns_right() {
    let mut harness = panel_harness_at([1280.0, 800.0]);
    let initial = header_captions_in_order(&harness);
    let files = harness.root().get_by_label("Files").rect().center();
    let modified = harness.root().get_by_label("Modified").rect().center();

    harness.hover_at(files);
    harness.step();
    harness.drag_at(files);
    harness.step();
    harness.hover_at(modified);
    harness.step();
    harness.step();
    assert_eq!(
        header_captions_in_order(&harness),
        initial,
        "the order must not change while the header is held down"
    );
    assert_no_header_overlap(&harness, "during the leftward drag");

    harness.drop_at(modified);
    harness.run();
    let state = harness.state();
    let panel = &state.panels[0];
    assert_eq!(
        panel.fs_layout.ordered(&panel.columns.columns()),
        vec![
            Column::Name,
            Column::Size,
            Column::Files,
            Column::Modified,
            Column::Created,
            Column::Comment,
            Column::Folders,
        ],
        "a leftward drop must insert at the target and shift every intervening column right"
    );
    assert_eq!(
        header_captions_in_order(&harness),
        vec![
            "Name", "Size", "Files", "Modified", "Created", "Comment", "Folders"
        ]
    );
    assert_no_header_overlap(&harness, "after the leftward drop");
}

#[test]
fn a_resized_column_layout_survives_panel_navigation() {
    let mut harness = panel_harness_at([1280.0, 800.0]);
    wait_panel_ready(&mut harness, 0);
    let name = harness.root().get_by_label("Name").rect();
    drag_between(
        &mut harness,
        egui::pos2(name.max.x, name.center().y),
        egui::pos2(name.max.x - 100.0, name.center().y),
    );
    let before = harness.root().get_by_label("Size").rect();
    let divider = egui::pos2(before.max.x, before.center().y);
    drag_between(&mut harness, divider, divider + egui::vec2(60.0, 0.0));
    let resized = harness.root().get_by_label("Size").rect();
    assert!(resized.width() > before.width() + 40.0);

    harness.root().get_by_label("sub").click();
    harness.run();
    wait_panel_ready(&mut harness, 0);
    let inside = harness.root().get_by_label("Size").rect();
    assert!(
        (inside.width() - resized.width()).abs() < 1.0,
        "navigation must keep the column width: {resized:?} -> {inside:?}"
    );

    harness.state_mut().dispatch(Command::NavigatePanel {
        panel: 0,
        path: fake_path(&["root"]),
    });
    harness.run();
    wait_panel_ready(&mut harness, 0);
    let back = harness.root().get_by_label("Size").rect();
    assert!(
        (back.width() - resized.width()).abs() < 1.0,
        "returning must keep the column width: {resized:?} -> {back:?}"
    );
}

#[test]
fn panel_list_shows_a_visible_vertical_scrollbar() {
    let harness = panel_harness_at([1280.0, 800.0]);
    let bars: Vec<egui::Rect> = harness
        .root()
        .children_recursive()
        .filter(|node| node.accesskit_node().role() == Role::ScrollBar)
        .map(|node| node.rect())
        .collect();
    assert!(
        bars.iter().any(|rect| rect.height() > 100.0),
        "the list must expose a visible vertical scrollbar: {bars:?}"
    );
}

#[test]
fn date_and_size_cells_use_grouped_upstream_formats() {
    let stamp = sevenz_fm_core::slt_timestamp("2026-12-09 18:27:41").expect("timestamp");
    let mut app = default_panel_app();
    app.panel_count = 1;
    app.panels[0].entries = vec![fs_entry("big.bin", false, Some(2_048), Some(stamp))];
    app.panels[0].listed_once = true;
    let mut harness = state_harness(app);
    harness.run();
    harness.root().get_by_label("2 048");
    harness
        .root()
        .get_by_label(&format_time(stamp, TimeDisplay::Minute));
    assert!(
        harness
            .root()
            .query_by_label("2026-12-09 18:27:41")
            .is_none(),
        "the list must not print seconds or nanoseconds"
    );
}

#[test]
fn folder_rows_show_recursive_aggregate_sizes() {
    let tree = TempTree::new("t48-folder-size");
    std::fs::create_dir_all(tree.path().join("outer/inner")).expect("create nested folder");
    std::fs::write(tree.path().join("outer/inner/a.bin"), vec![7; 2_048])
        .expect("write nested file");
    std::fs::write(tree.path().join("outer/b.txt"), vec![3; 100]).expect("write file");
    let start = tree.path().display().to_string();
    let mut harness = state_harness(App::new(Some(start)));
    wait_for(&mut harness, |app| {
        app.panels[0].listed_once && app.panels[0].list_rx.is_none()
    });
    let folder = harness.state().panels[0]
        .entries
        .iter()
        .find(|entry| entry.name == "outer")
        .expect("folder row")
        .clone();
    assert_eq!(folder.size, Some(2_148));
    assert_eq!((folder.folders, folder.files), (Some(1), Some(2)));
    harness.run();
    harness.root().get_by_label("2 148");
}

#[test]
fn archive_panel_renders_the_nine_upstream_columns() {
    let mut app = archive_panel_app();
    app.panel_count = 1;
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    harness.state_mut().dispatch(Command::OpenPanelEntry {
        panel: 0,
        name: "arc.7z".to_owned(),
    });
    wait_for(&mut harness, |app| !app.panels[0].archives.is_empty());
    harness.run();
    for caption in [
        "Name",
        "Size",
        "Packed Size",
        "Modified",
        "Attributes",
        "CRC",
        "Encrypted",
        "Method",
        "Block",
    ] {
        assert!(
            harness.root().query_all_by_label(caption).count() > 0,
            "the mounted archive must show the {caption} column"
        );
    }
    assert!(harness.root().query_by_label("Created").is_none());
    assert!(harness.root().query_by_label("Comment").is_none());
}

#[test]
fn legacy_archive_view_renders_slt_values_in_nine_columns() {
    let mut harness = state_harness(app());
    harness.run();
    for caption in [
        "Name",
        "Size",
        "Packed Size",
        "Modified",
        "Attributes",
        "CRC",
        "Encrypted",
        "Method",
        "Block",
    ] {
        assert!(
            harness.root().query_all_by_label(caption).count() > 0,
            "the legacy archive view must show the {caption} column"
        );
    }
    for value in ["DBF51FFF", "LZMA2:12", "23"] {
        harness
            .root()
            .query_all_by_label(value)
            .next()
            .unwrap_or_else(|| panic!("the archive list must render {value}"));
    }
    harness
        .root()
        .query_all_by_label("2026-12-08 10:56")
        .next()
        .expect("the Modified cell must render minute precision");
}

fn viewport_title(harness: &Harness<'static, App>) -> Option<String> {
    let viewport = harness
        .output()
        .viewport_output
        .get(&egui::ViewportId::ROOT)?;
    viewport
        .commands
        .iter()
        .rev()
        .find_map(|command| match command {
            egui::ViewportCommand::Title(title) => Some(title.clone()),
            _ => None,
        })
}

fn title_seen_in_steps(harness: &mut Harness<'static, App>, steps: usize) -> String {
    let mut seen = None;
    for _ in 0..steps {
        harness.step();
        if let Some(title) = viewport_title(harness) {
            seen = Some(title);
        }
    }
    seen.unwrap_or_else(|| panic!("no viewport title command was emitted"))
}

#[test]
fn window_title_follows_the_focused_panel_path_after_navigation() {
    let mut harness = state_harness(panel_app());
    harness.state_mut().dispatch(Command::NavigatePanel {
        panel: 0,
        path: fake_path(&["root", "sub"]),
    });
    assert_eq!(
        title_seen_in_steps(&mut harness, 1),
        fake_path(&["root", "sub"]),
        "navigation must retitle the window to the focused panel path"
    );
}

#[test]
fn window_title_follows_focus_when_tab_switches_panels() {
    let mut harness = state_harness(panel_app());
    harness
        .state_mut()
        .dispatch(Command::FocusPanel { panel: 1 });
    assert_eq!(title_seen_in_steps(&mut harness, 1), fake_path(&["other"]));
    harness.key_down(egui::Key::Tab);
    assert_eq!(
        title_seen_in_steps(&mut harness, 1),
        fake_path(&["root"]),
        "Tab focus must retitle the window to the newly focused panel path"
    );
    harness.key_up(egui::Key::Tab);
}

#[test]
fn window_title_stays_on_the_focused_panel_when_f9_toggles_panels() {
    let mut harness = state_harness(panel_app());
    harness
        .state_mut()
        .dispatch(Command::FocusPanel { panel: 1 });
    assert_eq!(title_seen_in_steps(&mut harness, 1), fake_path(&["other"]));
    harness.key_down(egui::Key::F9);
    harness.step();
    assert!(
        viewport_title(&harness).is_none(),
        "F9 changes the panel count, not the focused panel path"
    );
    harness.key_up(egui::Key::F9);
    assert_eq!(harness.state().panel_count, 1);
}

#[test]
fn window_title_tracks_the_open_archive_and_returns_to_the_panel_on_close() {
    let mut app = panel_app();
    app.lister = Arc::new(|_, _| Ok(Vec::new()));
    let mut harness = state_harness(app);
    harness.state_mut().dispatch(Command::OpenArchive {
        path: "arc.7z".to_owned(),
    });
    assert_eq!(title_seen_in_steps(&mut harness, 1), "arc.7z");
    harness.state_mut().archive = None;
    assert_eq!(
        title_seen_in_steps(&mut harness, 1),
        fake_path(&["root"]),
        "closing the archive must restore the focused panel path"
    );
}

#[test]
fn window_title_falls_back_to_the_app_name_without_a_path() {
    let mut harness = state_harness(panel_app());
    harness.state_mut().panels[0].path.clear();
    assert_eq!(
        title_seen_in_steps(&mut harness, 1),
        "7zFM-rust",
        "no archive and no focused panel path must use the app name"
    );
}

fn list_right_edge(harness: &Harness<'static, App>) -> f32 {
    harness
        .root()
        .children_recursive()
        .find(|node| node.accesskit_node().role() == Role::ScrollBar)
        .map(|node| node.rect().max.x)
        .expect("the list must expose a vertical scrollbar")
}

fn assert_columns_fill_row(harness: &Harness<'static, App>, context: &str) {
    let captions = [
        "Name", "Size", "Modified", "Created", "Comment", "Folders", "Files",
    ];
    let rects: Vec<egui::Rect> = captions
        .iter()
        .map(|caption| harness.root().get_by_label(caption).rect())
        .collect();
    let sum: f32 = rects.iter().map(|rect| rect.width()).sum();
    let available = list_right_edge(harness) - rects[0].min.x;
    assert!(
        (sum - available).abs() <= 2.0,
        "{context}: header widths sum to {sum}, list width is {available}: {rects:?}"
    );
    let last = rects.last().expect("seven headers");
    let edge = list_right_edge(harness);
    assert!(
        (last.max.x - edge).abs() <= 2.0,
        "{context}: last column ends at {}, list right edge is {edge}: no empty band is allowed {rects:?}",
        last.max.x
    );
}

#[test]
fn resizing_any_divider_keeps_the_columns_filling_the_row() {
    for width in [1000.0, 1280.0] {
        let mut harness = panel_harness_at([width, 800.0]);
        assert_columns_fill_row(&harness, &format!("initial {width}"));
        for caption in ["Name", "Size", "Modified", "Created", "Comment", "Folders"] {
            let rect = harness.root().get_by_label(caption).rect();
            let divider = egui::pos2(rect.max.x, rect.center().y);
            drag_between(&mut harness, divider, divider + egui::vec2(40.0, 0.0));
            assert_columns_fill_row(&harness, &format!("{caption} wider at {width}"));
            let rect = harness.root().get_by_label(caption).rect();
            let divider = egui::pos2(rect.max.x, rect.center().y);
            drag_between(&mut harness, divider, divider - egui::vec2(40.0, 0.0));
            assert_columns_fill_row(&harness, &format!("{caption} narrower at {width}"));
        }
    }
}

#[test]
fn shrinking_name_shifts_later_columns_left_with_unchanged_widths() {
    let mut harness = panel_harness_at([1280.0, 800.0]);
    let name_before = harness.root().get_by_label("Name").rect().width();
    let middle_before = column_geometry(
        &harness,
        &["Size", "Modified", "Created", "Comment", "Folders"],
    );
    let files_before = harness.root().get_by_label("Files").rect().width();
    let name = harness.root().get_by_label("Name").rect();
    drag_between(
        &mut harness,
        egui::pos2(name.max.x, name.center().y),
        egui::pos2(name.max.x - 100.0, name.center().y),
    );
    let name_after = harness.root().get_by_label("Name").rect().width();
    assert!(
        (name_before - name_after - 100.0).abs() <= 2.0,
        "Name must take the full delta: {name_before} -> {name_after}"
    );
    let middle_after = column_geometry(
        &harness,
        &["Size", "Modified", "Created", "Comment", "Folders"],
    );
    assert_shifted_with_unchanged_widths(
        &middle_before,
        &middle_after,
        -100.0,
        "after shrinking Name",
    );
    let files_after = harness.root().get_by_label("Files").rect().width();
    assert!(
        (files_after - files_before - 100.0).abs() <= 2.0,
        "the last column must absorb the opposite delta: {files_before} -> {files_after}"
    );
    assert_columns_fill_row(&harness, "after dragging Name left");

    let modified_before = harness.root().get_by_label("Modified").rect().width();
    let name_now = harness.root().get_by_label("Name").rect().width();
    let size_before = harness.root().get_by_label("Size").rect().width();
    let size = harness.root().get_by_label("Size").rect();
    let later_before = column_geometry(
        &harness,
        &["Modified", "Created", "Comment", "Folders", "Files"],
    );
    drag_between(
        &mut harness,
        egui::pos2(size.max.x, size.center().y),
        egui::pos2(size.max.x + 50.0, size.center().y),
    );
    let size_after = harness.root().get_by_label("Size").rect().width();
    assert!(
        (size_after - size_before - 50.0).abs() <= 2.0,
        "only Size takes the +50 delta: {size_before} -> {size_after}"
    );
    assert!(
        (harness.root().get_by_label("Modified").rect().width() - modified_before).abs() <= 2.0
            && (harness.root().get_by_label("Name").rect().width() - name_now).abs() <= 2.0,
        "a non-Name resize must leave Modified and Name widths alone"
    );
    let later_after = column_geometry(
        &harness,
        &["Modified", "Created", "Comment", "Folders", "Files"],
    );
    assert_shifted_with_unchanged_widths(
        &later_before[..4],
        &later_after[..4],
        50.0,
        "after widening Size",
    );
    assert!(
        (later_after[4].1 - later_before[4].1 + 50.0).abs() <= 2.0,
        "the last column must absorb -50: {:?} -> {:?}",
        later_before[4],
        later_after[4]
    );
    assert_columns_fill_row(&harness, "after dragging Size right");
}

#[test]
fn growing_name_shifts_later_columns_right_with_unchanged_widths() {
    let mut harness = panel_harness_at([1280.0, 800.0]);
    let name = harness.root().get_by_label("Name").rect();
    drag_between(
        &mut harness,
        egui::pos2(name.max.x, name.center().y),
        egui::pos2(name.max.x - 200.0, name.center().y),
    );
    let name_before = harness.root().get_by_label("Name").rect().width();
    let middle_before = column_geometry(
        &harness,
        &["Size", "Modified", "Created", "Comment", "Folders"],
    );
    let files_before = harness.root().get_by_label("Files").rect().width();
    let name = harness.root().get_by_label("Name").rect();
    drag_between(
        &mut harness,
        egui::pos2(name.max.x, name.center().y),
        egui::pos2(name.max.x + 100.0, name.center().y),
    );
    let name_after = harness.root().get_by_label("Name").rect().width();
    assert!(
        (name_after - name_before - 100.0).abs() <= 2.0,
        "Name must take the full +100 delta: {name_before} -> {name_after}"
    );
    let middle_after = column_geometry(
        &harness,
        &["Size", "Modified", "Created", "Comment", "Folders"],
    );
    assert_shifted_with_unchanged_widths(
        &middle_before,
        &middle_after,
        100.0,
        "after growing Name",
    );
    let files_after = harness.root().get_by_label("Files").rect().width();
    assert!(
        (files_before - files_after - 100.0).abs() <= 2.0,
        "the last column must shrink by the Name delta: {files_before} -> {files_after}"
    );
    assert_columns_fill_row(&harness, "after dragging Name right");
}

#[test]
fn dragging_name_all_the_way_down_to_its_floor_still_fills_the_row() {
    let mut harness = panel_harness_at([1280.0, 800.0]);
    let name_before = harness.root().get_by_label("Name").rect();
    let middle_before = column_geometry(
        &harness,
        &["Size", "Modified", "Created", "Comment", "Folders"],
    );
    let files_before = harness.root().get_by_label("Files").rect().width();
    drag_between(
        &mut harness,
        egui::pos2(name_before.max.x, name_before.center().y),
        egui::pos2(name_before.max.x - 1200.0, name_before.center().y),
    );
    let shrunk = harness.root().get_by_label("Name").rect();
    assert!(
        (shrunk.width() - 60.0).abs() <= 2.0,
        "Name must reach the 60px floor on a large drag: {shrunk:?}"
    );
    let delta = shrunk.width() - name_before.width();
    let middle_after = column_geometry(
        &harness,
        &["Size", "Modified", "Created", "Comment", "Folders"],
    );
    assert_shifted_with_unchanged_widths(
        &middle_before,
        &middle_after,
        delta,
        "after a large Name drag",
    );
    let files_after = harness.root().get_by_label("Files").rect().width();
    assert!(
        (files_after - files_before + delta).abs() <= 2.0,
        "the last column absorbs the clamped Name delta: {files_before} -> {files_after}"
    );
    assert_columns_fill_row(&harness, "after a large Name drag");
}

#[test]
fn resizing_next_to_a_floored_column_shifts_later_columns_without_resizing_them() {
    let mut harness = panel_harness_at([1280.0, 800.0]);
    let name = harness.root().get_by_label("Name").rect();
    drag_between(
        &mut harness,
        egui::pos2(name.max.x, name.center().y),
        egui::pos2(name.max.x - 500.0, name.center().y),
    );
    let modified = harness.root().get_by_label("Modified").rect();
    drag_between(
        &mut harness,
        egui::pos2(modified.max.x, modified.center().y),
        egui::pos2(modified.max.x - 500.0, modified.center().y),
    );
    let modified = harness.root().get_by_label("Modified").rect();
    assert!(
        (modified.width() - 24.0).abs() <= 1.0,
        "Modified must stop at the 24px floor: {modified:?}"
    );
    let size_before = harness.root().get_by_label("Size").rect().width();
    let later_before = column_geometry(&harness, &["Created", "Comment", "Folders", "Files"]);
    let size = harness.root().get_by_label("Size").rect();
    drag_between(
        &mut harness,
        egui::pos2(size.max.x, size.center().y),
        egui::pos2(size.max.x + 60.0, size.center().y),
    );
    let size_after = harness.root().get_by_label("Size").rect().width();
    assert!(
        (size_after - size_before - 60.0).abs() <= 2.0,
        "Size must take the full +60: {size_before} -> {size_after}"
    );
    let later_after = column_geometry(&harness, &["Created", "Comment", "Folders", "Files"]);
    assert_shifted_with_unchanged_widths(
        &later_before[..3],
        &later_after[..3],
        60.0,
        "after widening Size beside a floored column",
    );
    assert!(
        (later_after[3].1 - later_before[3].1 + 60.0).abs() <= 2.0,
        "the last column absorbs -60: {:?} -> {:?}",
        later_before[3],
        later_after[3]
    );
    assert!(
        (harness.root().get_by_label("Modified").rect().width() - 24.0).abs() <= 1.0,
        "the floored column keeps its width"
    );
    assert_columns_fill_row(&harness, "after passing a floored neighbour");
}

#[test]
fn the_last_column_floor_clamps_a_name_resize() {
    let mut harness = panel_harness_at([1280.0, 800.0]);
    let files_before = harness.root().get_by_label("Files").rect().width();
    let name_before = harness.root().get_by_label("Name").rect().width();
    let middle_before = column_geometry(
        &harness,
        &["Size", "Modified", "Created", "Comment", "Folders"],
    );
    let name = harness.root().get_by_label("Name").rect();
    drag_between(
        &mut harness,
        egui::pos2(name.max.x, name.center().y),
        egui::pos2(name.max.x + 1000.0, name.center().y),
    );
    let files_after = harness.root().get_by_label("Files").rect();
    assert!(
        (files_after.width() - 24.0).abs() <= 1.0,
        "the last column must stop at its 24px floor: {files_after:?}"
    );
    let delta = files_before - files_after.width();
    let name_after = harness.root().get_by_label("Name").rect().width();
    assert!(
        (name_after - name_before - delta).abs() <= 2.0,
        "Name grows only by the absorber's spare width: {name_before} -> {name_after}"
    );
    let middle_after = column_geometry(
        &harness,
        &["Size", "Modified", "Created", "Comment", "Folders"],
    );
    assert_shifted_with_unchanged_widths(
        &middle_before,
        &middle_after,
        delta,
        "after clamping at the last column floor",
    );
    assert_columns_fill_row(&harness, "after clamping at the last column floor");
}

#[test]
fn double_clicking_a_divider_fits_only_the_hit_column_and_shifts_the_rest() {
    let mut app = default_panel_app();
    app.panel_count = 1;
    let mut harness = Harness::builder()
        .with_size([1280.0, 800.0])
        .with_step_dt(1.0 / 120.0)
        .with_max_steps(64)
        .build_ui_state(|ui, app: &mut App| app.render(ui), app);
    harness.run();
    wait_for(&mut harness, |app| {
        app.panels[0].list_rx.is_none() && !app.panels[0].entries.is_empty()
    });
    let original = harness.root().get_by_label("Modified").rect().width();
    let modified = harness.root().get_by_label("Modified").rect();
    drag_between(
        &mut harness,
        egui::pos2(modified.max.x, modified.center().y),
        egui::pos2(modified.max.x - 300.0, modified.center().y),
    );
    let shrunk = harness.root().get_by_label("Modified").rect();
    assert!(
        shrunk.width() < original - 2.0,
        "Modified must shrink before the auto-fit: {shrunk:?}"
    );
    let name_before = harness.root().get_by_label("Name").rect().width();
    let later_before = column_geometry(&harness, &["Created", "Comment", "Folders", "Files"]);
    double_click_at(&mut harness, egui::pos2(shrunk.max.x, shrunk.center().y));
    let fitted = harness.root().get_by_label("Modified").rect().width();
    assert!(
        (fitted - original).abs() <= 2.0,
        "auto-fit must restore the longest content: {shrunk:?} -> {fitted}, expected {original}"
    );
    let delta = fitted - shrunk.width();
    assert!(
        (harness.root().get_by_label("Name").rect().width() - name_before).abs() <= 2.0,
        "auto-fit must leave Name alone"
    );
    let later_after = column_geometry(&harness, &["Created", "Comment", "Folders", "Files"]);
    assert_shifted_with_unchanged_widths(
        &later_before[..3],
        &later_after[..3],
        delta,
        "after auto-fitting Modified",
    );
    assert!(
        (later_after[3].1 - later_before[3].1 + delta).abs() <= 2.0,
        "the last column absorbs the auto-fit delta: {:?} -> {:?}",
        later_before[3],
        later_after[3]
    );
    assert_columns_fill_row(&harness, "after auto-fitting Modified");
}

fn grouped_size_panel_harness(size: [f32; 2]) -> Harness<'static, App> {
    let mut app = App::new(None);
    app.fs_lister = Arc::new(|path: String| {
        Ok(match path.as_str() {
            p if p == fake_path(&["root"]) => vec![
                FsEntry {
                    folders: Some(12_345),
                    ..fs_entry("a-very-long-filename.txt", false, Some(593_804), Some(300))
                },
                FsEntry {
                    files: Some(67_890),
                    ..fs_entry("b", false, Some(801_223), Some(300))
                },
            ],
            _ => Vec::new(),
        })
    });
    app.panels[0].path = fake_path(&["root"]);
    app.panels[1].path = fake_path(&["other"]);
    app.panel_count = 1;
    let mut harness = Harness::builder()
        .with_size(size)
        .with_step_dt(1.0 / 120.0)
        .with_max_steps(64)
        .build_ui_state(|ui, app: &mut App| app.render(ui), app);
    harness.run();
    wait_for(&mut harness, |app| {
        app.panels[0].list_rx.is_none() && !app.panels[0].entries.is_empty()
    });
    harness
}

fn rendered_text<'a>(
    harness: &'a Harness<'static, App>,
    label: &str,
) -> &'a egui::epaint::TextShape {
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.job.text == label => Some(shape),
            _ => None,
        })
        .next()
        .unwrap_or_else(|| panic!("missing rendered text {label}"))
}

const COLUMN_CAPTIONS: [&str; 7] = [
    "Name", "Size", "Modified", "Created", "Comment", "Folders", "Files",
];

#[test]
fn double_click_fits_the_name_cell_to_its_longest_value_and_icon() {
    let mut harness = grouped_size_panel_harness([1280.0, 800.0]);
    let before = column_geometry(&harness, &COLUMN_CAPTIONS);
    let name = harness.root().get_by_label("Name").rect();
    double_click_at(&mut harness, egui::pos2(name.max.x, name.center().y));
    let after = column_geometry(&harness, &COLUMN_CAPTIONS);

    let text = rendered_text(&harness, "a-very-long-filename.txt");
    let width = text.galley.rect.width();
    let cell = harness.root().get_by_label("Name").rect();
    assert!(
        (cell.width() - (20.0 + width + 10.0)).abs() <= 1.0,
        "Name must fit its longest value plus the 20px icon offset: {cell:?}, text {width}"
    );
    assert!(
        cell.max.x - (text.pos.x + width) >= 2.0,
        "the fitted Name cell must not clip its longest value: {cell:?}, text ends at {}",
        text.pos.x + width
    );

    let delta = after[0].1 - before[0].1;
    assert_shifted_with_unchanged_widths(
        &before[1..6],
        &after[1..6],
        delta,
        "after auto-fitting Name",
    );
    assert!(
        (after[6].1 - before[6].1 + delta).abs() <= 2.0,
        "the last column absorbs the Name auto-fit delta: {:?} -> {:?}",
        before[6],
        after[6]
    );
    assert_columns_fill_row(&harness, "after auto-fitting Name");
}

#[test]
fn double_click_fits_a_numeric_column_to_the_rendered_value() {
    let mut harness = grouped_size_panel_harness([1280.0, 800.0]);
    let size = harness.root().get_by_label("Size").rect();
    let divider = egui::pos2(size.max.x, size.center().y);
    drag_between(&mut harness, divider, divider - egui::vec2(20.0, 0.0));
    let shrunk = harness.root().get_by_label("Size").rect();
    let before = column_geometry(&harness, &COLUMN_CAPTIONS);
    double_click_at(&mut harness, egui::pos2(shrunk.max.x, shrunk.center().y));

    let width = rendered_text(&harness, "593 804").galley.rect.width();
    let fitted = harness.root().get_by_label("Size").rect();
    assert!(
        (fitted.width() - (width + 10.0)).abs() <= 1.0,
        "Size must fit the monospace value it renders, not a proportional estimate: {shrunk:?} -> {fitted:?}, text {width}"
    );
    let after = column_geometry(&harness, &COLUMN_CAPTIONS);
    assert!(
        (after[0].1 - before[0].1).abs() <= 1.0 && (after[0].0 - before[0].0).abs() <= 1.0,
        "auto-fitting Size must leave Name alone: {:?} -> {:?}",
        before[0],
        after[0]
    );
    let delta = after[1].1 - before[1].1;
    assert_shifted_with_unchanged_widths(
        &before[2..5],
        &after[2..5],
        delta,
        "after auto-fitting Size",
    );
    assert!(
        (after[6].1 - before[6].1 + delta).abs() <= 2.0,
        "the last column absorbs the Size auto-fit delta: {:?} -> {:?}",
        before[6],
        after[6]
    );
    assert_columns_fill_row(&harness, "after auto-fitting Size");
}

#[test]
fn double_click_fits_the_last_hittable_column_exactly() {
    let mut harness = grouped_size_panel_harness([1280.0, 800.0]);
    let folders = harness.root().get_by_label("Folders").rect();
    let divider = egui::pos2(folders.max.x, folders.center().y);
    drag_between(&mut harness, divider, divider - egui::vec2(20.0, 0.0));
    let shrunk = harness.root().get_by_label("Folders").rect();
    let before = column_geometry(&harness, &COLUMN_CAPTIONS);
    double_click_at(&mut harness, egui::pos2(shrunk.max.x, shrunk.center().y));

    let width = rendered_text(&harness, "12345").galley.rect.width();
    let fitted = harness.root().get_by_label("Folders").rect();
    assert!(
        (fitted.width() - (width + 10.0)).abs() <= 1.0,
        "Folders must fit its longest count exactly: {shrunk:?} -> {fitted:?}, text {width}"
    );
    let after = column_geometry(&harness, &COLUMN_CAPTIONS);
    for (index, (previous, current)) in before[..5].iter().zip(&after[..5]).enumerate() {
        assert!(
            (current.1 - previous.1).abs() <= 1.0 && (current.0 - previous.0).abs() <= 1.0,
            "auto-fitting Folders must not move column {index}: {previous:?} -> {current:?}"
        );
    }
    let delta = after[5].1 - before[5].1;
    assert!(
        (after[6].1 - before[6].1 + delta).abs() <= 2.0,
        "the last column absorbs the Folders auto-fit delta: {:?} -> {:?}",
        before[6],
        after[6]
    );
    assert_columns_fill_row(&harness, "after auto-fitting Folders");
}

#[test]
fn auto_fit_and_reorder_keep_columns_filling_the_row() {
    let mut harness = panel_harness_at([1280.0, 800.0]);
    let name = harness.root().get_by_label("Name").rect();
    drag_between(
        &mut harness,
        egui::pos2(name.max.x, name.center().y),
        egui::pos2(name.max.x - 80.0, name.center().y),
    );
    assert_columns_fill_row(&harness, "after dragging Name");

    let modified = harness.root().get_by_label("Modified").rect();
    drag_between(
        &mut harness,
        egui::pos2(modified.max.x, modified.center().y),
        egui::pos2(modified.max.x - 300.0, modified.center().y),
    );
    let modified = harness.root().get_by_label("Modified").rect();
    double_click_at(
        &mut harness,
        egui::pos2(modified.max.x, modified.center().y),
    );
    assert_columns_fill_row(&harness, "after auto-fit");

    let size = harness.root().get_by_label("Size").rect();
    let modified = harness.root().get_by_label("Modified").rect();
    drag_between(&mut harness, size.center(), modified.center());
    assert_columns_fill_row(&harness, "after reorder");
}

#[test]
fn address_band_header_and_rows_stack_with_upstream_tight_gaps() {
    let harness = panel_harness_at([900.0, 600.0]);
    let root = harness.root();
    let toolbar = harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape.stroke.width > 0.0
                    && shape.rect.width() > 500.0
                    && shape.rect.min.y > 40.0
                    && shape.rect.max.y < 100.0 =>
            {
                Some(shape.rect)
            }
            _ => None,
        })
        .next()
        .expect("the toolbar band must keep its thin frame");
    let field = root.get_by_role_and_label(Role::Group, "path field").rect();
    let header = root.get_by_label("Name").rect();
    let rows: Vec<egui::Rect> = ["sub", "zdir", "alpha.txt", "beta.txt", "middle.txt"]
        .iter()
        .map(|name| root.get_by_label(name).rect())
        .collect();
    assert!(
        (field.height() - 22.0).abs() <= 1.0,
        "normalize against the 22px address band: {field:?}"
    );
    let top_gap = field.min.y - toolbar.max.y;
    let band_gap = header.min.y - field.max.y;
    let header_gap = rows[0].min.y - header.max.y;
    assert!(
        top_gap <= 4.0 && band_gap <= 3.0,
        "upstream's rebar and list meet at kHeaderSize (Panel.cpp:604-637); no empty band: toolbar {toolbar:?} field {field:?} header {header:?} gaps {top_gap}/{band_gap}"
    );
    assert!(
        header_gap.abs() <= 1.0,
        "the native header leads the list rows with no padding: {header:?} {:?}",
        rows[0]
    );
    for pitch in rows.windows(2).map(|pair| pair[1].min.y - pair[0].min.y) {
        assert!(
            (15.0..=17.0).contains(&pitch),
            "the tight stack must keep the 17px row pitch: {pitch}"
        );
    }
}

#[test]
fn parent_arrow_has_no_button_box_and_keeps_its_thin_divider() {
    let harness = panel_harness_at([900.0, 600.0]);
    let up = harness
        .root()
        .get_by_label(Str::AddressUp.text(Locale::En))
        .rect();
    let filled = harness.output().shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Rect(shape)
            if shape.fill != egui::Color32::TRANSPARENT
                && (14.0..=30.0).contains(&shape.rect.width())
                && (14.0..=30.0).contains(&shape.rect.height())
                && shape.rect.intersects(up))
    });
    assert!(
        !filled,
        "the parent arrow must not keep an egui button box: {up:?}"
    );
    let divider = harness.output().shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::LineSegment { points, .. }
            if (points[0].x - points[1].x).abs() < 0.5
                && points[0].x >= up.max.x - 2.0
                && points[0].x <= up.max.x + 4.0
                && points[0].y <= up.min.y + 1.0
                && points[1].y >= up.max.y - 1.0)
    });
    assert!(
        divider,
        "the parent arrow keeps a thin vertical divider: {up:?}"
    );
}

#[test]
fn header_and_rows_share_one_column_grid() {
    let harness = panel_harness_at([1280.0, 800.0]);
    let root = harness.root();
    let name = root.get_by_label("Name").rect();
    let size = root.get_by_label("Size").rect();
    let row = root.get_by_label("alpha.txt").rect();
    let value = root.get_by_label("100").rect();
    assert!(
        (name.min.x - row.min.x).abs() <= 0.5 && (name.max.x - row.max.x).abs() <= 0.5,
        "the Name header and its cells must share one grid: {name:?} {row:?}"
    );
    assert!(
        (name.max.x - size.min.x).abs() <= 0.5 && (row.max.x - value.min.x).abs() <= 0.5,
        "column boundaries must be identical in header and rows: {name:?} {size:?} {row:?} {value:?}"
    );
    let caption = |text: &str| {
        harness
            .output()
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape) if shape.galley.job.text == text => Some(shape),
                _ => None,
            })
            .next()
            .unwrap_or_else(|| panic!("missing {text} text"))
    };
    assert!(
        (caption("Name").pos.x - name.min.x - 2.0).abs() <= 0.5,
        "the header label starts at the column's left edge: {:?}",
        caption("Name")
    );
    assert!(
        (caption("alpha.txt").pos.x - row.min.x - 20.0).abs() <= 0.5,
        "row text starts after the 16px icon and a small gap: {:?}",
        caption("alpha.txt")
    );
}

fn painted_texts<'a>(harness: &'a Harness<'static, App>) -> Vec<&'a egui::epaint::TextShape> {
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) => Some(shape),
            _ => None,
        })
        .collect()
}

#[test]
fn narrow_headers_ellipsize_without_overlapping_the_next_header_or_sort_triangle() {
    let mut harness = panel_harness_at([1280.0, 800.0]);
    harness.root().get_by_label("Created").click();
    harness.run();
    let created = harness.root().get_by_label("Created").rect();
    let comment = harness.root().get_by_label("Comment").rect();
    assert!(
        created.width() <= 30.0,
        "the Created column must be narrow at this viewport: {created:?}"
    );
    let texts = painted_texts(&harness);
    let caption = texts
        .iter()
        .find(|shape| shape.galley.job.text.ends_with("...") && created.contains(shape.pos))
        .unwrap_or_else(|| panic!("narrow Created header must paint an ellipsis: {created:?}"));
    let end = caption.pos.x + caption.galley.rect.width();
    assert!(
        end <= created.max.x - 2.0,
        "the truncated caption must stay inside its header: {caption:?} {created:?}"
    );
    let triangle = harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Path(path) if created.contains(path.visual_bounding_rect().center()) => {
                Some(path.visual_bounding_rect())
            }
            _ => None,
        })
        .next()
        .expect("the sorted Created header must keep its triangle");
    assert!(
        end <= triangle.min.x,
        "the caption must not reach the sort triangle: {caption:?} {triangle:?}"
    );
    assert!(
        comment.min.x >= created.max.x - 0.5,
        "adjacent headers must not overlap: {created:?} {comment:?}"
    );
    harness.root().get_by_label("Created");
    assert!(
        texts.iter().any(|shape| shape.galley.job.text == "Name"),
        "wide headers must keep their full caption"
    );
}

#[test]
fn narrow_detail_cells_ellipsize_and_keep_the_full_accessible_values() {
    let name = "a-very-long-filename-that-cannot-fit-in-a-narrow-name-cell.txt";
    let mut app = App::new(None);
    let path = fake_path(&["root"]);
    let entry_name = name.to_owned();
    app.panels[0].path = path.clone();
    app.fs_lister = Arc::new(move |listed| {
        Ok(if listed == path {
            vec![FsEntry {
                size: Some(9_876_543_210),
                folders: Some(987_654_321),
                files: Some(987_654_321),
                ..fs_entry(&entry_name, false, None, Some(300))
            }]
        } else {
            Vec::new()
        })
    });
    app.panel_count = 1;
    let mut harness = Harness::builder()
        .with_size([500.0, 600.0])
        .with_step_dt(1.0 / 120.0)
        .with_max_steps(64)
        .build_ui_state(|ui, app: &mut App| app.render(ui), app);
    harness.run();
    wait_for(&mut harness, |app| {
        app.panels[0].list_rx.is_none() && !app.panels[0].entries.is_empty()
    });
    let name_rect = harness.root().get_by_label(name).rect();
    let size_rect = harness.root().get_by_label("Size").rect();
    let texts = painted_texts(&harness);
    let name_text = texts
        .iter()
        .find(|shape| {
            shape.galley.job.text.ends_with("...")
                && (shape.pos.x - name_rect.min.x - 20.0).abs() <= 0.5
        })
        .unwrap_or_else(|| panic!("the narrow name cell must paint an ellipsis: {name_rect:?}"));
    assert!(
        name_text.pos.x + name_text.galley.rect.width() <= name_rect.max.x,
        "the name must stay inside its cell: {name_text:?} {name_rect:?}"
    );
    let value_text = texts
        .iter()
        .find(|shape| {
            shape.galley.job.text.ends_with("...")
                && size_rect.min.x <= shape.pos.x
                && shape.pos.x < size_rect.max.x
                && shape.pos.y > size_rect.max.y
        })
        .unwrap_or_else(|| panic!("the narrow value cell must paint an ellipsis: {size_rect:?}"));
    let end = value_text.pos.x + value_text.galley.rect.width();
    assert!(
        value_text.pos.x >= size_rect.min.x && end <= size_rect.max.x,
        "the right-aligned value must stay inside its cell: {value_text:?} {size_rect:?}"
    );
    harness.root().get_by_label(name);
    harness.root().get_by_label("9 876 543 210");
}

#[test]
fn narrow_icon_labels_ellipsize_and_keep_the_full_accessible_name() {
    let name = "long-".repeat(24);
    for mode in [ViewMode::LargeIcons, ViewMode::SmallIcons, ViewMode::List] {
        let mut app = App::new(None);
        let path = fake_path(&["root"]);
        let entry_name = name.clone();
        app.panels[0].path = path.clone();
        app.fs_lister = Arc::new(move |listed| {
            Ok(if listed == path {
                vec![fs_entry(&entry_name, false, Some(100), Some(300))]
            } else {
                Vec::new()
            })
        });
        app.panels[0].view_mode = mode;
        app.panel_count = 1;
        let mut harness = Harness::builder()
            .with_size([500.0, 600.0])
            .with_step_dt(1.0 / 120.0)
            .with_max_steps(64)
            .build_ui_state(|ui, app: &mut App| app.render(ui), app);
        harness.run();
        wait_for(&mut harness, |app| {
            app.panels[0].list_rx.is_none() && !app.panels[0].entries.is_empty()
        });
        let row = harness.root().get_by_label(&name).rect();
        let texts = painted_texts(&harness);
        let label = texts
            .iter()
            .find(|shape| {
                shape.galley.job.text.ends_with("...")
                    && row.min.y <= shape.pos.y
                    && shape.pos.y <= row.max.y
            })
            .unwrap_or_else(|| panic!("{mode:?} must ellipsize its label: {row:?}"));
        assert!(
            label.pos.x >= row.min.x - 0.5
                && label.pos.x + label.galley.rect.width() <= row.max.x + 0.5,
            "{mode:?} must keep the label inside its cell: {label:?} {row:?}"
        );
        harness.root().get_by_label(&name);
    }
}
