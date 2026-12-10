import struct
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

import parity

CATALOG = """
[meta]
upstream_commit = "d3296e39e1f1f92c7b41c0c3848e65640428d42d"
upstream_tag = "26.06"
sevenz_version = "26.06"

[[rows]]
id = "M-OPEN"
kind = "menu"
area = "file-manager"
caption = "&Open"
parent = "IDM_FILE"
command_id = "IDM_OPEN"
priority = "P0"
applicable = true
status = "effect-pinned"
history = ["catalogued", "wired", "effect-pinned"]
source = "CPP/7zip/UI/FileManager/resource.rc:37"
condition = ""
extraction = "rc"
evidence = ["7zz 26.06"]
test = "open_effect_parity_m_open"
command = "OpenArchive"
note = ""
decision = ""
fixture = ""
ignored = false

[[extensions]]
id = "EXT-TREE"
title = "Folder tree pane"
area = "file-manager/navigation"
decision = "keep"
owner_reference = "docs/decisions.md#t11-revisit-tree-pane-extension"
evidence = "docs/parity.md#extensions"
"""


class ExtensionTest(unittest.TestCase):
    def setUp(self):
        self.catalog = parity.parse_catalog(CATALOG)
        self.checklist = parity.render(self.catalog)
        self.tests = parity.parse_test_list(
            "open_effect_parity_m_open: test\nother_test: test\n")
        self.commands = {"OpenArchive", "ToggleSelection"}

    def validated(self, catalog, checklist=None):
        return parity.validate(catalog, checklist or parity.render(catalog),
                               self.tests, self.commands,
                               Path(tempfile.gettempdir()))

    def extension(self, **changes):
        ext = dict(self.catalog["extensions"][0])
        ext.update(changes)
        return {**self.catalog, "extensions": [ext]}

    def test_extensions_are_excluded_from_counts_and_tags(self):
        without = {**self.catalog, "extensions": []}
        self.assertEqual(parity.counts(without), parity.counts(self.catalog))
        self.assertEqual(parity.counts_line(without),
                         parity.counts_line(self.catalog))
        self.assertEqual(parity.check_tags(["open_effect_parity_m_open"],
                                           without), [])
        errors = parity.check_tags(["open_effect_parity_ext_tree"], self.catalog)
        self.assertTrue(any("not in the catalog" in e for e in errors), errors)

    def test_extensions_table_is_generated_and_validated(self):
        self.assertIn("## Extensions (ours, excluded from upstream coverage)",
                      self.checklist)
        for expected in ("EXT-TREE", "Folder tree pane", "keep",
                         "docs/decisions.md#t11-revisit-tree-pane-extension"):
            self.assertIn(expected, self.checklist)
        self.assertEqual(self.validated(self.catalog), [])
        stale = self.checklist.replace("| `EXT-TREE` |", "| `EXT-OTHER` |")
        errors = parity.validate(self.catalog, stale, self.tests, self.commands,
                                 Path(tempfile.gettempdir()))
        self.assertTrue(any("stale" in e for e in errors), errors)

    def test_all_extension_decisions_are_accepted(self):
        for decision in ("keep", "remove", "defer"):
            self.assertEqual(self.validated(self.extension(decision=decision)), [],
                             decision)

    def test_duplicate_extension_id_is_rejected(self):
        ext = self.catalog["extensions"][0]
        errors = self.validated({**self.catalog, "extensions": [ext, dict(ext)]})
        self.assertTrue(any("duplicate extension" in e for e in errors), errors)

    def test_unsupported_extension_decision_is_rejected(self):
        errors = self.validated(self.extension(decision="ship"))
        self.assertTrue(any("decision" in e for e in errors), errors)

    def test_extension_without_evidence_or_owner_reference_is_rejected(self):
        for field in ("evidence", "owner_reference"):
            errors = self.validated(self.extension(**{field: ""}))
            self.assertTrue(any(field in e for e in errors), errors)

    def test_write_catalog_preserves_extensions(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "catalog.toml"
            parity.write_catalog(self.catalog, path)
            reparsed = parity.parse_catalog(path.read_text())
            self.assertEqual(reparsed["extensions"], self.catalog["extensions"])


class ParityTest(unittest.TestCase):
    def setUp(self):
        self.catalog = parity.parse_catalog(CATALOG)
        self.checklist = parity.render(self.catalog)
        self.tests = parity.parse_test_list(
            "open_effect_parity_m_open: test\nother_test: test\n")
        self.commands = {"OpenArchive", "ToggleSelection"}

    def check(self, **changes):
        catalog = {**self.catalog, **changes}
        return parity.validate(catalog, parity.render(catalog), self.tests,
                               self.commands, Path(tempfile.gettempdir()))

    def test_render_is_deterministic_and_records_the_denominator(self):
        self.assertEqual(self.checklist, parity.render(self.catalog))
        self.assertIn("applicable=1", self.checklist)
        self.assertIn("effect-pinned=1", self.checklist)

    def test_stale_checklist_is_rejected(self):
        stale = self.checklist.replace("&Open", "&Opened")
        errors = parity.validate(self.catalog, stale, self.tests, self.commands,
                                 Path(tempfile.gettempdir()))
        self.assertTrue(any("stale" in error for error in errors), errors)

    def test_missing_effect_pinned_test_is_rejected(self):
        errors = parity.validate(self.catalog, self.checklist,
                                 parity.parse_test_list("other_test: test\n"),
                                 self.commands, Path(tempfile.gettempdir()))
        self.assertTrue(any("absent from cargo test" in e for e in errors), errors)

    def test_effect_pinned_test_must_carry_the_row_tag(self):
        row = dict(self.catalog["rows"][0])
        row["test"] = "open_effect"
        catalog = {**self.catalog, "rows": [row]}
        tests = parity.parse_test_list("open_effect: test\n")
        errors = parity.validate(catalog, parity.render(catalog), tests,
                                 self.commands, Path(tempfile.gettempdir()))
        self.assertTrue(any("tag" in e for e in errors), errors)

    def test_unknown_test_tag_is_rejected(self):
        errors = parity.check_tags(
            ["other_parity_m_missing"], self.catalog)
        self.assertTrue(any("not in the catalog" in e for e in errors), errors)

    def test_unknown_tag_qualifier_is_rejected(self):
        errors = parity.check_tags(
            ["open_effect_parity_m_open_bogus"], self.catalog)
        self.assertTrue(any("qualifier" in e for e in errors), errors)

    def test_task_label_tag_is_rejected(self):
        errors = parity.check_tags(
            ["open_effect_t11_m_open", "open_effect_t14_m_open"], self.catalog)
        self.assertEqual(len(errors), 2, errors)
        self.assertTrue(all("task label" in e for e in errors), errors)

    def test_cited_test_with_a_task_label_is_rejected(self):
        row = dict(self.catalog["rows"][0])
        row["test"] = "open_effect_t11_m_open"
        catalog = {**self.catalog, "rows": [row]}
        tests = parity.parse_test_list("open_effect_t11_m_open: test\n")
        errors = parity.validate(catalog, parity.render(catalog), tests,
                                 self.commands, Path(tempfile.gettempdir()))
        self.assertTrue(any("task label" in e for e in errors), errors)

    def test_duplicate_ids_are_rejected(self):
        catalog = {**self.catalog, "rows": [self.catalog["rows"][0],
                                            dict(self.catalog["rows"][0])]}
        errors = parity.validate(catalog, parity.render(catalog), self.tests,
                                 self.commands, Path(tempfile.gettempdir()))
        self.assertTrue(any("duplicate" in e.lower() for e in errors), errors)

    def test_unsupported_transition_is_rejected(self):
        row = dict(self.catalog["rows"][0])
        row["history"] = ["catalogued", "effect-pinned"]
        row["status"] = "effect-pinned"
        catalog = {**self.catalog, "rows": [row]}
        errors = parity.validate(catalog, parity.render(catalog), self.tests,
                                 self.commands, Path(tempfile.gettempdir()))
        self.assertTrue(any("transition" in e for e in errors), errors)

    def test_a_gap_closes_to_wired_with_a_decision_and_a_cited_test(self):
        row = dict(self.catalog["rows"][0])
        row["status"] = "wired"
        row["history"] = ["catalogued", "gap", "wired"]
        row["test"] = "open_parity_m_open"
        row["decision"] = "owner: match upstream, cited in decisions.md"
        catalog = {**self.catalog, "rows": [row]}
        tests = parity.parse_test_list("open_parity_m_open: test\n")
        errors = parity.validate(catalog, parity.render(catalog), tests,
                                 self.commands, Path(tempfile.gettempdir()))
        self.assertEqual(errors, [], errors)

    def test_a_revisited_intentional_difference_can_close_to_wired(self):
        row = dict(self.catalog["rows"][0])
        row["status"] = "wired"
        row["history"] = ["catalogued", "intentional-diff", "wired"]
        row["test"] = "open_parity_m_open"
        row["decision"] = ""
        catalog = {**self.catalog, "rows": [row]}
        tests = parity.parse_test_list("open_parity_m_open: test\n")
        errors = parity.validate(catalog, parity.render(catalog), tests,
                                 self.commands, Path(tempfile.gettempdir()))
        self.assertEqual(errors, [], errors)

    def test_ignored_effect_pinned_test_is_rejected(self):
        tests = parity.parse_test_list("open_effect_parity_m_open: ignored\n")
        errors = parity.validate(self.catalog, self.checklist, tests,
                                 self.commands, Path(tempfile.gettempdir()))
        self.assertTrue(any("ignored" in e for e in errors), errors)

    def test_unknown_registry_command_is_rejected(self):
        errors = parity.validate(self.catalog, self.checklist, self.tests,
                                 set(), Path(tempfile.gettempdir()))
        self.assertTrue(any("registry" in e for e in errors), errors)


class ExtractionTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        fm = self.root / "CPP" / "7zip" / "UI" / "FileManager"
        fm.mkdir(parents=True)
        (fm / "resource.rc").write_text(
            'IDM_MENU MENUEX\nBEGIN\n'
            '  POPUP "&File" MY_MENUITEM_ID(IDM_FILE)\n  BEGIN\n'
            '    MENUITEM "&Open\\tEnter", IDM_OPEN\n'
            '    MENUITEM "&Exit\\tAlt+F4", IDCLOSE\n'
            '  END\nEND\n'
            'IDB_ADD BITMAP "../../UI/FileManager/Add.bmp"\n'
            'STRINGTABLE\nBEGIN\n  IDS_OPEN "Open"\nEND\n'
            '#include "PasswordDialog.rc"\n')
        bmp = bytearray(58)
        struct.pack_into("<ii", bmp, 18, 24, 24)
        (fm / "Add.bmp").write_bytes(bmp)
        (fm / "PasswordDialog.rc").write_text("")
        (fm / "App.cpp").write_text(
            'static const CButtonInfo g_ArchiveButtons[] =\n{\n'
            '  { kMenuCmdID_Toolbar_Add, IDB_ADD, IDB_ADD2, IDS_OPEN }\n};\n')
        (fm / "PanelMenu.cpp").write_text(
            "static const UINT kSystemStartMenuID = kMenuCmdID_Plugin_Start + 400;\n")
        (fm / "MyLoadMenu.cpp").write_text("void CFileMenu::Load(HMENU hMenu) {}\n")
        help_text = (
            "7-Zip (z) 26.06\n<Commands>\n  a : Add files to archive\n"
            "  l : List contents of archive\n</Commands>\n<Switches>\n"
            "  -spd : disable wildcard matching for file names\n"
            "  -p{Password} : set Password\n</Switches>\n")
        self.help_text = help_text
        self.commit = "d3296e39e1f1f92c7b41c0c3848e65640428d42d"

    def tearDown(self):
        self.temp.cleanup()

    def extracted(self):
        return parity.extract_catalog(self.root, self.help_text, self.commit, "26.06")

    def test_menu_and_bitmap_rows_carry_source_line_and_dimensions(self):
        rows = {r["id"]: r for r in self.extracted()["rows"]}
        self.assertEqual(rows["M-OPEN"]["command_id"], "IDM_OPEN")
        self.assertEqual(rows["M-OPEN"]["accelerator"], "Enter")
        self.assertIn("resource.rc:5", rows["M-OPEN"]["source"])
        self.assertIn("M-CLOSE", rows)
        self.assertIn("24x24", " ".join(rows["BM-ADD"]["evidence"]))
        self.assertFalse(rows["M-OPEN"]["evidence"])

    def test_strings_toolbar_and_dialog_includes_are_extracted(self):
        rows = {r["id"]: r for r in self.extracted()["rows"]}
        self.assertEqual(rows["S-OPEN"]["caption"], "Open")
        self.assertEqual(rows["TB-ADD"]["command"], "kMenuCmdID_Toolbar_Add")
        self.assertIn("PasswordDialog.rc", rows["D-PASSWORDDIALOG"]["caption"])

    def test_cli_commands_and_switches_come_from_help(self):
        rows = {r["id"]: r for r in self.extracted()["rows"]}
        self.assertEqual(rows["CLI-A"]["caption"], "Add files to archive")
        self.assertEqual(rows["CLI-SW-SPD"]["command_id"], "-spd")
        self.assertEqual(rows["CLI-SW-P"]["command_id"], "-p{Password}")
        self.assertIn("26.06", self.extracted()["meta"]["sevenz_version"])

    def test_dynamic_menus_are_explicit_rows_with_a_limitation(self):
        rows = {r["id"]: r for r in self.extracted()["rows"]}
        self.assertIn("CTX-SHELL", rows)
        self.assertTrue(all(r["extraction"] == "cpp-dynamic"
                            for r in rows.values() if r["kind"] == "context"))
        self.assertIn("dynamic", parity.render(self.extracted()))


if __name__ == "__main__":
    unittest.main()
