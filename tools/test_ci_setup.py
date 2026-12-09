import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
SCRIPT = REPO / "tools" / "ci-setup.sh"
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
cat > "$out" <<'INSTALLER'
#!/usr/bin/env bash
interpreter=(bash)
printf 'installer GITHUB_TOKEN=%s args=%s interpreter=%s\n' "${GITHUB_TOKEN:-}" "$*" "${interpreter[0]}" >> "$FAKE_INSTALLER_LOG"
cat > "$HOME/.local/bin/just" <<'JUST'
#!/bin/sh
echo "just 1.58.0-test"
JUST
chmod 755 "$HOME/.local/bin/just"
INSTALLER
'''

FAKE_INSTALL_7ZZ = r'''#!/bin/sh
echo "install-7zz" >> "$FAKE_INSTALL_LOG"
'''

FAKE_SLEEP = '#!/bin/sh\n'


def without_just(path: str) -> str:
    kept = []
    for entry in path.split(os.pathsep):
        directory = Path(entry) if entry else Path(".")
        if (directory / "just").exists():
            continue
        kept.append(entry)
    return os.pathsep.join(kept)


class CiSetup(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.home = self.root / "home"
        self.home.mkdir()
        (self.home / ".local" / "bin").mkdir(parents=True)
        tools = self.root / "tools"
        tools.mkdir()
        self.script = tools / "ci-setup.sh"
        self.script.write_text(SCRIPT.read_text())
        (tools / "install-7zz.sh").write_text(FAKE_INSTALL_7ZZ)
        self.inherited = self.root / "inherited"
        self.inherited.mkdir()
        (self.inherited / "just").write_text('#!/bin/sh\necho "inherited just"\n')
        (self.inherited / "just").chmod(0o755)
        self.bin = self.root / "bin"
        self.bin.mkdir()
        for name, body in (("curl", FAKE_CURL), ("sleep", FAKE_SLEEP)):
            path = self.bin / name
            path.write_text(body)
            path.chmod(0o755)
        self.logs = {name: self.root / f"{name}.log"
                     for name in ("curl", "installer", "install")}

    def run_setup(self, mode="ok", token=True, just_present=False):
        if just_present:
            just = self.home / ".local" / "bin" / "just"
            just.write_text('#!/bin/sh\necho "just present"\n')
            just.chmod(0o755)
        env = dict(os.environ)
        inherited_path = f"{self.inherited}{os.pathsep}{env['PATH']}"
        env.update({
            "PATH": (f"{self.bin}{os.pathsep}{self.home / '.local' / 'bin'}"
                     f"{os.pathsep}{without_just(inherited_path)}"),
            "HOME": str(self.home),
            "FAKE_CURL_MODE": mode,
            "FAKE_CURL_LOG": str(self.logs["curl"]),
            "FAKE_INSTALLER_LOG": str(self.logs["installer"]),
            "FAKE_INSTALL_LOG": str(self.logs["install"]),
        })
        env.pop("GH_TOKEN", None)
        env.pop("GITHUB_TOKEN", None)
        if token:
            env["GH_TOKEN"] = "fake-token"
        result = subprocess.run(["sh", str(self.script)], capture_output=True,
                                text=True, env=env)
        logs = {name: path.read_text().splitlines() if path.exists() else []
                for name, path in self.logs.items()}
        return result, logs

    def test_a_transient_installer_403_is_retried_and_the_token_reaches_it(self):
        result, logs = self.run_setup(mode="fail_first:2")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(len(logs["curl"]), 3, logs["curl"])
        self.assertEqual(logs["installer"],
                         ["installer GITHUB_TOKEN=fake-token args=--to "
                          f"{self.home / '.local' / 'bin'} interpreter=bash"])
        self.assertEqual(logs["install"], ["install-7zz"])
        self.assertIn("just 1.58.0-test", result.stdout)

    def test_an_exhausted_installer_403_fails_loud(self):
        result, logs = self.run_setup(mode="always_403")
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertIn("curl: (22)", result.stderr)
        self.assertEqual(logs["installer"], [])
        self.assertEqual(logs["install"], [])

    def test_an_existing_just_skips_the_installer_download(self):
        result, logs = self.run_setup(just_present=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(logs["curl"], [])
        self.assertIn("just present", result.stdout)

    def test_an_inherited_just_is_removed_from_the_test_path(self):
        self.assertEqual(without_just(f"{self.inherited}{os.pathsep}/usr/bin"),
                         "/usr/bin")

    def test_every_ci_setup_step_passes_the_github_token(self):
        missing = []
        for workflow in sorted(WORKFLOWS.glob("*.yml")):
            parts = re.split(r"(?m)^  ([a-z][a-z0-9_-]*):[ \t]*$",
                             workflow.read_text())
            for job, body in zip(parts[1::2], parts[2::2]):
                job_has_token = "GH_TOKEN:" in body.split("    steps:")[0]
                for step in re.split(r"(?m)^      - ", body)[1:]:
                    if "tools/ci-setup.sh" in step and not job_has_token \
                            and "GH_TOKEN:" not in step:
                        missing.append(f"{workflow.name}: {job}")
        self.assertEqual(missing, [])


if __name__ == "__main__":
    unittest.main()
