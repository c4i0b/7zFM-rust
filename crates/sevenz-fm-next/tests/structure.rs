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
