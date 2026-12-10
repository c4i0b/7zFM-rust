use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use sevenz_fm::{App, Command, FsEntry, Locale, Op, OpOutcome, Str};
use sevenz_fm_core::{AddOptions, OverwriteMode, PathMode};
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

fn panel_child(name: &str) -> String {
    PathBuf::from("/fake/root").join(name).display().to_string()
}

fn extract_title() -> String {
    format!("Extract : {}", panel_child("sample.7z"))
}

fn fs_entry(name: &str, is_dir: bool, size: Option<u64>) -> FsEntry {
    FsEntry {
        name: name.to_owned(),
        is_dir,
        size,
        modified: None,
        created: None,
        folders: None,
        files: None,
        archive: None,
    }
}

fn panel_archive_app() -> App {
    let mut app = App::new(None);
    app.fs_lister = Arc::new(|path: String| {
        Ok(match path.as_str() {
            "/" => vec![fs_entry("fake", true, None)],
            "/fake" => vec![fs_entry("root", true, None), fs_entry("other", true, None)],
            "/fake/root" => vec![
                fs_entry("sample.7z", false, Some(120)),
                fs_entry("alpha.txt", false, Some(100)),
                fs_entry("sub", true, None),
            ],
            "/fake/other" => Vec::new(),
            other => panic!("unexpected listing path: {other}"),
        })
    });
    app.panels[0].path = "/fake/root".to_owned();
    app.panels[1].path = "/fake/other".to_owned();
    app
}

fn state_harness(app: App) -> Harness<'static, App> {
    Harness::builder()
        .with_size([500.0, 600.0])
        .with_max_steps(16)
        .build_ui_state(|ui, app: &mut App| app.render(ui), app)
}

fn click_file_menu(harness: &mut Harness<'static, App>, label: &str) {
    harness.root().get_by_label("File").click();
    harness.run();
    harness.root().get_by_label(label).click();
    harness.run();
}

fn wait_for(harness: &mut Harness<'static, App>, predicate: impl Fn(&App) -> bool) {
    for _ in 0..500 {
        harness.run();
        if predicate(harness.state()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let app = harness.state();
    panic!(
        "condition not met within 5s: status={:?} error={:?} entries={} list_rx={} panel={}",
        app.status,
        app.error,
        app.panels[0].entries.len(),
        app.panels[0].list_rx.is_some(),
        app.panels[0].path
    );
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

fn select(harness: &mut Harness<'static, App>, name: &str) {
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: name.to_owned(),
        ctrl: false,
        shift: false,
    });
    harness.run();
}

fn open_extract_dialog(harness: &mut Harness<'static, App>) {
    harness.root().get_by_label("Extract").click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::RequestExtractFromPanel { panel: 0 })
    );
    assert!(harness.state().extract.open);
}

fn submit_extract_dialog(harness: &mut Harness<'static, App>) {
    let title = extract_title();
    harness
        .root()
        .get_by_label_contains(&title)
        .get_by_label("OK")
        .click();
    harness.run();
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::SubmitPanelExtract)
    );
}

#[test]
fn panel_extract_dialog_debug_never_leaks_the_password() {
    let mut app = App::new(None);
    app.extract.open = true;
    app.extract.password = Some("hunter2".to_owned());
    let debug = format!("{:?}", app.extract);
    assert!(!debug.contains("hunter2"), "{debug}");
    assert!(debug.contains("<redacted>"), "{debug}");
}

#[test]
fn panel_add_selection_prefills_the_add_dialog_and_dispatches_the_op() {
    let seen = Arc::new(Mutex::new(Vec::<AddOptions>::new()));
    let recorded = seen.clone();
    let mut app = panel_archive_app();
    app.op_runner = Arc::new(move |op, _control| {
        let Op::Add(options) = op else {
            panic!("unexpected op");
        };
        recorded.lock().unwrap().push(options.clone());
        Ok(OpOutcome::Completed)
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    select(&mut harness, "alpha.txt");

    click_file_menu(&mut harness, "New archive");
    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenAddDialogForPanel { panel: 0 })
    );
    assert!(harness.state().add.open);
    assert_eq!(harness.state().add.paths, vec![panel_child("alpha.txt")]);
    assert_eq!(harness.state().add.archive_path, panel_child("alpha.7z"));
    harness
        .root()
        .get_by_label("Add to archive")
        .get_by_label("Add")
        .click();
    wait_for(&mut harness, |app| app.status.as_deref() == Some("added"));
    let recorded = seen.lock().unwrap();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].paths, vec![panel_child("alpha.txt")]);
    assert_eq!(recorded[0].archive, panel_child("alpha.7z"));
}

