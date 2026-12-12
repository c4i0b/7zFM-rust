use std::io;
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sevenz_fm_core::{Entry, FsEntry, Str};
use sevenz_fm_next::{App, ArchiveLister, Command, DialogProvider, Lister, render, setup_test};

fn entry(name: &str) -> FsEntry {
    FsEntry {
        name: name.into(),
        is_dir: false,
        size: Some(1),
        modified: None,
        created: None,
        folders: None,
        files: None,
        archive: None,
    }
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

fn archive_lister() -> ArchiveLister {
    Arc::new(|_, _| {
        Ok(vec![Entry {
            path: "file.txt".into(),
            size: Some(1),
            ..Entry::default()
        }])
    })
}

#[test]
fn a_folder_argument_opens_the_browser_at_that_folder() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "x").unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let calls = seen.clone();
    let lister: Lister = Arc::new(move |path| {
        calls.lock().unwrap().push(path.to_path_buf());
        Ok(vec![entry("a.txt")])
    });
    let app = App::new(lister, Some(dir.path().to_path_buf()));
    assert_eq!(app.path, dir.path());
    assert_eq!(app.entries.len(), 1);
    assert_eq!(app.entries[0].name, "a.txt");
    assert!(app.archive_path().is_none());
    assert_eq!(app.error().as_deref(), None);
    assert_eq!(seen.lock().unwrap().as_slice(), [dir.path().to_path_buf()]);
    let mut harness = harness(app);
    harness.run();
    assert!(harness.root().query_by_label("a.txt").is_some());
}

#[test]
fn an_archive_argument_opens_through_the_password_aware_path() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("sample.7z");
    std::fs::write(&archive, b"7z\xbc\xaf\x27\x1c").unwrap();
    let app = App::new(Arc::new(|_| Ok(Vec::new())), Some(archive.clone()))
        .with_archive_lister(archive_lister());
    let mut harness = harness(app);
    wait_until(&mut harness, |harness| {
        harness.state().archive_path() == Some(archive.as_path())
    });
    assert_eq!(
        harness.state().last_command,
        Some(Command::OpenArchive(archive.clone(), None))
    );
    assert!(!harness.state().is_listing());
    assert_eq!(harness.state().error().as_deref(), None);
    assert!(harness.state().visible_entries().len() > 1);
    assert!(harness.root().query_by_label("file.txt").is_some());
}

#[test]
fn a_plain_file_argument_reports_an_error_without_starting_a_listing() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("notes.txt");
    std::fs::write(&file, "x").unwrap();
    let calls = Arc::new(Mutex::new(0));
    let seen = calls.clone();
    let lister: ArchiveLister = Arc::new(move |_, _| {
        *seen.lock().unwrap() += 1;
        Ok(Vec::new())
    });
    let app =
        App::new(Arc::new(|_| Ok(Vec::new())), Some(file.clone())).with_archive_lister(lister);
    assert!(
        app.error()
            .as_deref()
            .is_some_and(|error| error.contains("not an archive"))
    );
    assert!(!app.is_listing());
    let mut harness = harness(app);
    harness.run();
    assert!(
        harness
            .root()
            .query_by_label_contains("not an archive")
            .is_some()
    );
    assert!(harness.state().archive_path().is_none());
    assert_eq!(*calls.lock().unwrap(), 0);
}

#[test]
fn a_nonexistent_argument_shows_a_visible_error_banner() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing.7z");
    let app = App::new(Arc::new(|_| Ok(Vec::new())), Some(missing.clone()));
    assert!(
        app.error()
            .as_deref()
            .is_some_and(|error| error.contains("path not found"))
    );
    assert!(!app.is_listing());
    let mut harness = harness(app);
    harness.run();
    let shown = harness
        .root()
        .query_all_by_label_contains("path not found")
        .filter_map(|node| {
            let node = node.accesskit_node();
            if node.role() == Role::Label {
                node.value()
            } else {
                node.label()
            }
        })
        .collect::<Vec<_>>();
    let normalized = shown
        .join("\n")
        .replace(&dir.path().display().to_string(), "<dir>");
    insta::assert_snapshot!(normalized);
    assert!(harness.state().archive_path().is_none());
}

