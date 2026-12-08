import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
JUSTFILE = ROOT / "justfile"
INVOCATION = re.compile(r"(?<![\w-])(sh|bash)\s+(tools/[\w.-]+\.sh)\b")


def declared_interpreter(script):
    shebang = script.read_text().splitlines()[0]
    return shebang.removeprefix("#!").split()[-1].rsplit("/", 1)[-1]


def invoked_scripts():
    invocations = []
    for number, line in enumerate(JUSTFILE.read_text().splitlines(), 1):
        for match in INVOCATION.finditer(line):
            invocations.append((number, match.group(1), ROOT / match.group(2)))
    return invocations


class ShellScriptInterpreterTest(unittest.TestCase):
    def test_justfile_invokes_shell_scripts_with_their_declared_interpreter(self):
        mismatches = [
            f"justfile:{number}: {interpreter} {script.relative_to(ROOT)} but declares {declared_interpreter(script)}"
            for number, interpreter, script in invoked_scripts()
            if interpreter != declared_interpreter(script)
        ]
        self.assertEqual(mismatches, [])

    def test_wine_smoke_test_uses_bash_features(self):
        script = ROOT / "tools" / "test_wine_smoke.sh"
        self.assertEqual(declared_interpreter(script), "bash")
        self.assertIn("BASH_SOURCE[0]", script.read_text())
        self.assertIn("$'\\n'", script.read_text())

    def test_gate_freshness_test_stays_posix(self):
        script = ROOT / "tools" / "test_gate_freshness.sh"
        self.assertEqual(script.read_text().splitlines()[0], "#!/bin/sh")
        text = script.read_text()
        self.assertNotIn("BASH_SOURCE", text)
        self.assertNotIn("$'", text)


if __name__ == "__main__":
    unittest.main()
