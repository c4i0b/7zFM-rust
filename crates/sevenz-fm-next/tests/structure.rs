use std::path::PathBuf;

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, Node};
use sevenz_fm_core::FsEntry;
use sevenz_fm_next::{App, Command, LookId, render, setup_test};

fn entry(name: &str, is_dir: bool, size: Option<u64>, modified: Option<u64>) -> FsEntry {
    FsEntry {
        name: name.into(),
        is_dir,
        size,
        modified,
        created: None,
        folders: None,
        files: None,
        archive: None,
    }
}

fn app() -> App {
    App::with_entries(
        PathBuf::from("/home/caio/Downloads"),
        vec![
            entry("Documentos", true, None, Some(1_762_000_000)),
            entry("sample.7z", false, Some(2_574), Some(1_761_000_000)),
            entry("notes.txt", false, Some(412), Some(1_760_000_000)),
        ],
    )
}

fn labels<'a>(nodes: impl Iterator<Item = Node<'a>>) -> Vec<String> {
    nodes
        .filter_map(|node| node.accesskit_node().label())
        .collect()
}

fn harness() -> Harness<'static, App> {
    Harness::builder()
        .with_size([1280.0, 800.0])
        .with_context_setup(setup_test)
        .build_ui_state(render, app())
}

#[test]
fn menu_bar_keeps_the_upstream_order() {
    let mut harness = harness();
    harness.run();
    let top = ["File", "Edit", "View", "Favorites", "Tools", "Help"];
    let labels = labels(harness.root().query_all_by_role(Role::Button))
        .into_iter()
        .filter(|label| top.contains(&label.as_str()))
        .collect::<Vec<_>>();
    insta::assert_snapshot!(labels.join("\n"));
}

#[test]
fn file_menu_items_keep_the_upstream_order() {
    let mut harness = harness();
    harness.run();
    harness.get_by_label("File").click();
    harness.run();
    insta::assert_snapshot!(labels(harness.root().query_all_by_role(Role::MenuItem)).join("\n"));
}

#[test]
fn edit_menu_items_keep_the_upstream_order() {
    let mut harness = harness();
    harness.run();
    harness.get_by_label("Edit").click();
    harness.run();
    insta::assert_snapshot!(labels(harness.root().query_all_by_role(Role::MenuItem)).join("\n"));
}

#[test]
fn view_menu_items_keep_the_upstream_order() {
    let mut harness = harness();
    harness.run();
    harness.get_by_label("View").click();
    harness.run();
    insta::assert_snapshot!(labels(harness.root().query_all_by_role(Role::MenuItem)).join("\n"));
}

#[test]
fn tools_menu_items_keep_the_upstream_order() {
    let mut harness = harness();
    harness.run();
    harness.get_by_label("Tools").click();
    harness.run();
    insta::assert_snapshot!(labels(harness.root().query_all_by_role(Role::MenuItem)).join("\n"));
}

#[test]
fn help_menu_items_keep_the_upstream_order() {
    let mut harness = harness();
    harness.run();
    harness.get_by_label("Help").click();
    harness.run();
    insta::assert_snapshot!(labels(harness.root().query_all_by_role(Role::MenuItem)).join("\n"));
}

#[test]
fn toolbar_keeps_the_upstream_order() {
    let mut harness = harness();
    harness.run();
    let toolbar = ["Add", "Extract", "Test", "Copy", "Move", "Delete", "Info"];
    let labels = labels(harness.root().query_all_by_role(Role::Button))
        .into_iter()
        .filter(|label| toolbar.contains(&label.as_str()))
        .collect::<Vec<_>>();
    insta::assert_snapshot!(labels.join("\n"));
}

#[test]
fn table_shows_the_upstream_column_order() {
    let mut harness = harness();
    harness.run();
    let headers = ["Name", "Size", "Modified"];
    let labels = labels(harness.root().query_all_by_role(Role::ColumnHeader))
        .into_iter()
        .filter(|label| headers.contains(&label.as_str()))
        .collect::<Vec<_>>();
    insta::assert_snapshot!(labels.join("\n"));
}

#[test]
fn clicking_outside_the_rows_clears_the_selection() {
    let mut harness = harness();
    harness.run();
    harness.get_by_label("sample.7z").click();
    harness.run();
    assert!(!harness.state().table.selection.is_empty());
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: egui::pos2(600.0, 700.0),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        });
        harness.step();
    }
    assert!(harness.state().table.selection.is_empty());
}

#[test]
fn status_bar_is_anchored_to_the_bottom() {
    let mut harness = harness();
    harness.run();
    let node = harness.root().get_by_label_contains("object(s) selected");
    let bottom = node.rect().max.y;
    assert!((bottom - 800.0).abs() < 12.0, "status bottom was {bottom}");
}

#[test]
fn address_field_fills_the_row_with_the_button_on_the_right() {
    let mut harness = harness();
    harness.run();
    let field = harness.root().get_by_label("Address").rect();
    let button = harness.root().get_by_label("Open folder").rect();
    assert!(field.width() > 1000.0, "address field did not fill the row");
    assert!(
        button.min.x >= field.max.x,
        "field {:?}, button {:?}",
        field,
        button
    );
    assert!(
        button.max.x > 1240.0,
        "open button is not at the right edge"
    );
}

#[test]
fn rows_show_folder_archive_and_text_icons() {
    let mut harness = harness();
    harness.run();
    let icons = ["Folder", "Archive", "Text", "Code", "Image", "File"];
    let labels = labels(harness.root().query_all_by_role(Role::Image))
        .into_iter()
        .filter(|label| icons.contains(&label.as_str()))
        .collect::<Vec<_>>();
    insta::assert_snapshot!(labels.join("\n"));
}

#[test]
fn dispatch_selects_and_deselects_rows() {
    let mut app = app();
    app.dispatch(Command::SelectAll);
    assert_eq!(app.table.selection.len(), 3);
    app.dispatch(Command::DeselectAll);
    assert_eq!(app.table.selection.len(), 0);
    app.dispatch(Command::SetLook(LookId::Studio));
    assert_eq!(app.look, LookId::Studio);
    assert_eq!(app.last_command, Some(Command::SetLook(LookId::Studio)));
}

#[test]
fn opens_the_fixture_archive_and_returns_to_the_folder() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/sample.7z");
    let mut harness = Harness::builder()
        .with_size([1280.0, 800.0])
        .with_context_setup(setup_test)
        .build_ui_state(render, App::with_entries(PathBuf::from("/tmp"), Vec::new()));
    harness
        .state_mut()
        .dispatch(Command::OpenArchive(fixture.clone(), None));
    let mut opened = false;
    for _ in 0..200 {
        harness.step();
        if harness.state().archive_path().is_some() {
            opened = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(opened, "archive listing did not finish");
    assert!(
        !harness.state().is_listing(),
        "finished listing left a pending receiver"
    );
    assert!(harness.state().display_path().ends_with("sample.7z"));
    assert!(harness.state().visible_entries().len() > 1);
    harness.state_mut().dispatch(Command::Up);
    assert!(harness.state().archive_path().is_none());
}
