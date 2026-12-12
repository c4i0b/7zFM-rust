use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sevenz_fm_core::{Entry, FsEntry};
use sevenz_fm_next::{App, ArchiveLister, Command, NestedExtractor, render, setup_test};

const FOLDER: &str = "/home/caio/Downloads";
const ARCHIVE: &str = "/home/caio/Downloads/sample.7z";

fn fs_entry(name: &str, is_dir: bool) -> FsEntry {
    FsEntry {
        name: name.into(),
        is_dir,
        size: (!is_dir).then_some(1),
        modified: None,
        created: None,
        folders: None,
        files: None,
        archive: None,
    }
}

fn entry(path: &str) -> Entry {
    Entry {
        path: path.into(),
        size: Some(1),
        ..Entry::default()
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

fn names(harness: &Harness<'static, App>) -> Vec<String> {
    harness
        .state()
        .visible_entries()
        .iter()
        .map(|row| row.name.clone())
        .collect()
}

#[test]
fn enter_mounts_an_archive_with_the_parent_row_and_directories_first() {
    let lister: ArchiveLister = Arc::new(|_, _| {
        Ok(vec![
            entry("z.txt"),
            entry("dir/nested.txt"),
            entry("a.txt"),
            entry("Beta/other.txt"),
        ])
    });
    let app = App::with_entries(
        PathBuf::from(FOLDER),
        vec![fs_entry("sample.7z", false), fs_entry("notes.txt", false)],
    )
    .with_archive_lister(lister);
    let mut harness = harness(app);
    harness.run();
    harness.get_by_label("sample.7z").click();
    harness.key_press(Key::Enter);
    wait_until(&mut harness, |harness| {
        harness.state().archive_path() == Some(Path::new(ARCHIVE))
    });
    let rows = names(&harness);
    assert_eq!(rows, ["..", "Beta", "dir", "a.txt", "z.txt"]);
    insta::assert_snapshot!(rows.join("\n"));
    let parent = harness.root().get_by_label("..").rect();
    let directory = harness.root().get_by_label("dir").rect();
    let file = harness.root().get_by_label("a.txt").rect();
    assert!(parent.min.y < directory.min.y, "parent row is not first");
    assert!(
        directory.min.y < file.min.y,
        "directories are not before files"
    );
    let address = harness.root().get_by_label("Address");
    assert_eq!(
        address.accesskit_node().value().as_deref(),
        Some(ARCHIVE),
        "the address does not show the mount"
    );
    assert!(harness.root().query_by_label(ARCHIVE).is_some());
}

#[test]
fn subfolder_navigation_filters_the_flat_listing_and_up_walks_out() {
    let lister: ArchiveLister = Arc::new(|_, _| {
        Ok(vec![
            entry("dir/nested.txt"),
            entry("dir/sub/deep.txt"),
            entry("top.txt"),
        ])
    });
    let app = App::with_entries(PathBuf::from(FOLDER), Vec::new()).with_archive_lister(lister);
    let mut harness = harness(app);
    harness
        .state_mut()
        .dispatch(Command::OpenArchive(PathBuf::from(ARCHIVE), None));
    wait_until(&mut harness, |harness| {
        harness.state().archive_path().is_some()
    });
    assert_eq!(names(&harness), ["..", "dir", "top.txt"]);

    harness.state_mut().dispatch(Command::Activate(1));
    harness.step();
    assert_eq!(harness.state().display_path(), format!("{ARCHIVE}/dir"));
    assert_eq!(names(&harness), ["..", "sub", "nested.txt"]);
    let path = format!("{ARCHIVE}/dir");
    assert_eq!(
        harness
            .root()
            .get_by_label("Address")
            .accesskit_node()
            .value()
            .as_deref(),
        Some(path.as_str())
    );
    assert!(harness.root().query_by_label(&path).is_some());

    harness.state_mut().dispatch(Command::Activate(1));
    harness.step();
    assert_eq!(harness.state().display_path(), format!("{ARCHIVE}/dir/sub"));
    assert_eq!(names(&harness), ["..", "deep.txt"]);

    harness.key_press(Key::Backspace);
    harness.run();
    assert_eq!(harness.state().display_path(), format!("{ARCHIVE}/dir"));
    harness.state_mut().dispatch(Command::Activate(0));
    harness.step();
    assert_eq!(harness.state().display_path(), ARCHIVE);
    harness.key_press(Key::Backspace);
    harness.run();
    assert!(harness.state().archive_path().is_none());
    assert_eq!(harness.state().path, PathBuf::from(FOLDER));
}

#[test]
fn a_failed_mount_stays_in_the_previous_folder_with_an_error_banner() {
    let lister: ArchiveLister =
        Arc::new(|_, _| Err(std::io::Error::other("7zz exited with 2: cannot open")));
    let app = App::with_entries(
        PathBuf::from(FOLDER),
        vec![fs_entry("sample.7z", false), fs_entry("notes.txt", false)],
    )
    .with_archive_lister(lister);
    let mut harness = harness(app);
    harness
        .state_mut()
        .dispatch(Command::OpenArchive(PathBuf::from(ARCHIVE), None));
    wait_until(&mut harness, |harness| {
        harness
            .state()
            .error()
            .as_deref()
            .is_some_and(|error| error.contains("cannot open"))
    });
    assert!(harness.state().archive_path().is_none());
    assert_eq!(harness.state().path, PathBuf::from(FOLDER));
    assert_eq!(names(&harness), ["sample.7z", "notes.txt"]);
    assert!(!harness.state().is_listing());
    assert!(
        harness
            .root()
            .query_by_label_contains("cannot open")
            .is_some()
    );
}

#[test]
fn an_encrypted_mount_reuses_the_password_prompt_and_retry() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let recorded = seen.clone();
    let lister: ArchiveLister = Arc::new(move |_, password| {
        recorded.lock().unwrap().push(password.map(str::to_owned));
        match password {
            Some("open-sesame") => Ok(vec![entry("file.txt")]),
            _ => Err(std::io::Error::other(
                "password required: 7zz prompted for a password",
            )),
        }
    });
    let app = App::with_entries(PathBuf::from(FOLDER), vec![fs_entry("sample.7z", false)])
        .with_archive_lister(lister);
    let mut harness = harness(app);
    harness.run();
    harness.get_by_label("sample.7z").click();
    harness.key_press(Key::Enter);
    wait_until(&mut harness, |harness| {
        harness.root().query_by_label("Enter password").is_some()
    });
    assert!(harness.state().archive_path().is_none());
    assert_eq!(harness.state().path, PathBuf::from(FOLDER));
    harness.state_mut().password_prompt.as_mut().unwrap().value = "open-sesame".into();
    harness.get_by_label("OK").click();
    wait_until(&mut harness, |harness| {
        harness.state().archive_path() == Some(Path::new(ARCHIVE))
    });
    assert_eq!(
        seen.lock().unwrap().as_slice(),
        [None, Some("open-sesame".to_owned())]
    );
    assert_eq!(
        harness.state().remembered_password(Path::new(ARCHIVE)),
        Some("open-sesame")
    );
    assert_eq!(names(&harness), ["..", "file.txt"]);
    assert_eq!(harness.state().error().as_deref(), None);
}

#[test]
fn a_nested_archive_is_extracted_to_temp_listed_and_cleaned_up_on_close() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let recorded = calls.clone();
    let extractor: NestedExtractor = Arc::new(move |archive, member, password, dest| {
        recorded.lock().unwrap().push((
            archive.to_path_buf(),
            member.to_owned(),
            password.map(str::to_owned),
            dest.to_path_buf(),
        ));
        let extracted = dest.join(member);
        if let Some(parent) = extracted.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(extracted, b"nested")?;
        Ok(())
    });
    let lister: ArchiveLister = Arc::new(|path, _| {
        if path.file_name().is_some_and(|name| name == "sample.7z") {
            Ok(vec![entry("dir/notes.txt"), entry("dir/inner.7z")])
        } else if path.file_name().is_some_and(|name| name == "inner.7z") {
            Ok(vec![entry("deep.txt")])
        } else {
            Ok(Vec::new())
        }
    });
    let app = App::with_entries(PathBuf::from(FOLDER), Vec::new())
        .with_archive_lister(lister)
        .with_nested_extractor(extractor);
    let mut harness = harness(app);
    harness.state_mut().dispatch(Command::OpenArchive(
        PathBuf::from(ARCHIVE),
        Some("parent-pw".into()),
    ));
    wait_until(&mut harness, |harness| {
        harness.state().archive_path().is_some()
    });
    assert_eq!(names(&harness), ["..", "dir"]);

    harness.state_mut().dispatch(Command::Activate(1));
    harness.step();
    assert_eq!(names(&harness), ["..", "inner.7z", "notes.txt"]);
    harness.state_mut().dispatch(Command::Activate(1));
    wait_until(&mut harness, |harness| {
        harness
            .state()
            .display_path()
            .ends_with("sample.7z/dir/inner.7z")
    });
    assert_eq!(harness.state().archive_path(), Some(Path::new(ARCHIVE)));
    assert_eq!(names(&harness), ["..", "deep.txt"]);
    let (parent, member, password, dest) = calls.lock().unwrap()[0].clone();
    assert_eq!(parent, Path::new(ARCHIVE));
    assert_eq!(member, "dir/inner.7z");
    assert_eq!(password.as_deref(), Some("parent-pw"));
    assert!(dest.join(member).is_file());

    harness.state_mut().dispatch(Command::Up);
    harness.step();
    assert_eq!(harness.state().display_path(), format!("{ARCHIVE}/dir"));
    assert_eq!(names(&harness), ["..", "inner.7z", "notes.txt"]);
    assert!(!dest.exists(), "the extracted temp folder was not removed");

    harness.state_mut().dispatch(Command::Up);
    harness.step();
    assert_eq!(harness.state().display_path(), ARCHIVE);
    harness.state_mut().dispatch(Command::Up);
    harness.step();
    assert!(harness.state().archive_path().is_none());
    assert_eq!(harness.state().path, PathBuf::from(FOLDER));
}

#[test]
fn a_plain_file_inside_an_archive_is_not_treated_as_a_nested_archive() {
    let calls = Arc::new(Mutex::new(0));
    let seen = calls.clone();
    let extractor: NestedExtractor = Arc::new(move |_, _, _, _| {
        *seen.lock().unwrap() += 1;
        Ok(())
    });
    let lister: ArchiveLister = Arc::new(|_, _| Ok(vec![entry("notes.txt")]));
    let app = App::with_entries(PathBuf::from(FOLDER), Vec::new())
        .with_archive_lister(lister)
        .with_nested_extractor(extractor);
    let mut harness = harness(app);
    harness
        .state_mut()
        .dispatch(Command::OpenArchive(PathBuf::from(ARCHIVE), None));
    wait_until(&mut harness, |harness| {
        harness.state().archive_path().is_some()
    });
    harness.state_mut().dispatch(Command::Activate(1));
    harness.step();
    assert_eq!(*calls.lock().unwrap(), 0);
    assert_eq!(harness.state().display_path(), ARCHIVE);
    assert_eq!(harness.state().error().as_deref(), None);
}