#[test]
fn panel_add_multi_selection_derives_the_parent_folder_archive_name() {
    let mut harness = state_harness(panel_archive_app());
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    select(&mut harness, "alpha.txt");
    harness.state_mut().dispatch(Command::SelectPanelRow {
        panel: 0,
        name: "sub".to_owned(),
        ctrl: true,
        shift: false,
    });
    harness.run();
    click_file_menu(&mut harness, "New archive");
    assert_eq!(
        harness.state().add.paths,
        vec![panel_child("alpha.txt"), panel_child("sub")]
    );
    assert_eq!(harness.state().add.archive_path, panel_child("root.7z"));
}

#[test]
fn panel_extract_dialog_renders_upstream_options_and_dispatches_the_selection_parity_d_extract() {
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let seen = Arc::new(Mutex::new(Vec::<Op>::new()));
    let recorded = seen.clone();
    let mut app = panel_archive_app();
    app.op_runner = Arc::new(move |op, _control| {
        recorded.lock().unwrap().push(op.clone());
        let _ = gate.lock().unwrap().recv();
        Ok(OpOutcome::Completed)
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    select(&mut harness, "sample.7z");
    open_extract_dialog(&mut harness);

    assert_eq!(harness.state().extract.archive, panel_child("sample.7z"));
    assert_eq!(harness.state().extract.items, vec!["sample.7z"]);
    assert_eq!(harness.state().extract.dest, panel_child("sample"));
    assert!(harness.state().extract.full_paths);
    let title = extract_title();
    let window = harness.root().get_by_label_contains(&title);
    window.get_by_label("Extract to:");
    window.get_by_label("sample.7z");
    window.get_by_label("Path mode:");
    window.get_by_label("Full pathnames");
    window.get_by_label("No pathnames");
    window.get_by_label("OK");
    window.get_by_label("Cancel");

    submit_extract_dialog(&mut harness);
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("extracting 1 items")
    });
    wait_for(&mut harness, |_| seen.lock().unwrap().len() == 1);
    assert_eq!(
        seen.lock().unwrap().as_slice(),
        &[Op::Extract {
            archive: panel_child("sample.7z"),
            paths: Vec::new(),
            dest: panel_child("sample"),
            password: None,
            overwrite: None,
            eliminate_dup: true,
        }]
    );
    let _ = release.send(());
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("extracted")
    });
}

