use egui::DroppedFile;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use sevenz_fm::{App, Command, Op, OpOutcome};
use sevenz_fm_core::{AddOptions, Backend, BackendDecision};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[derive(Debug)]
struct FakeDroppedFile {
    path: PathBuf,
}

impl DroppedFile for FakeDroppedFile {
    fn path(&self) -> &Path {
        &self.path
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        Ok(Vec::new())
    }
}

fn state_harness(app: App) -> Harness<'static, App> {
    Harness::builder()
        .with_size([500.0, 600.0])
        .with_max_steps(16)
        .build_ui_state(|ui, app: &mut App| app.render(ui), app)
}

fn derived_archive(parent: &str, name: &str) -> String {
    Path::new(parent).join(name).to_string_lossy().into_owned()
}

fn drop_files(harness: &mut Harness<'static, App>, paths: &[&str]) {
    harness.input_mut().dropped_files = paths
        .iter()
        .map(|path| {
            Arc::new(FakeDroppedFile {
                path: PathBuf::from(path),
            }) as egui::DroppedFileHandle
        })
        .collect();
    harness.run();
}

fn recording_add_runner() -> (Arc<Mutex<Vec<AddOptions>>>, sevenz_fm::OpRunnerProvider) {
    let seen = Arc::new(Mutex::new(Vec::<AddOptions>::new()));
    let recorded = seen.clone();
    let runner: sevenz_fm::OpRunnerProvider = Arc::new(move |op, _control| {
        let Op::Add(options) = op else {
            panic!("unexpected op");
        };
        recorded.lock().unwrap().push(options);
        Ok(OpOutcome::Completed)
    });
    (seen, runner)
}

#[test]
fn dropped_plain_file_prefills_the_add_dialog_and_dispatches_an_add() {
    let (seen, runner) = recording_add_runner();
    let mut app = App::new(None);
    app.op_runner = runner;
    let mut harness = state_harness(app);
    harness.run();

    drop_files(&mut harness, &["/fake/drop/todos_apps.txt"]);

    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenAddDialogForDropped {
            paths: vec!["/fake/drop/todos_apps.txt".to_owned()],
        })
    );
    assert!(harness.state().add.open);
    assert_eq!(
        harness.state().add.paths,
        vec!["/fake/drop/todos_apps.txt".to_owned()]
    );
    assert_eq!(
        harness.state().add.archive_path,
        derived_archive("/fake/drop", "todos_apps.7z")
    );
    assert!(harness.state().error.is_none());
    harness.root().get_by_label("Add to archive");

    harness
        .root()
        .get_by_label("Add to archive")
        .get_by_label("Add")
        .click();
    harness.run();
    let recorded = seen.lock().unwrap();
    assert_eq!(recorded.len(), 1);
    assert_eq!(
        recorded[0].archive,
        derived_archive("/fake/drop", "todos_apps.7z")
    );
    assert_eq!(recorded[0].paths, vec!["/fake/drop/todos_apps.txt"]);
}

#[test]
fn dropped_archive_candidate_opens_the_add_dialog_instead_of_opening_the_archive() {
    let mut harness = state_harness(App::new(None));
    harness.run();

    let dropped = derived_archive("/fake/drop", "sample.7z");
    drop_files(&mut harness, &[&dropped]);

    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenAddDialogForDropped {
            paths: vec![derived_archive("/fake/drop", "sample.7z")],
        })
    );
    assert!(harness.state().add.open);
    assert_eq!(
        harness.state().add.paths,
        vec![derived_archive("/fake/drop", "sample.7z")]
    );
    assert_eq!(
        harness.state().add.archive_path,
        derived_archive("/fake/drop", "sample.7z")
    );
    assert!(harness.state().error.is_none());
    assert!(harness.state().entries.is_empty());
}

#[test]
fn dropping_several_files_derives_the_archive_name_from_their_parent_folder() {
    let mut harness = state_harness(App::new(None));
    harness.run();

    drop_files(&mut harness, &["/fake/drop/a.txt", "/fake/drop/b.txt"]);

    assert_eq!(
        harness.state().last_command(),
        Some(&Command::OpenAddDialogForDropped {
            paths: vec!["/fake/drop/a.txt".to_owned(), "/fake/drop/b.txt".to_owned()],
        })
    );
    assert_eq!(
        harness.state().add.paths,
        vec!["/fake/drop/a.txt".to_owned(), "/fake/drop/b.txt".to_owned()]
    );
    assert_eq!(
        harness.state().add.archive_path,
        derived_archive("/fake/drop", "drop.7z")
    );
}

#[test]
fn native_wayland_renders_a_file_drop_notice() {
    let mut app = App::new(None);
    app.set_backend_decision(BackendDecision {
        backend: Backend::Wayland,
        native_wayland_notice: true,
    });
    let mut harness = state_harness(app);
    harness.run();

    harness.root().get_by_label_contains("Native Wayland");
}

#[test]
fn x11_backend_renders_no_wayland_notice() {
    let mut app = App::new(None);
    app.set_backend_decision(BackendDecision {
        backend: Backend::X11,
        native_wayland_notice: false,
    });
    let mut harness = state_harness(app);
    harness.run();

    assert!(
        harness
            .root()
            .query_by_label(
                "Native Wayland: file drop needs XWayland; launch with WAYLAND_DISPLAY unset."
            )
            .is_none()
    );
}
