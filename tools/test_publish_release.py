import hashlib
import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).parent.parent
PUBLISHER = REPO / "tools" / "publish-release.sh"

FAKE_GH = r'''#!/usr/bin/env python3
import json
import os
import sys

state_path = os.environ["FAKE_GH_STATE"]
mode = os.environ.get("FAKE_GH_MODE", "ok")
args = sys.argv[1:]
log_path = os.environ["FAKE_GH_LOG"]


def record(entry):
    with open(log_path, "a") as log:
        log.write(json.dumps(entry) + "\n")


state = {"exists": False, "assets": {}}
if os.path.exists(state_path):
    with open(state_path) as handle:
        state = json.load(handle)


def save():
    with open(state_path, "w") as handle:
        json.dump(state, handle)


def digest(path):
    import hashlib
    with open(path, "rb") as handle:
        return "sha256:" + hashlib.sha256(handle.read()).hexdigest()


def asset_files(args, start):
    files = []
    index = start
    while index < len(args):
        arg = args[index]
        if arg in ("--repo", "--target", "--title", "--notes-file"):
            index += 2
            continue
        if not arg.startswith("--"):
            files.append(arg)
        index += 1
    return files


def store(assets):
    for asset in assets:
        state["assets"][os.path.basename(asset)] = digest(asset)
    if mode == "drop_second_asset" and len(state["assets"]) > 1:
        second = sorted(state["assets"])[1]
        del state["assets"][second]
    save()


if args[:2] == ["release", "view"]:
    if "--json" not in args:
        sys.exit(0 if state["exists"] else 1)
    jq = args[args.index("--jq") + 1]
    if jq == ".assets[].name" and mode == "fail_stale_query":
        sys.stderr.write("fake gh: stale asset query failed\n")
        sys.exit(1)
    if jq == ".assets[].name":
        print("\n".join(sorted(state["assets"])))
    else:
        wrong = os.environ.get("FAKE_GH_WRONG_DIGEST", "")
        print("false")
        print(len(state["assets"]))
        for name in sorted(state["assets"]):
            value = state["assets"][name]
            if mode == "missing_digest" and name == sorted(state["assets"])[-1]:
                value = "sha256:"
            if name == wrong:
                value = "sha256:" + "0" * 64
            print(f"{name} {value}")
elif args[:2] == ["release", "create"]:
    if mode == "fail_create":
        sys.stderr.write("fake gh: create failed\n")
        sys.exit(1)
    files = asset_files(args, 3)
    record(["create", [os.path.basename(path) for path in files]])
    state["exists"] = True
    state["assets"] = {}
    store(files)
elif args[:2] == ["release", "upload"]:
    if mode == "fail_upload":
        sys.stderr.write("fake gh: upload failed\n")
        sys.exit(1)
    files = asset_files(args, 3)
    record(["upload", [os.path.basename(path) for path in files]])
    store(files)
elif args[:2] == ["release", "delete-asset"]:
    record(["delete-asset", args[3]])
    state["assets"].pop(args[3], None)
    save()
elif args[:2] == ["release", "edit"]:
    record(["edit"])
elif args[0] == "api":
    if "-X" not in args:
        print("deadbeef" * 5)
    else:
        record(["patch"])
else:
    sys.stderr.write(f"fake gh: unexpected arguments {args}\n")
    sys.exit(2)
'''


