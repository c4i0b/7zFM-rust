use std::path::PathBuf;

use egui::Key;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sevenz_fm_core::FsEntry;
use sevenz_fm_next::{App, Command, render, setup_test};

fn entry(name: &str, is_dir: bool) -> FsEntry {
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

fn app() -> App {
    App::with_entries(
        PathBuf::from("/home/caio/Downloads"),
        vec![
            entry("Documents", true),
            entry("alpha.txt", false),
            entry("beta.txt", false),
            entry("gamma.md", false),
            entry("zeta.rs", false),
        ],
    )
}

fn harness() -> Harness<'static, App> {
    Harness::builder()
        .with_size([1280.0, 800.0])
        .with_context_setup(setup_test)
        .build_ui_state(render, app())
}

fn keys(app: &App) -> Vec<u64> {
    app.table.selection.keys().collect()
}

fn click(harness: &mut Harness<'static, App>, label: &str, modifiers: egui::Modifiers) {
    harness
        .root()
        .get_by_label(label)
        .click_modifiers(modifiers);
    harness.run();
}

#[test]
fn ctrl_click_toggles_and_a_plain_click_replaces_the_selection() {
    let mut harness = harness();
    harness.run();
    click(&mut harness, "alpha.txt", egui::Modifiers::NONE);
    assert_eq!(keys(harness.state()), [1]);
    click(&mut harness, "beta.txt", egui::Modifiers::COMMAND);
    assert_eq!(keys(harness.state()), [1, 2]);
    click(&mut harness, "gamma.md", egui::Modifiers::COMMAND);
    assert_eq!(keys(harness.state()), [1, 2, 3]);
    click(&mut harness, "beta.txt", egui::Modifiers::COMMAND);
    assert_eq!(keys(harness.state()), [1, 3]);
    click(&mut harness, "Documents", egui::Modifiers::NONE);
    assert_eq!(keys(harness.state()), [0]);
}

#[test]
fn shift_click_selects_the_contiguous_range_from_the_anchor() {
    let mut harness = harness();
    harness.run();
    click(&mut harness, "alpha.txt", egui::Modifiers::NONE);
    click(&mut harness, "gamma.md", egui::Modifiers::SHIFT);
    assert_eq!(keys(harness.state()), [1, 2, 3]);
    click(&mut harness, "Documents", egui::Modifiers::SHIFT);
    assert_eq!(keys(harness.state()), [0, 1]);
}

#[test]
fn ctrl_a_and_shift_minus_select_and_deselect_everything() {
    let mut harness = harness();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    harness.run();
    assert_eq!(keys(harness.state()), [0, 1, 2, 3, 4]);
    harness.key_press_modifiers(egui::Modifiers::SHIFT, Key::Minus);
    harness.run();
    assert!(keys(harness.state()).is_empty());
    assert_eq!(harness.state().last_command, Some(Command::DeselectAll));
}

#[test]
fn invert_selection_flips_every_real_row() {
    let mut harness = harness();
    harness.run();
    click(&mut harness, "alpha.txt", egui::Modifiers::NONE);
    harness.state_mut().dispatch(Command::InvertSelection);
    assert_eq!(keys(harness.state()), [0, 2, 3, 4]);
    assert_eq!(harness.state().last_command, Some(Command::InvertSelection));
    harness.state_mut().dispatch(Command::InvertSelection);
    assert_eq!(keys(harness.state()), [1]);
}

#[test]
fn select_by_type_follows_the_focused_row() {
    let mut harness = harness();
    harness.run();
    click(&mut harness, "alpha.txt", egui::Modifiers::NONE);
    harness.state_mut().dispatch(Command::SelectByType(true));
    assert_eq!(keys(harness.state()), [1, 2]);
    harness.state_mut().dispatch(Command::SelectByType(false));
    assert!(keys(harness.state()).is_empty());
    click(&mut harness, "Documents", egui::Modifiers::NONE);
    harness.state_mut().dispatch(Command::SelectByType(true));
    assert_eq!(keys(harness.state()), [0]);
}