#[test]
fn panel_extract_runs_through_progress_and_cancel_frees_the_slot() {
    let cancelled = Arc::new(AtomicBool::new(false));
    let observed = cancelled.clone();
    let mut app = panel_archive_app();
    app.op_runner = Arc::new(move |_op, mut control| {
        control.emit_line("working".to_owned());
        control.wait_for_cancel();
        observed.store(true, Ordering::SeqCst);
        Ok(OpOutcome::Cancelled)
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    select(&mut harness, "sample.7z");
    open_extract_dialog(&mut harness);
    submit_extract_dialog(&mut harness);
    wait_for_rendered(&mut harness, "working");
    let progress = harness.root().get_by_label("Progress");
    progress.get_by_label_contains("extracting 1 items");
    progress.get_by_label("Cancel").click();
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
    assert!(harness.root().query_by_label("Progress").is_none());

    open_extract_dialog(&mut harness);
    submit_extract_dialog(&mut harness);
    assert_eq!(
        harness.state().status.as_deref(),
        Some("extracting 1 items"),
        "the extract slot must be free after cancel"
    );
}

#[test]
fn panel_extract_password_retry_uses_the_existing_prompt() {
    let seen = Arc::new(Mutex::new(Vec::<Option<String>>::new()));
    let recorded = seen.clone();
    let mut app = panel_archive_app();
    app.op_runner = Arc::new(move |op, _control| {
        let Op::Extract {
            password,
            archive,
            dest,
            ..
        } = op
        else {
            panic!("unexpected op");
        };
        assert_eq!(archive, panel_child("sample.7z"));
        assert_eq!(dest, panel_child("sample"));
        recorded.lock().unwrap().push(password.clone());
        if password.is_none() {
            Err(io::Error::other(
                "password required: 7zz prompted for a password, which cannot be answered without a terminal",
            ))
        } else {
            Ok(OpOutcome::Completed)
        }
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    select(&mut harness, "sample.7z");
    open_extract_dialog(&mut harness);
    submit_extract_dialog(&mut harness);
    wait_for(&mut harness, |app| app.password_prompt.open);
    harness.root().get_by_label("Enter password");
    harness.state_mut().password_prompt.password = "secret".to_owned();
    harness.run();
    harness.root().get_by_label("OK").click();
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("extracted")
    });
    assert_eq!(&*seen.lock().unwrap(), &[None, Some("secret".to_owned())]);
    let status = harness.state().status.clone().unwrap_or_default();
    assert!(!status.contains("secret"), "{status}");
    assert!(harness.state().error.is_none());
}

#[test]
fn panel_extract_overwrite_retry_uses_the_existing_dialog() {
    let seen = Arc::new(Mutex::new(Vec::<Option<OverwriteMode>>::new()));
    let recorded = seen.clone();
    let mut app = panel_archive_app();
    app.op_runner = Arc::new(move |op, _control| {
        let Op::Extract { overwrite, .. } = op else {
            panic!("unexpected op");
        };
        recorded.lock().unwrap().push(overwrite);
        if overwrite.is_none() {
            Err(io::Error::other(
                "destination file already exists: 7zz asked whether to overwrite, which cannot be answered without a terminal",
            ))
        } else {
            Ok(OpOutcome::Completed)
        }
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    select(&mut harness, "sample.7z");
    open_extract_dialog(&mut harness);
    submit_extract_dialog(&mut harness);
    wait_for(&mut harness, |app| app.overwrite_prompt.open);
    harness.root().get_by_label("Confirm File Replace");
    harness.root().get_by_label("Yes to All").click();
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("extracted")
    });
    assert_eq!(
        &*seen.lock().unwrap(),
        &[None, Some(OverwriteMode::Overwrite)]
    );
    assert!(harness.state().error.is_none());
}

#[test]
fn panel_extract_no_paths_mode_reaches_the_core_builder_options() {
    let seen = Arc::new(Mutex::new(Vec::<(Op, PathMode)>::new()));
    let recorded = seen.clone();
    let mut app = panel_archive_app();
    app.op_runner = Arc::new(move |op, control| {
        recorded
            .lock()
            .unwrap()
            .push((op.clone(), control.path_mode()));
        Ok(OpOutcome::Completed)
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    select(&mut harness, "sample.7z");
    open_extract_dialog(&mut harness);
    let title = extract_title();
    harness
        .root()
        .get_by_label_contains(&title)
        .get_by_label("No pathnames")
        .click();
    harness.run();
    assert!(!harness.state().extract.full_paths);
    submit_extract_dialog(&mut harness);
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("extracted")
    });
    assert_eq!(
        seen.lock().unwrap().as_slice(),
        &[(
            Op::Extract {
                archive: panel_child("sample.7z"),
                paths: Vec::new(),
                dest: panel_child("sample"),
                password: None,
                overwrite: None,
                eliminate_dup: true,
            },
            PathMode::NoPaths
        )]
    );
}

#[test]
fn panel_extract_reject_policy_and_error_banner_are_unchanged() {
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = calls.clone();
    let mut app = panel_archive_app();
    app.op_runner = Arc::new(move |_op, _control| {
        counted.fetch_add(1, Ordering::SeqCst);
        let _ = gate.lock().unwrap().recv();
        Ok(OpOutcome::Completed)
    });
    let mut harness = state_harness(app);
    harness.run();
    wait_for(&mut harness, |app| !app.panels[0].entries.is_empty());
    select(&mut harness, "sample.7z");
    open_extract_dialog(&mut harness);
    submit_extract_dialog(&mut harness);
    harness
        .state_mut()
        .dispatch(Command::RequestExtractFromPanel { panel: 0 });
    harness.run();
    submit_extract_dialog(&mut harness);
    harness
        .root()
        .get_by_label_contains("an extract is already running");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    harness.state_mut().dispatch(Command::CancelPanelExtract);
    harness.run();
    let _ = release.send(());
    wait_for(&mut harness, |app| {
        app.status.as_deref() == Some("extracted")
    });
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    harness.state_mut().op_runner =
        Arc::new(|_op, _control| Err(io::Error::other("7zz exited with 2: cannot open")));
    open_extract_dialog(&mut harness);
    submit_extract_dialog(&mut harness);
    wait_for(&mut harness, |app| app.error.is_some());
    harness.root().get_by_label_contains("7zz exited with 2");
    assert!(!harness.state().password_prompt.open);
    assert!(!harness.state().overwrite_prompt.open);
    assert!(harness.root().query_by_label("Progress").is_none());
}
