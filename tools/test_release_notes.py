import re
import subprocess
import sys
import unittest
from pathlib import Path

REPO = Path(__file__).parent.parent
NOTES = REPO / "tools" / "release-notes.sh"


def workspace_version() -> str:
    text = (REPO / "Cargo.toml").read_text()
    return re.search(r'^version = "(.+)"', text, re.M).group(1)


def git_sha() -> str:
    return subprocess.run(["git", "-C", str(REPO), "rev-parse", "HEAD"],
                          capture_output=True, text=True,
                          check=True).stdout.strip()


def run_notes(tag: str, sha: str, asset: str, env: dict | None = None):
    full_env = {"PATH": "/usr/bin:/bin:/usr/local/bin"}
    if env:
        full_env.update(env)
    return subprocess.run(
        ["bash", str(NOTES), tag, sha, asset],
        capture_output=True, text=True, check=True, env=full_env).stdout


class ReleaseNotes(unittest.TestCase):
    def test_notes_carry_live_version_tag_sha_and_asset(self):
        version = workspace_version()
        out = run_notes(f"v{version}", "deadbeef" * 8,
                        f"7zfm-rust-v{version}-linux-x86-64")
        self.assertIn(f"v{version}", out)
        self.assertIn(version, out)
        self.assertIn("deadbeef" * 8, out)
        self.assertIn(f"7zfm-rust-v{version}-linux-x86-64", out)
        self.assertIn(git_sha()[:7], out)

    def test_version_is_read_from_cargo_never_transcribed(self):
        source = NOTES.read_text()
        self.assertNotIn(f'"{workspace_version()}"', source)
        self.assertNotIn(f"'{workspace_version()}'", source)

    def test_extra_notes_are_appended_after_a_rule(self):
        out = run_notes("v0", "a" * 64, "asset",
                        {"EXTRA_NOTES": "custom closing words"})
        self.assertRegex(out, r"\n---\n\ncustom closing words")

    def test_provenance_row_when_a_run_url_is_set(self):
        url = "https://github.com/x/y/actions/runs/1"
        out = run_notes("v0", "a" * 64, "asset",
                        {"GITHUB_RUN_URL": url})
        self.assertIn(url, out)
        bare = run_notes("v0", "a" * 64, "asset")
        self.assertNotIn("Build run", bare)

    def test_requirements_mention_the_7zz_runtime_contract(self):
        out = run_notes("v0", "a" * 64, "asset")
        self.assertIn("7zz", out)
        self.assertIn("SEVENZ_FM_7ZZ", out)


if __name__ == "__main__":
    unittest.main()