#[test]
fn selection_dialog_selects_and_deselects_by_mask() {
    let mut harness = harness();
    harness.run();
    harness.get_by_label("Edit").click();
    harness.run();
    harness.get_by_label("Select...").click();
    harness.run();
    assert!(
        harness
            .root()
            .query_all_by_role(Role::TextInput)
            .any(|node| node.accesskit_node().label().as_deref() == Some("Mask:"))
    );
    harness.state_mut().select_dialog.mask = "*.md".into();
    harness.get_by_label("OK").click();
    harness.run();
    assert_eq!(keys(harness.state()), [3]);
    harness.get_by_label("Edit").click();
    harness.run();
    harness.get_by_label("Deselect...").click();
    harness.run();
    harness.state_mut().select_dialog.mask = "*".into();
    harness.get_by_label("OK").click();
    harness.run();
    assert!(keys(harness.state()).is_empty());
}

#[test]
fn plus_and_alt_plus_open_the_mask_and_type_commands() {
    let mut harness = harness();
    harness.run();
    click(&mut harness, "beta.txt", egui::Modifiers::NONE);
    harness.key_press(Key::Plus);
    harness.run();
    assert!(harness.state().select_dialog.open);
    assert_eq!(
        harness.state().last_command,
        Some(Command::RequestSelectByMask(true))
    );
    harness.get_by_label("Cancel").click();
    harness.run();
    assert!(!harness.state().select_dialog.open);
    harness.key_press_modifiers(egui::Modifiers::ALT, Key::Plus);
    harness.run();
    assert_eq!(keys(harness.state()), [1, 2]);
    assert_eq!(
        harness.state().last_command,
        Some(Command::SelectByType(true))
    );
}

#[test]
fn arrow_keys_move_focus_and_shift_extends_the_range() {
    let mut harness = harness();
    harness.run();
    click(&mut harness, "alpha.txt", egui::Modifiers::NONE);
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert_eq!(harness.state().table.selection.cursor(), Some(2));
    assert_eq!(keys(harness.state()), [2]);
    harness.key_press(Key::ArrowUp);
    harness.run();
    assert_eq!(harness.state().table.selection.cursor(), Some(1));
    harness.key_press_modifiers(egui::Modifiers::SHIFT, Key::ArrowDown);
    harness.run();
    assert_eq!(harness.state().table.selection.cursor(), Some(2));
    assert_eq!(keys(harness.state()), [1, 2]);
}

#[test]
fn home_end_and_page_keys_move_focus_to_the_expected_row() {
    let mut harness = harness();
    harness.run();
    click(&mut harness, "Documents", egui::Modifiers::NONE);
    for (key, expected) in [
        (Key::End, Some(4)),
        (Key::Home, Some(0)),
        (Key::PageDown, Some(4)),
        (Key::PageUp, Some(0)),
    ] {
        harness.key_press(key);
        harness.run();
        assert_eq!(
            harness.state().table.selection.cursor(),
            expected,
            "{key:?}"
        );
    }
}

#[test]
fn insert_toggles_the_focused_row() {
    let mut harness = harness();
    harness.run();
    click(&mut harness, "alpha.txt", egui::Modifiers::NONE);
    harness.key_press(Key::Insert);
    harness.run();
    assert!(keys(harness.state()).is_empty());
    assert_eq!(
        harness.state().last_command,
        Some(Command::ToggleFocusedRow)
    );
    harness.key_press(Key::Insert);
    harness.run();
    assert_eq!(keys(harness.state()), [1]);
}

#[test]
fn enter_navigates_the_focused_row_and_backspace_goes_up() {
    let mut harness = harness();
    harness.run();
    click(&mut harness, "Documents", egui::Modifiers::NONE);
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().last_command, Some(Command::Activate(0)));
    assert_eq!(
        harness.state().path,
        PathBuf::from("/home/caio/Downloads/Documents")
    );
    harness.key_press(Key::Backspace);
    harness.run();
    assert_eq!(harness.state().path, PathBuf::from("/home/caio/Downloads"));
}

#[test]
fn keyboard_shortcuts_are_ignored_while_a_dialog_is_open() {
    let mut harness = harness();
    harness.run();
    harness
        .state_mut()
        .dispatch(Command::RequestSelectByMask(true));
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    harness.run();
    assert!(keys(harness.state()).is_empty());
    assert!(harness.state().select_dialog.open);
}