#[test]
fn file_menu_open_archive_requests_the_native_dialog_on_a_worker() {
    let thread_id = Arc::new(Mutex::new(None));
    let seen = thread_id.clone();
    let provider: DialogProvider = Arc::new(move || {
        *seen.lock().unwrap() = Some(std::thread::current().id());
        Ok(None)
    });
    let mut harness = harness(
        App::with_entries(PathBuf::from("/tmp"), Vec::<FsEntry>::new())
            .with_dialog_provider(provider),
    );
    harness.run();
    harness.get_by_label("File").click();
    harness.run();
    harness.get_by_label("Open archive…").click();
    wait_until(&mut harness, |harness| !harness.state().is_dialog_pending());
    let id = *thread_id.lock().unwrap();
    assert!(id.is_some());
    assert_ne!(id, Some(std::thread::current().id()));
}

#[test]
fn an_open_dialog_success_dispatches_the_same_open_path() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("picked.7z");
    let picked = archive.clone();
    let provider: DialogProvider = Arc::new(move || Ok(Some(picked.clone())));
    let mut harness = harness(
        App::with_entries(PathBuf::from("/tmp"), Vec::<FsEntry>::new())
            .with_dialog_provider(provider)
            .with_archive_lister(archive_lister()),
    );
    harness.run();
    harness.get_by_label("File").click();
    harness.run();
    harness.get_by_label("Open archive…").click();
    wait_until(&mut harness, |harness| {
        harness.state().archive_path() == Some(archive.as_path())
    });
    assert_eq!(
        harness.state().last_command,
        Some(Command::OpenArchive(archive, None))
    );
    assert_eq!(harness.state().error().as_deref(), None);
    assert!(!harness.state().is_dialog_pending());
}

#[test]
fn an_open_dialog_cancel_is_silent() {
    let provider: DialogProvider = Arc::new(|| Ok(None));
    let mut app = App::with_entries(PathBuf::from("/tmp"), Vec::<FsEntry>::new())
        .with_dialog_provider(provider);
    app.dispatch(Command::NotImplemented(Str::MenuFavorites));
    let before = app.error().as_deref().unwrap().to_owned();
    let mut harness = harness(app);
    harness.run();
    harness.get_by_label("File").click();
    harness.run();
    harness.get_by_label("Open archive…").click();
    wait_until(&mut harness, |harness| !harness.state().is_dialog_pending());
    assert_eq!(harness.state().error().as_deref(), Some(before.as_str()));
    assert_eq!(harness.state().status(), None);
    assert!(harness.state().archive_path().is_none());
    assert!(!harness.state().is_listing());
}

#[test]
fn an_open_dialog_error_reaches_the_status_cell() {
    let provider: DialogProvider = Arc::new(|| Err(io::Error::other("no file chooser")));
    let mut harness = harness(
        App::with_entries(PathBuf::from("/tmp"), Vec::<FsEntry>::new())
            .with_dialog_provider(provider),
    );
    harness.run();
    harness.get_by_label("File").click();
    harness.run();
    harness.get_by_label("Open archive…").click();
    wait_until(&mut harness, |harness| {
        harness.state().error().as_deref() == Some("no file chooser")
    });
    assert_eq!(harness.state().status(), None);
    assert!(harness.root().query_by_label("no file chooser").is_some());
    assert!(harness.state().archive_path().is_none());
    assert!(!harness.state().is_dialog_pending());
}

#[test]
fn a_second_open_dialog_request_is_rejected_visibly() {
    let (release_tx, release_rx) = mpsc::channel();
    let release = Arc::new(Mutex::new(release_rx));
    let calls = Arc::new(Mutex::new(0));
    let seen = calls.clone();
    let provider: DialogProvider = Arc::new(move || {
        *seen.lock().unwrap() += 1;
        let _ = release.lock().unwrap().recv();
        Ok(None)
    });
    let mut harness = harness(
        App::with_entries(PathBuf::from("/tmp"), Vec::<FsEntry>::new())
            .with_dialog_provider(provider),
    );
    harness.run();
    for _ in 0..2 {
        harness.get_by_label("File").click();
        harness.run();
        harness.get_by_label("Open archive…").click();
        harness.run();
    }
    assert_eq!(
        harness.state().error().as_deref(),
        Some("a file dialog is already open")
    );
    assert_eq!(*calls.lock().unwrap(), 1);
    assert!(
        harness
            .root()
            .query_by_label("a file dialog is already open")
            .is_some()
    );
    let _ = release_tx.send(());
    wait_until(&mut harness, |harness| !harness.state().is_dialog_pending());
}
