import hashlib
import io
import os
import re
import subprocess
import tarfile
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
SCRIPT = REPO / "tools" / "install-7zz.sh"
WORKFLOWS = REPO / ".github" / "workflows"

FAKE_CURL = r'''#!/bin/sh
echo "curl $*" >> "$FAKE_CURL_LOG"
mode="$FAKE_CURL_MODE"
case "$mode" in
    always_403)
        echo "curl: (22) The requested URL returned error: 403" >&2
        exit 22
        ;;
    fail_first:*)
        limit=${mode#fail_first:}
        if [ "$(wc -l < "$FAKE_CURL_LOG")" -le "$limit" ]; then
            echo "curl: (22) The requested URL returned error: 403" >&2
            exit 22
        fi
        ;;
esac
out=""
while [ "$#" -gt 0 ]; do
    if [ "$1" = "-o" ]; then
        out="$2"
        shift 2
    else
        shift
    fi
done
[ -n "$out" ] || { echo "fake curl: no -o target" >&2; exit 2; }
cp "$FAKE_ASSET" "$out"
'''

FAKE_GH = r'''#!/bin/sh
echo "gh $*" >> "$FAKE_GH_LOG"
if [ "$FAKE_GH_MODE" = "fail" ]; then
    echo "fake gh: 403" >&2
    exit 1
fi
dir=""
while [ "$#" -gt 0 ]; do
    if [ "$1" = "--dir" ]; then
        dir="$2"
        shift 2
    else
        shift
    fi
done
[ -n "$dir" ] || { echo "fake gh: no --dir target" >&2; exit 2; }
cp "$FAKE_ASSET" "$dir/$FAKE_ASSET_NAME"
'''

FAKE_INSTALL = r'''#!/bin/sh
echo "install $*" >> "$FAKE_INSTALL_LOG"
cp "$3" "$4"
'''

FAKE_SLEEP = r'''#!/bin/sh
echo "sleep $*" >> "$FAKE_SLEEP_LOG"
'''

FAKE_7ZZ = '#!/bin/sh\necho "7-Zip (z) 99.99 (x64)"\n'

TOKEN_STEPS = []


def setup_steps_missing_a_token():
    missing = []
    for workflow in sorted(WORKFLOWS.glob("*.yml")):
        parts = re.split(r"(?m)^  ([a-z][a-z0-9_-]*):[ \t]*$",
                         workflow.read_text())
        for job, body in zip(parts[1::2], parts[2::2]):
            job_has_token = "GH_TOKEN:" in body.split("    steps:")[0]
            for step in re.split(r"(?m)^      - ", body)[1:]:
                if "tools/ci-setup.sh" in step and not job_has_token \
                        and "GH_TOKEN:" not in step:
                    missing.append(f"{workflow.name}: {job}: {step.splitlines()[0]}")
    return missing


class Install7zz(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        tools = self.root / "tools"
        tools.mkdir()
        self.script = tools / "install-7zz.sh"
        self.script.write_text(SCRIPT.read_text())
        self.asset_name = "7z9999-linux-x64.tar.xz"
        self.asset = self.root / self.asset_name
        with tarfile.open(self.asset, "w:xz") as archive:
            body = FAKE_7ZZ.encode()
            info = tarfile.TarInfo("7zz")
            info.size = len(body)
            info.mode = 0o755
            archive.addfile(info, io.BytesIO(body))
        digest = hashlib.sha256(self.asset.read_bytes()).hexdigest()
        (self.root / "Containerfile").write_text(
            f"ARG SEVENZ_VERSION=99.99\nARG SEVENZ_SHA256={digest}\n")
        self.bin = self.root / "bin"
        self.bin.mkdir()
        self.installed = self.root / "installed"
        self.installed.mkdir()
        for name, source, mode in (
            ("curl", FAKE_CURL, 0o755),
            ("gh", FAKE_GH, 0o755),
            ("install", FAKE_INSTALL, 0o755),
            ("sleep", FAKE_SLEEP, 0o755),
            ("7zz", FAKE_7ZZ, 0o755),
        ):
            path = self.bin / name
            path.write_text(source)
            path.chmod(mode)
        self.logs = {name: self.root / f"{name}.log"
                     for name in ("curl", "gh", "install", "sleep")}

    def run_script(self, token=True, gh_mode="ok", curl_mode="ok"):
        env = dict(os.environ)
        env.update({
            "PATH": f"{self.bin}{os.pathsep}{env['PATH']}",
            "FAKE_ASSET": str(self.asset),
            "FAKE_ASSET_NAME": self.asset_name,
            "FAKE_CURL_MODE": curl_mode,
            "FAKE_GH_MODE": gh_mode,
            "FAKE_CURL_LOG": str(self.logs["curl"]),
            "FAKE_GH_LOG": str(self.logs["gh"]),
            "FAKE_INSTALL_LOG": str(self.logs["install"]),
            "FAKE_SLEEP_LOG": str(self.logs["sleep"]),
        })
        env.pop("GITHUB_TOKEN", None)
        if token:
            env["GITHUB_TOKEN"] = "fake-token"
        result = subprocess.run(["sh", str(self.script)], capture_output=True,
                                text=True, env=env)
        logs = {name: path.read_text().splitlines() if path.exists() else []
                for name, path in self.logs.items()}
        return result, logs

    def assert_installed(self, result, logs):
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(len(logs["install"]), 1, logs["install"])
        self.assertIn(f"7z9999-linux-x64.tar.xz: OK", result.stdout)

    def test_a_token_uses_the_authenticated_release_download(self):
        result, logs = self.run_script()
        self.assert_installed(result, logs)
        self.assertEqual(len(logs["gh"]), 1, logs["gh"])
        self.assertIn("release download 99.99 --repo ip7z/7zip", logs["gh"][0])
        self.assertIn("--pattern 7z9999-linux-x64.tar.xz", logs["gh"][0])
        self.assertEqual(logs["curl"], [])

    def test_a_transient_403_is_retried_and_the_digest_still_verified(self):
        result, logs = self.run_script(token=False, curl_mode="fail_first:2")
        self.assert_installed(result, logs)
        self.assertEqual(len(logs["curl"]), 3, logs["curl"])
        self.assertEqual(len(logs["sleep"]), 2, logs["sleep"])
        self.assertEqual(logs["gh"], [])

    def test_an_exhausted_403_fails_loud_without_installing(self):
        result, logs = self.run_script(token=False, curl_mode="always_403")
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertIn("curl: (22)", result.stderr)
        self.assertEqual(logs["install"], [])

    def test_a_digest_mismatch_still_fails_the_install(self):
        self.asset.write_bytes(b"not the verified engine")
        result, logs = self.run_script()
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertIn("FAILED", result.stdout + result.stderr)
        self.assertEqual(logs["install"], [])

    def test_a_failed_authenticated_download_falls_back_to_the_direct_url(self):
        result, logs = self.run_script(gh_mode="fail")
        self.assert_installed(result, logs)
        self.assertEqual(len(logs["gh"]), 3, logs["gh"])
        self.assertEqual(len(logs["curl"]), 1, logs["curl"])

    def test_every_ci_setup_step_can_authenticate_the_download(self):
        self.assertEqual(setup_steps_missing_a_token(), [])


if __name__ == "__main__":
    unittest.main()
