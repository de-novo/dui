#!/usr/bin/env python3
"""Apply the scratch patch to the pinned checkout files."""

import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
PIN = "0234313be1325619abf88a34d38d9b38507963cc"
PATHS = [
    "apps/canvas/src/features/model/modelDocument.ts",
    "apps/canvas/src/features/model/ApproximateModelFrame.tsx",
    "apps/canvas/src/features/model/hotReload.ts",
    "apps/canvas/src/features/map/CaptureCard.tsx",
    "apps/canvas/src/features/map/MobileScreenDeck.tsx",
    "crates/dui/src/viewer/hot_reload.rs",
]


class InstrumentTest(unittest.TestCase):
    def test_overlay_then_renderer_entry(self):
        with tempfile.TemporaryDirectory() as tmp:
            checkout = Path(tmp) / "checkout"
            checkout.mkdir()
            archive = subprocess.check_output(["git", "archive", PIN, "--", *PATHS], cwd=ROOT)
            subprocess.run(["tar", "-x", "-C", str(checkout)], input=archive, check=True)
            overlay = ROOT / "experiments/style-wrapper-round2/invalidation-paired/overlay.py"
            subprocess.check_call(["python3", str(overlay), str(checkout)])
            instrument = Path(__file__).with_name("instrument.py")
            subprocess.check_call(["python3", str(instrument), str(checkout)])
            document = (checkout / "apps/canvas/src/features/model/modelDocument.ts").read_text()
            frame = (checkout / "apps/canvas/src/features/model/ApproximateModelFrame.tsx").read_text()
            capture = (checkout / "apps/canvas/src/features/map/CaptureCard.tsx").read_text()
            mobile = (checkout / "apps/canvas/src/features/map/MobileScreenDeck.tsx").read_text()
            self.assertIn("function renderDomInstrumented", document)
            self.assertIn('phase: "entry"', document)
            self.assertIn('phase: "return"', document)
            self.assertIn('phase: "error"', document)
            self.assertIn("cardInstance?: string", document)
            self.assertEqual(document.count("return { render: renderDomInstrumented }"), 1)
            self.assertIn("cardInstance,", frame)
            self.assertIn("cardInstance?: string", frame)
            self.assertIn("screen.id,", capture)
            self.assertIn("screen.id,", mobile)
            self.assertIn("fn select_invalidation", (checkout / "crates/dui/src/viewer/hot_reload.rs").read_text())

    def test_refuses_donor(self):
        instrument = Path(__file__).with_name("instrument.py")
        for blocked in ("/home/user/dui", "/home/user/h3-invalidation-paired/checkout"):
            completed = subprocess.run(["python3", str(instrument), blocked], text=True, capture_output=True)
            self.assertNotEqual(completed.returncode, 0, blocked)
            self.assertIn("refusing", completed.stderr + completed.stdout)


if __name__ == "__main__":
    unittest.main()
