import subprocess
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
HELPER = REPO / "tools" / "sha256-digest.sh"
WORKFLOW = REPO / ".github" / "workflows" / "release.yml"

DIGEST = "2a3a48022037148a90aa276d7e78569ab02468c2285ecb1208846ebadbcc8d9b"
NAME = "7zfm-rust-v0.2.0-windows-x86-64.exe"


class Sha256Digest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.sumfile = Path(self.tmp.name) / "sha256.txt"

    def lookup(self, content):
        self.sumfile.write_bytes(content)
        return subprocess.run(["sh", str(HELPER), str(self.sumfile), NAME],
                              capture_output=True, text=True)

    def test_reads_a_standard_sha256sum_line(self):
        result = self.lookup(f"{DIGEST}  {NAME}\n".encode())
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), DIGEST)

    def test_reads_a_git_bash_binary_mode_line_with_crlf(self):
        result = self.lookup(f"{DIGEST} *{NAME}\r\n".encode())
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), DIGEST)

    def test_ignores_other_assets_in_the_same_file(self):
        content = ("a" * 64 + "  other-asset\n"
                   + f"{DIGEST} *{NAME}\r\n").encode()
        result = self.lookup(content)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), DIGEST)

    def test_a_missing_asset_fails_loud(self):
        result = self.lookup(f"{DIGEST}  other-asset\n".encode())
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertIn(NAME, result.stderr)

    def test_release_job_looks_up_both_digests_with_the_helper(self):
        text = WORKFLOW.read_text()
        self.assertIn("tools/sha256-digest.sh", text)
        self.assertIn('"$LINUX/sha256.txt" "$ASSET_LINUX"', text)
        self.assertIn('"$WINDOWS/sha256.txt" "$ASSET_WINDOWS"', text)
        self.assertNotIn("awk -v name=", text)


if __name__ == "__main__":
    unittest.main()
