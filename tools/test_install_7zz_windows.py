import re
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "install-7zz-windows.ps1"
VALID_SCOPES = {"env", "global", "local", "private", "script"}
COLON_VARIABLE = re.compile(r"\$([A-Za-z_]\w*):")


def colon_variables_in_double_quoted_strings(text):
    segments = []
    current = []
    in_string = False
    index = 0
    while index < len(text):
        char = text[index]
        if char == "`" and in_string:
            index += 2
            continue
        if char == '"':
            if in_string:
                segments.append("".join(current))
                current = []
            in_string = not in_string
        elif in_string:
            current.append(char)
        index += 1
    return [
        match.group(0)
        for segment in segments
        for match in COLON_VARIABLE.finditer(segment)
        if match.group(1) not in VALID_SCOPES
    ]


class InstallScriptInterpolationTest(unittest.TestCase):
    def test_committed_script_has_no_colon_variable_in_double_quoted_strings(self):
        self.assertEqual(colon_variables_in_double_quoted_strings(SCRIPT.read_text()), [])

    def test_detects_unbraced_colon_variable_in_a_double_quoted_error(self):
        text = 'throw "digest mismatch for $asset: expected $expected, got $actual"\n'
        self.assertEqual(colon_variables_in_double_quoted_strings(text), ["$asset:"])

    def test_accepts_braced_variables_and_valid_scopes(self):
        text = 'throw "digest mismatch for ${asset}: expected $env:SEVENZ_VERSION"\n'
        self.assertEqual(colon_variables_in_double_quoted_strings(text), [])

    def test_ignores_single_quoted_and_backtick_escaped_dollars(self):
        text = (
            "throw 'digest mismatch for $asset: expected'\n"
            'throw "literal `$asset: here"\n'
        )
        self.assertEqual(colon_variables_in_double_quoted_strings(text), [])

    def test_digest_mismatch_still_throws(self):
        self.assertIn('throw "digest mismatch for ${asset}:', SCRIPT.read_text())


if __name__ == "__main__":
    unittest.main()
