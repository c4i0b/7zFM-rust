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
    def test_release_job_waits_for_both_gates_and_both_smokes(self):
        block = job_block("release")
        needs = re.search(r"^    needs: \[([^\]]+)\]", block, re.M).group(1)
        self.assertEqual(
            sorted(item.strip() for item in needs.split(",")),
            ["build", "build-windows", "linux-smoke", "windows-smoke"],
        )

    def test_release_job_packages_both_assets_it_publishes(self):
        block = job_block("release")
        self.assertIn("ARTIFACT_WINDOWS", block)
        self.assertIn("ASSET_WINDOWS", block)
        self.assertIn("name: ${{ env.ARTIFACT_WINDOWS }}", block)
        self.assertIn("path: ${{ runner.temp }}/release-windows", block)
        call = re.search(
            r"bash tools/release-notes\.sh \\\n\s*(.*?)\\\n", block, re.S
        ).group(1)
        self.assertEqual(
            call.strip(),
            '"$TAG" "$SUM_L" "$ASSET_LINUX" "$SUM_W" "$ASSET_WINDOWS"',
        )
        publish = re.search(
            r'bash "\$GITHUB_WORKSPACE/tools/publish-release\.sh" \\\n'
            r"((?:[^\n]*\\\n)*[^\n]*)",
            block,
        ).group(1)
        self.assertIn('"$LINUX/$ASSET_LINUX"', publish)
        self.assertIn('"$WINDOWS/$ASSET_WINDOWS"', publish)

    def test_release_job_requires_both_assets_and_their_digests(self):
        block = job_block("release")
        self.assertIn('[ -f "$LINUX/$ASSET_LINUX" ]', block)
        self.assertIn('[ -f "$WINDOWS/$ASSET_WINDOWS" ]', block)
        self.assertIn('tools/sha256-digest.sh" "$LINUX/sha256.txt" "$ASSET_LINUX"', block)
        self.assertIn('tools/sha256-digest.sh" "$WINDOWS/sha256.txt" "$ASSET_WINDOWS"', block)
        self.assertIn("no digest for $ASSET_LINUX", block)
        self.assertIn("no digest for $ASSET_WINDOWS", block)
        self.assertIn("tag mismatch between build jobs", block)

    def test_linux_asset_is_built_in_the_pinned_toolchain_image(self):
        block = job_block("build")
        self.assertIn("docker run", block)
        self.assertIn("s/^FROM //p' Containerfile", block)
        self.assertIn("cargo build --release", block)
        self.assertNotRegex(block, r"^\s{10}cargo build --release\s*$", re.M)

    def test_windows_smoke_gates_the_windows_asset_it_packages(self):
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
