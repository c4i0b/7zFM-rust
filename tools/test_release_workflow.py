import re
import unittest
from pathlib import Path

WORKFLOW = Path(__file__).parent.parent / ".github" / "workflows" / "release.yml"


def job_block(name: str) -> str:
    text = WORKFLOW.read_text()
    match = re.search(rf"^  {re.escape(name)}:\n(.*?)(?=^  [a-z][a-z0-9-]*:|\Z)",
                      text, re.M | re.S)
    if not match:
        raise AssertionError(f"no job {name} in release.yml")
    return match.group(1)


class ReleaseWorkflow(unittest.TestCase):
    def test_release_job_is_driven_by_the_linux_gate_and_smoke_only(self):
        block = job_block("release")
        needs = re.search(r"^    needs: \[([^\]]+)\]", block, re.M).group(1)
        self.assertIn("build", needs)
        self.assertIn("linux-smoke", needs)
        self.assertNotIn("windows", needs)

    def test_release_job_packages_only_the_asset_it_publishes(self):
        block = job_block("release")
        self.assertNotIn("ARTIFACT_WINDOWS", block)
        self.assertNotIn("ASSET_WINDOWS", block)
        call = re.search(
            r"bash tools/release-notes\.sh \\\n\s*(.*?)\\\n", block, re.S
        ).group(1)
        self.assertEqual(call.strip(), '"$TAG" "$SUM_L" "$ASSET_LINUX"')

    def test_linux_asset_is_built_in_the_pinned_toolchain_image(self):
        block = job_block("build")
        self.assertIn("docker run", block)
        self.assertIn("s/^FROM //p' Containerfile", block)
        self.assertIn("cargo build --release", block)
        self.assertNotRegex(block, r"^\s{10}cargo build --release\s*$", re.M)

    def test_windows_jobs_remain_independent_gates(self):
        self.assertIn("needs: build-windows", job_block("windows-smoke"))
        self.assertTrue(job_block("build-windows"))
        self.assertIn("wine", job_block("windows-smoke"))

    def test_release_job_checks_out_the_notes_inputs(self):
        block = job_block("release")
        checkout = re.search(r"sparse-checkout: \|\n((?:\s+[^\n]+\n)+)", block).group(1)
        self.assertIn("tools", checkout)
        self.assertIn("Cargo.toml", checkout)
        self.assertIn("Containerfile", checkout)
        self.assertIn("docs/parity.md", checkout)


if __name__ == "__main__":
    unittest.main()
