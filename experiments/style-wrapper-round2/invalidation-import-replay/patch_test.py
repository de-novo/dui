#!/usr/bin/env python3
"""Apply the import-diagnostic patch to the pinned syntax.rs text."""

from pathlib import Path
import subprocess
import tempfile
import unittest

from patch import PIN_SHA256, apply_text, sha256

PIN = "0234313be1325619abf88a34d38d9b38507963cc"
ROOT = Path(__file__).resolve().parents[3]


def pinned_syntax() -> str:
    return subprocess.check_output(
        ["git", "show", f"{PIN}:crates/dui-lang-typescript/src/syntax.rs"],
        cwd=ROOT,
        text=True,
    )


class PatchTest(unittest.TestCase):
    def test_pin_and_single_apply(self):
        original = pinned_syntax()
        self.assertEqual(sha256(original), PIN_SHA256)
        patched = apply_text(original)
        self.assertNotEqual(patched, original)
        self.assertEqual(patched.count('Some("tsx" | "ts" | "css")'), 1)
        self.assertIn("import_diagnostics: Vec<Diagnostic>", patched)
        self.assertEqual(patched.count("import_diagnostics: Vec::new()"), 2)
        self.assertNotIn("diagnostics.append", patched)
        with self.assertRaises(SystemExit):
            apply_text(patched)

    def test_check_command_rejects_a_drifted_file(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "syntax.rs"
            path.write_text("fn main() {}\n")
            completed = subprocess.run(
                ["python3", str(Path(__file__).with_name("patch.py")), "--check", str(path)],
                text=True,
                capture_output=True,
            )
        self.assertNotEqual(completed.returncode, 0)


if __name__ == "__main__":
    unittest.main()
