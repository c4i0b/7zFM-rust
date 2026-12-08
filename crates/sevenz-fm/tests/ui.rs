use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use sevenz_fm::Command;

const FIXTURE: &str = include_str!("../../../tests/fixtures/sample.slt.txt");

fn app() -> sevenz_fm::App {
    let entries = sevenz_fm_core::parse_slt(FIXTURE);
    sevenz_fm::App::from_entries(Some("sample.7z".to_owned()), entries)
}

fn harness(app: &mut sevenz_fm::App) -> Harness<'_, ()> {
    let builder = Harness::builder().with_size([500.0, 400.0]);
    builder.build_ui(move |ui| app.render(ui))
}

fn state_harness(app: sevenz_fm::App) -> Harness<'static, sevenz_fm::App> {
    let builder = Harness::builder().with_size([500.0, 400.0]);
    builder.build_ui_state(|ui, app: &mut sevenz_fm::App| app.render(ui), app)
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
    let mut app = sevenz_fm::App::from_entries(None, Vec::new());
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
    let source = std::env::temp_dir().join("sevenz-fm-ui-add-source.txt");
    std::fs::write(&source, "ui add payload").expect("write source");
    let mut harness = state_harness(app());
    harness.run();
    harness.root().get_by_label("New archive…").click();
    harness.run();
    harness.state_mut().add.archive_path = std::env::temp_dir()
        .join("sevenz-fm-ui-add-made.7z")
        .display()
        .to_string();
    harness.state_mut().add.paths = vec![source.display().to_string()];
    harness.state_mut().add.password = "secret".to_owned();
    harness.state_mut().add.password_repeat = "secret".to_owned();
    harness.run();
    harness.root().get_by_label("Add").click();
    harness.run();
    harness.root().get_by_label_contains("adding 1 items");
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
fn dispatch_open_archive_dispatches_and_reports_listing_failure() {
    let mut harness = state_harness(sevenz_fm::App::from_entries(None, Vec::new()));
    harness.run();
    let path = "sevenz-fm-ui-missing.7z".to_owned();
    harness
        .state_mut()
        .dispatch(Command::OpenArchive { path: path.clone() });
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenArchive { path })
    );
    harness.root().get_by_label_contains("error:");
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
    let mut app = sevenz_fm::App::new(None);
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

    let mut app = sevenz_fm::App::new(None);
    app.add.open = true;
    app.add.archive_path = archive;
    app.add.paths = vec![root.join("f.txt").display().to_string()];
    app.add.password = "secret".to_owned();
    app.add.password_repeat = "secret".to_owned();
    app.dispatch(sevenz_fm::Command::RequestAdd);
    assert!(app.add.password.is_empty(), "password must be cleared");
    assert!(app.add.password_repeat.is_empty(), "repeat must be cleared");
}

#[test]
fn request_add_rejects_encrypt_filenames_without_password() {
    let mut app = sevenz_fm::App::new(None);
    app.add.open = true;
    app.add.archive_path = "/tmp/out.7z".to_owned();
    app.add.paths = vec!["/tmp/f.txt".to_owned()];
    app.add.encrypt_filenames = true;
    app.dispatch(sevenz_fm::Command::RequestAdd);
    let error = app.error.expect("must reject");
    assert!(error.to_lowercase().contains("password"), "{error}");
    assert!(
        app.status.is_none(),
        "no operation may be started (no status set)"
    );
}
