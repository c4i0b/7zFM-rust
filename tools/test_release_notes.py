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


def containerfile_version() -> str:
    text = (REPO / "Containerfile").read_text()
    return re.search(r"^ARG SEVENZ_VERSION=(.+)$", text, re.M).group(1)


def parity_counts() -> dict:
    text = (REPO / "docs" / "parity.md").read_text()
    counts = re.search(r"<!-- parity-counts: ([^>]+) -->", text).group(1)
    return dict(item.split("=", 1) for item in counts.split("; "))


def run_notes(tag: str, sha: str, asset: str, env: dict | None = None,
              extra: tuple[str, ...] = ()):
    full_env = {"PATH": "/usr/bin:/bin:/usr/local/bin"}
    if env:
        full_env.update(env)
    return subprocess.run(
        ["bash", str(NOTES), tag, sha, asset, *extra],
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

    def test_two_asset_notes_carry_both_assets_and_digests(self):
        linux_asset = "7zfm-rust-v0-linux-x86-64"
        windows_asset = "7zfm-rust-v0-windows-x86-64.exe"
        out = run_notes("v0", "a" * 64, linux_asset,
                        extra=("b" * 64, windows_asset))
        self.assertIn(linux_asset, out)
        self.assertIn("a" * 64, out)
        self.assertIn(windows_asset, out)
        self.assertIn("b" * 64, out)
        self.assertIn("7z.exe", out)

    def test_second_asset_requires_both_its_sha_and_its_name(self):
        with self.assertRaises(subprocess.CalledProcessError) as failure:
            run_notes("v0", "a" * 64, "asset", extra=("b" * 64,))
        self.assertIn("second asset needs both", failure.exception.stderr)

    def test_notes_name_the_exact_7zz_version_from_the_containerfile(self):
        version = containerfile_version()
        out = run_notes("v0", "a" * 64, "asset")
        self.assertIn(f"7zz {version}", out)
        self.assertNotIn(f"7zz {version}", NOTES.read_text())

    def test_notes_state_the_measured_parity_picture_from_parity_md(self):
        counts = parity_counts()
        out = run_notes("v0", "a" * 64, "asset")
        self.assertIn(f"{counts['applicable']} applicable", out)
        self.assertIn(f"{counts['effect-pinned']} effect-pinned", out)
        self.assertIn(f"{counts['wired']} wired", out)
        self.assertIn(f"{counts['intentional-diff']} intentional differences", out)
        self.assertIn(f"{counts['gap']} gaps", out)
        self.assertIn("upper bound", out)

    def test_single_asset_notes_disclose_the_windows_gap(self):
        out = run_notes("v0", "a" * 64, "linux-asset")
        self.assertIn("Windows asset is not published", out)
        dual = run_notes("v0", "a" * 64, "linux-asset",
                         extra=("b" * 64, "windows-asset.exe"))
        self.assertNotIn("Windows asset is not published", dual)

    def test_single_asset_notes_do_not_claim_a_stale_windows_gate_failure(self):
        out = run_notes("v0", "a" * 64, "linux-asset")
        self.assertNotIn("T28", out)
        self.assertNotIn("still failing", out)

    def test_two_asset_notes_state_both_assets_are_verified(self):
        dual = run_notes("v0", "a" * 64, "linux-asset",
                         extra=("b" * 64, "windows-asset.exe"))
        self.assertIn("Both assets ship", dual)
        self.assertIn("--smoke", dual)
        self.assertIn("wine", dual)
        self.assertIn("not GUI parity", dual)
        single = run_notes("v0", "a" * 64, "linux-asset")
        self.assertNotIn("Both assets ship", single)

    def test_notes_state_the_as_is_limitations(self):
        out = run_notes("v0", "a" * 64, "asset")
        self.assertIn("wine", out)
        self.assertNotIn("core-only APIs", out)
        self.assertIn("GUI commands", out)
        self.assertIn("core integration", out)


if __name__ == "__main__":
    unittest.main()
