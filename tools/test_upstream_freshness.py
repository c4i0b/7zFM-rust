import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

import parity
import upstream_freshness as freshness

COMMIT = "d3296e39e1f1f92c7b41c0c3848e65640428d42d"
CATALOG_TEXT = """
[meta]
upstream_commit = "%s"
upstream_tag = "26.06"
sevenz_version = "26.06"
""" % COMMIT


class Result:
    def __init__(self, returncode=0, stdout=""):
        self.returncode = returncode
        self.stdout = stdout


class FreshnessTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        (self.root / "Containerfile").write_text("ARG SEVENZ_VERSION=26.06\n")
        self.catalog = parity.parse_catalog(CATALOG_TEXT)
        self.calls = []

    def tearDown(self):
        self.temp.cleanup()

    def runner(self, tags=("26.06",), commit=COMMIT, fail=False):
        def fake(cmd):
            self.calls.append(cmd)
            if fail:
                return Result(1, "network unreachable")
            if "--tags" in cmd:
                return Result(0, "".join(
                    f"{COMMIT}\trefs/tags/{tag}\n" for tag in tags))
            return Result(0, f"{commit}\trefs/tags/26.06\n")
        return fake

    def gh(self, issues="[]"):
        def fake(cmd):
            self.calls.append(cmd)
            if cmd[0] == "issue" and cmd[1] == "list":
                return Result(0, issues)
            return Result(0, "https://github.com/example/issue/1\n")
        return fake

    def test_up_to_date_needs_no_issue(self):
        status, detail = freshness.compare(self.catalog, self.root, self.runner())
        self.assertEqual(status, "UP_TO_DATE")
        self.assertIn("26.06", detail)

    def test_newer_upstream_tag_creates_one_issue(self):
        status, detail = freshness.compare(
            self.catalog, self.root, self.runner(tags=("26.06", "26.07")))
        self.assertEqual(status, "UPSTREAM_CHANGED")
        self.assertIn("26.07", detail)
        freshness.report(status, detail, self.catalog, self.root,
                         self.runner(tags=("26.06", "26.07")),
                         self.gh(), create=True)
        self.assertEqual(sum(1 for c in self.calls if c[:2] == ["issue", "create"]), 1)

    def test_existing_bot_issue_suppresses_a_duplicate(self):
        issues = '[{"number": 7, "author": {"login": "github-actions[bot]"}}]'
        freshness.report("UPSTREAM_CHANGED", "newer tag 26.07", self.catalog,
                         self.root, self.runner(), self.gh(issues), create=True)
        self.assertFalse(any(c[:2] == ["issue", "create"] for c in self.calls))

    def test_issue_by_another_author_does_not_suppress(self):
        issues = '[{"number": 7, "author": {"login": "a-human"}}]'
        freshness.report("UPSTREAM_CHANGED", "newer tag 26.07", self.catalog,
                         self.root, self.runner(), self.gh(issues), create=True)
        self.assertTrue(any(c[:2] == ["issue", "create"] for c in self.calls))

    def test_unavailable_is_inconclusive_and_silent(self):
        status, detail = freshness.compare(self.catalog, self.root,
                                           self.runner(fail=True))
        self.assertEqual(status, "UPSTREAM_UNAVAILABLE")
        freshness.report(status, detail, self.catalog, self.root,
                         self.runner(fail=True), self.gh(), create=True)
        self.assertFalse(any(c[:2] == ["issue", "create"] for c in self.calls))

    def test_network_read_is_retried(self):
        calls = []

        def flaky(cmd):
            calls.append(cmd)
            return (Result(1, "timeout") if len(calls) == 1
                    else self.runner()(cmd))

        status, _ = freshness.compare(self.catalog, self.root, flaky, attempts=2)
        self.assertEqual(status, "UP_TO_DATE")
        self.assertEqual(len(calls), 3)

    def test_gh_failure_is_not_swallowed(self):
        def broken(cmd):
            return Result(1, "gh: auth required")

        with self.assertRaises(RuntimeError):
            freshness.report("UPSTREAM_CHANGED", "newer tag 26.07", self.catalog,
                             self.root, self.runner(), broken, create=True)


if __name__ == "__main__":
    unittest.main()
