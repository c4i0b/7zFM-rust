#!/usr/bin/env python3
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ARCH = ROOT / "docs" / "architecture.md"
SRC = ROOT / "crates" / "sevenz-fm" / "src"
BACKTICK = re.compile(r"`([^`]+)`")
REQUIRED = (
    "Menu bar",
    "Toolbar",
    "Status cells",
    "Address row",
    "Sidebar",
    "Tree row",
    "Detail header",
    "Detail row",
    "Selection band",
    "Column visibility",
    "Modal window",
    "Dialog label",
    "Masked password",
    "Choice button",
    "Combo choice",
    "Progress body",
    "Properties and Messages",
    "Folder history",
    "About body",
    "Options pages",
    "Add dialog",
    "Overwrite detail",
)


def surface_rows():
    lines = ARCH.read_text().splitlines()
    start = lines.index("## UI surface ownership") + 1
    rows = []
    for line in lines[start:]:
        if line.startswith("## "):
            break
        if not line.startswith("| ") or line.startswith("| Surface") or line.startswith("|---"):
            continue
        cells = [cell.strip() for cell in line.split("|")[1:-1]]
        rows.append((cells[0], cells[1]))
    return rows


def source(name):
    return (SRC / name).read_text()


def function_body(name, fn):
    text = source(name)
    start = text.index(f"pub fn {fn}(")
    end = text.find("\npub fn ", start + 1)
    return text[start:] if end == -1 else text[start:end]


class UiSurfaceMapTest(unittest.TestCase):
    def test_table_is_complete_and_unique(self):
        rows = surface_rows()
        self.assertGreaterEqual(len(rows), 24)
        surfaces = [surface for surface, _ in rows]
        self.assertEqual(len(surfaces), len(set(surfaces)))
        for required in REQUIRED:
            self.assertTrue(
                any(required in surface for surface in surfaces),
                f"missing surface row: {required}",
            )

    def test_every_named_component_exists(self):
        components = "".join(source(name) for name in ("ui_kit.rs", "chrome.rs", "theme.rs"))
        for surface, owner in surface_rows():
            for token in BACKTICK.findall(owner):
                self.assertIn(
                    f"pub fn {token}",
                    components,
                    f"{surface}: no component named {token}",
                )

    def test_inline_rows_carry_a_reason(self):
        for surface, owner in surface_rows():
            if "inline" in owner:
                self.assertIn("—", owner, f"{surface}: inline row needs a reason")
                self.assertTrue(
                    owner.split("—", 1)[1].strip(),
                    f"{surface}: inline row needs a reason",
                )

    def test_no_window_or_popup_is_reinlined(self):
        for name in ("lib.rs", "app.rs", "dialogs.rs", "panel.rs"):
            text = source(name)
            self.assertNotIn("egui::Window::new", text, f"{name}: window shell must be a component")
            self.assertNotIn(
                "egui::Popup::context_menu",
                text,
                f"{name}: popup frame must be a component",
            )

    def test_address_row_uses_the_explicit_arrow_components(self):
        row = function_body("ui_kit.rs", "address_row")
        chrome = source("chrome.rs")
        self.assertIn("chrome::parent_arrow(", row, "parent action must use the arrow icon")
        self.assertIn("chrome::combo_arrow(", row, "combo arrow must be fixed down")
        self.assertNotIn("chrome::chevron(", row, "the combo must not take popup rotation state")
        self.assertNotIn("line_segment(", row, "no hand-drawn caret in the address row")
        self.assertIn("pub fn parent_arrow", chrome)
        self.assertIn("pub fn combo_arrow", chrome)
        self.assertIn("chevron(ui, toggle.center(), expanded", chrome)
        self.assertIn("expanded,", chrome)

    def test_menu_shell_stays_at_its_pinned_site(self):
        self.assertEqual(source("app.rs").count("ui_kit::menu_bar("), 1)
        self.assertEqual(source("app.rs").count('egui::Panel::top("menubar")'), 1)
        self.assertNotIn("egui::Panel::bottom", source("app.rs"))
        owners = dict(surface_rows())
        self.assertIn("inline", owners["Menu bar shell"])

    def test_toolbar_has_no_hand_rolled_texture_slots(self):
        text = source("ui_kit.rs")
        self.assertNotIn("struct Icons", text)
        self.assertNotIn("Option<egui::TextureHandle>", text)
        self.assertNotIn("ui.painter().image(", text)
        self.assertNotIn("Button::image(", text)
        self.assertIn("load_texture_cached(", text)
        self.assertIn("egui::Image::new(&texture).paint_at(", text)
        self.assertNotIn("Icons", source("lib.rs"))
        self.assertNotIn("pub icons:", source("app.rs"))


if __name__ == "__main__":
    unittest.main()
