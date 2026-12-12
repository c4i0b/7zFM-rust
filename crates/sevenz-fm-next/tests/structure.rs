use std::path::PathBuf;

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, Node};
use sevenz_fm_core::FsEntry;
use sevenz_fm_next::{App, Command, render, setup_test};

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
    let items = labels(harness.root().query_all_by_role(Role::MenuItem));
    assert!(items.iter().any(|label| label == "Open archive…"));
    insta::assert_snapshot!(items.join("\n"));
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
fn long_lists_scroll_and_virtualize_rows() {
    let names: Vec<String> = (0..100).map(|index| format!("item {index:03}")).collect();
    let entries = names
        .iter()
        .map(|name| entry(name, false, Some(1), None))
        .collect();
    let mut harness = Harness::builder()
        .with_size([1280.0, 800.0])
        .with_context_setup(setup_test)
        .build_ui_state(render, App::with_entries(PathBuf::from("/tmp"), entries));
    harness.run();
    assert!(
        harness.root().query_by_label("item 099").is_none(),
        "the list drew every row instead of virtualizing"
    );
    harness.event(egui::Event::PointerMoved(egui::pos2(600.0, 400.0)));
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -6000.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Default::default(),
    });
    harness.run_steps(12);
    assert!(
        harness.root().query_by_label("item 099").is_some(),
        "scrolling did not reveal the last row"
    );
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
    assert!(field.width() > 1000.0, "address field did not fill the row");
    assert!(
        field.max.x > 1240.0,
        "address field did not reach the right edge"
    );
    assert!(
        harness.root().query_by_label("Open folder").is_none(),
        "the unused address arrow is still present"
    );
}

fn glyph(name: &str, dark: bool) -> String {
    let style = if dark {
        iconflow::Style::Filled
    } else {
        iconflow::Style::Outline
    };
    let icon = iconflow::try_icon(
        iconflow::Pack::Remixicon,
        name,
        style,
        iconflow::Size::Regular,
    )
    .unwrap();
    char::from_u32(icon.codepoint).unwrap().to_string()
}

fn choose_mode(harness: &mut Harness<'static, App>, mode: &str) {
    harness.get_by_label("View").click();
    harness.run();
    harness.get_by_label("Appearance").click();
    harness.run();
    harness.get_by_label(mode).click();
    harness.run();
}

#[test]
fn file_rows_use_remix_icons_that_follow_the_mode() {
    let mut harness = harness();
    harness.run();
    choose_mode(&mut harness, "Light");
    for name in ["folder", "file-zip", "file-text"] {
        assert!(
            harness.root().query_by_label(&glyph(name, false)).is_some(),
            "no light icon for {name}"
        );
    }

    choose_mode(&mut harness, "Dark");
    for name in ["folder", "file-zip", "file-text"] {
        assert!(
            harness.root().query_by_label(&glyph(name, true)).is_some(),
            "no dark icon for {name}"
        );
        assert!(
            harness.root().query_by_label(&glyph(name, false)).is_none(),
            "the light icon for {name} stayed in dark mode"
        );
    }
}

#[test]
fn appearance_menu_switches_the_theme_preference() {
    let mut harness = harness();
    harness.run();
    assert_eq!(harness.state().mode, egui::ThemePreference::System);
    harness.get_by_label("View").click();
    harness.run();
    harness.get_by_label("Appearance").click();
    harness.run();
    harness.get_by_label("Dark").click();
    harness.run();
    assert_eq!(harness.state().mode, egui::ThemePreference::Dark);
}

#[test]
fn dispatch_selects_and_deselects_rows() {
    let mut app = app();
    app.dispatch(Command::SelectAll);
    assert_eq!(app.table.selection.len(), 3);
    app.dispatch(Command::DeselectAll);
    assert_eq!(app.table.selection.len(), 0);
    assert_eq!(app.last_command, Some(Command::DeselectAll));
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