class PublishRelease(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.bin = self.root / "bin"
        self.bin.mkdir()
        (self.bin / "gh").write_text(FAKE_GH)
        (self.bin / "gh").chmod(0o755)
        self.state = self.root / "state.json"
        self.log = self.root / "gh.log"
        self.linux = self.root / "7zfm-rust-v0-linux-x86-64"
        self.windows = self.root / "7zfm-rust-v0-windows-x86-64.exe"
        self.linux.write_bytes(b"linux bytes")
        self.windows.write_bytes(b"windows bytes")
        self.notes = self.root / "notes.md"
        self.notes.write_text("release notes\n")
        self.digests = {
            self.linux.name: "sha256:" + hashlib.sha256(self.linux.read_bytes()).hexdigest(),
            self.windows.name: "sha256:" + hashlib.sha256(self.windows.read_bytes()).hexdigest(),
        }

    def run_publisher(self, mode="ok", exists=False, assets=None, wrong_digest=""):
        if exists:
            self.state.write_text(json.dumps({
                "exists": True,
                "assets": {"stale.exe": "sha256:" + "1" * 64},
            }))
        env = dict(os.environ)
        env.update({
            "PATH": str(self.bin) + os.pathsep + env["PATH"],
            "REPO": "owner/repo",
            "TARGET": "main",
            "FAKE_GH_STATE": str(self.state),
            "FAKE_GH_LOG": str(self.log),
            "FAKE_GH_MODE": mode,
            "FAKE_GH_WRONG_DIGEST": wrong_digest,
        })
        files = assets if assets is not None else [self.linux, self.windows]
        result = subprocess.run(
            ["bash", str(PUBLISHER), "v0", "7zFM-rust v0", str(self.notes),
             *(str(path) for path in files)],
            capture_output=True, text=True, env=env)
        calls = []
        if self.log.exists():
            calls = [json.loads(line) for line in self.log.read_text().splitlines() if line]
        state = json.loads(self.state.read_text()) if self.state.exists() else {}
        return result, calls, state

    def assert_failed_loud(self, result):
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertNotIn("release verified:", result.stdout)
        self.assertTrue(result.stderr.strip(), "a failure must say why")

    def test_create_publishes_both_assets_and_verifies_each_digest(self):
        result, calls, state = self.run_publisher()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual([call[0] for call in calls], ["create"])
        self.assertEqual(calls[0][1], [self.linux.name, self.windows.name])
        self.assertEqual(state["assets"], self.digests)
        self.assertIn(f"release verified: v0, 2 assets: {self.linux.name} {self.windows.name}", result.stdout)

    def test_update_uploads_both_assets_and_removes_a_stale_one(self):
        result, calls, state = self.run_publisher(exists=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual([call[0] for call in calls],
                         ["upload", "delete-asset", "edit", "patch"])
        self.assertEqual(calls[0][1], [self.linux.name, self.windows.name])
        self.assertEqual(calls[1][1], "stale.exe")
        self.assertEqual(state["assets"], self.digests)
        self.assertIn("release verified: v0, 2 assets:", result.stdout)

    def test_a_missing_asset_fails_loud(self):
        result, _, state = self.run_publisher(mode="drop_second_asset")
        self.assert_failed_loud(result)
        self.assertEqual(len(state["assets"]), 1)
        self.assertIn("assets on v0", result.stderr)

    def test_a_wrong_linux_digest_fails_loud(self):
        result, _, _ = self.run_publisher(wrong_digest=self.linux.name)
        self.assert_failed_loud(result)
        self.assertIn("missing or digest mismatch", result.stderr)

    def test_a_wrong_windows_digest_fails_loud(self):
        result, _, _ = self.run_publisher(wrong_digest=self.windows.name)
        self.assert_failed_loud(result)
        self.assertIn("missing or digest mismatch", result.stderr)

    def test_a_missing_digest_fails_loud(self):
        result, _, _ = self.run_publisher(mode="missing_digest")
        self.assert_failed_loud(result)
        self.assertIn("missing or digest mismatch", result.stderr)

    def test_a_failed_stale_asset_query_fails_the_job(self):
        result, calls, _ = self.run_publisher(exists=True, mode="fail_stale_query")
        self.assert_failed_loud(result)
        self.assertIn("fake gh: stale asset query failed", result.stderr)
        self.assertNotIn("patch", [call[0] for call in calls])

    def test_a_failed_create_fails_loud(self):
        result, _, state = self.run_publisher(mode="fail_create")
        self.assert_failed_loud(result)
        self.assertFalse(state.get("exists", False))

    def test_a_failed_upload_fails_loud(self):
        result, _, state = self.run_publisher(mode="fail_upload", exists=True)
        self.assert_failed_loud(result)
        self.assertIn("stale.exe", state["assets"])


if __name__ == "__main__":
    unittest.main()
