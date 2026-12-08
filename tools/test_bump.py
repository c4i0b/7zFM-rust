import datetime
import io
import os
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

import bump

FIXTURE = Path(__file__).parent / "fixtures" / "cargo-update.txt"
BRANCH = f"bump/{datetime.date.today():%Y%m%d}"


class Result:
    def __init__(self, returncode=0, stdout=""):
        self.returncode = returncode
        self.stdout = stdout


class Harness:
    def __init__(self, status=" M Cargo.lock\n", gate_rc=0, push_rc=0,
                 gh_rc=0, staged="Cargo.lock\n",
                 stat=" Cargo.lock | 12 ++++----\n"):
        self.git_calls = []
        self.run_calls = []
        self.outputs = tempfile.TemporaryDirectory()
        self.output_path = Path(self.outputs.name) / "out"
        git_map = {
            ("status", "--porcelain"): Result(0, status),
            ("diff", "--cached", "--name-only"): Result(0, staged),
            ("diff", "--cached", "--stat"): Result(0, stat),
            ("push", "--force-with-lease", "-u", "origin", BRANCH):
                Result(push_rc, ""),
        }
        old_git, old_run = bump.git, bump.run
        old_output = os.environ.get("GITHUB_OUTPUT")

        def fake_git(root, *args):
            self.git_calls.append(args)
            return git_map.get(args, Result())

        def fake_run(cmd, cwd, input_=None):
            self.run_calls.append((list(cmd), input_))
            if cmd[0] == "cargo":
                return Result(0, FIXTURE.read_text())
            if cmd[1:2] == ["check"]:
                return Result(gate_rc, "fmt-check ok\nclippy ok\ntest FAILED\n")
            return Result(gh_rc,
                          "https://github.com/c4i0b/7zFM-rust/pull/9\n")

        bump.git, bump.run = fake_git, fake_run
        os.environ["GITHUB_OUTPUT"] = str(self.output_path)
        self._old = (old_git, old_run, old_output)

    def restore(self):
        bump.git, bump.run = self._old[0], self._old[1]
        if self._old[2] is None:
            os.environ.pop("GITHUB_OUTPUT", None)
        else:
            os.environ["GITHUB_OUTPUT"] = self._old[2]
        self.outputs.cleanup()

    def output(self):
        return self.output_path.read_text() if self.output_path.exists() else ""

    def git_verbs(self):
        return [args[0] for args in self.git_calls]

    def gh_calls(self):
        return [cmd for cmd, _ in self.run_calls if cmd[0] == "gh"]


class SummaryLines(unittest.TestCase):
    def test_real_fixture_lines_are_extracted(self):
        self.assertEqual(bump.summary_lines(FIXTURE.read_text()), [
            "Updating ahash v0.8.12 -> v0.8.16",
            "Updating bytemuck v1.25.0 -> v1.25.2",
            "Removing getrandom v0.3.4",
            "Removing r-efi v5.3.0",
            "Removing wasip2 v1.0.4+wasi-0.2.12",
            "Removing wit-bindgen v0.57.1",
        ])

    def test_header_and_locking_lines_are_excluded(self):
        text = ("    Updating crates.io index\n"
                "     Locking 2 packages to highest Rust 1.100.1 compatible"
                " versions\n"
                " Downgrading ahash v0.8.16 -> v0.8.12\n")
        self.assertEqual(bump.summary_lines(text), [])


class BumpFlow(unittest.TestCase):
    def run_main(self, **kw):
        harness = Harness(**kw)
        self.addCleanup(harness.restore)
        out = io.StringIO()
        with redirect_stdout(out):
            try:
                rc = bump.main()
            except SystemExit as exc:
                rc = exc.code
        return harness, rc, out.getvalue()

    def test_no_lockfile_change_prints_nothing_to_bump(self):
        harness, rc, out = self.run_main(status="")
        self.assertEqual(rc, 0)
        self.assertIn("nothing to bump", out)
        self.assertEqual(harness.git_verbs(), ["status"])
        self.assertEqual([cmd for cmd, _ in harness.run_calls],
                         [["cargo", "update"]])
        self.assertEqual(harness.output(), "")

    def test_lockfile_change_branches_commits_pushes_and_opens_pr(self):
        harness, rc, _ = self.run_main()
        self.assertEqual(rc, 0)
        self.assertIn(("checkout", "-B", BRANCH), harness.git_calls)
        self.assertIn(("add", "Cargo.lock"), harness.git_calls)
        self.assertIn("commit", harness.git_verbs())
        self.assertIn("fetch", harness.git_verbs())
        self.assertIn("push", harness.git_verbs())
        self.assertEqual(len(harness.gh_calls()), 1)
        cmd = harness.gh_calls()[0]
        self.assertEqual([cmd[0], cmd[1], cmd[2], cmd[3], cmd[5], cmd[6]],
                         ["gh", "pr", "create", "--title", "--body-file", "-"])
        body = harness.run_calls[-1][1]
        self.assertIn("Updating ahash v0.8.12 -> v0.8.16", body)
        self.assertIn("Removing getrandom v0.3.4", body)
        self.assertIn("Cargo.lock | 12", body)
        commit = next(a for a in harness.git_calls if a[0] == "commit")
        self.assertIn("Removing wit-bindgen v0.57.1", commit[4])
        self.assertIn(f"branch={BRANCH}\n", harness.output())
        self.assertIn("bumped=true\n", harness.output())

    def test_gate_failure_commits_nothing_and_opens_no_pr(self):
        harness, rc, out = self.run_main(gate_rc=1)
        self.assertNotEqual(rc, 0)
        self.assertIn("just check", rc)
        self.assertIn("test FAILED", out)
        self.assertNotIn("commit", harness.git_verbs())
        self.assertEqual(harness.gh_calls(), [])
        self.assertEqual(harness.output(), "")

    def test_git_push_failure_exits_nonzero_without_pr(self):
        harness, rc, _ = self.run_main(push_rc=1)
        self.assertNotEqual(rc, 0)
        self.assertIn("push", rc)
        self.assertEqual(harness.gh_calls(), [])
        self.assertEqual(harness.output(), "")

    def test_gh_failure_exits_nonzero_without_success_output(self):
        harness, rc, _ = self.run_main(gh_rc=1)
        self.assertNotEqual(rc, 0)
        self.assertIn("gh pr create", rc)
        self.assertEqual(harness.output(), "")

    def test_dirty_tree_beyond_cargo_lock_aborts(self):
        harness, rc, _ = self.run_main(status=" M Cargo.lock\n M README.md\n")
        self.assertNotEqual(rc, 0)
        self.assertIn("README.md", rc)
        self.assertEqual(harness.git_verbs(), ["status"])
        self.assertEqual(harness.output(), "")

    def test_extra_staged_files_abort_before_commit(self):
        harness, rc, _ = self.run_main(staged="Cargo.lock\nREADME.md\n")
        self.assertNotEqual(rc, 0)
        self.assertNotIn("commit", harness.git_verbs())
        self.assertEqual(harness.gh_calls(), [])
        self.assertEqual(harness.output(), "")


if __name__ == "__main__":
    unittest.main()
