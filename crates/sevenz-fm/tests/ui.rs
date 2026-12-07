use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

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
fn clicking_a_row_toggles_selection() {
    let mut harness = state_harness(app());
    harness.run();
    harness.root().get_by_label("hello.txt").click();
    harness.run();
    assert!(harness.state().selected.contains("hello.txt"));
    harness.root().get_by_label("hello.txt").click();
    harness.run();
    assert!(!harness.state().selected.contains("hello.txt"));
}

#[test]
fn extract_without_destination_or_selection_fails_loud() {
    let mut harness = state_harness(app());
    harness.run();
    harness.root().get_by_label("Extract selection").click();
    harness.run();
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
