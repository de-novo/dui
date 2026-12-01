#!/usr/bin/env python3
"""Write the Android render column from the derived cell list and a proof report.

Without a proof report this writes the honest bootstrap state: every cell is unsupported with
`no-official-renderer-proof`. A future passing proof report can be merged here; this script never
upgrades a cell without mapping, fixture, check and a passing report entry.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from cells import derive_cells, repo_root

SOURCE_MODEL_COMMIT = "9475b38368e85616a27043f7e41d23fd42d6ea25"
CHECK = "python3 adapters/render-android/tools/check.py"
FIXTURE = "adapters/render-android/fixtures/cells.json"


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    root = repo_root()
    column = {
        "schemaVersion": 1,
        "platform": "android",
        "renderer": {
            "name": "Jetpack Compose on Android emulator",
            "version": "Compose BOM 2026.11.01; Android SDK 37.1; Kotlin 2.4.21; AGP 9.5.2",
            "environment": "proof not captured on this machine: macOS host has Android SDK/API 37.1 and an API 37.2 arm64 emulator image, but the boot volume had only 3.8 GiB free, below the 20 GiB safety floor",
        },
        "sourceModelCommit": SOURCE_MODEL_COMMIT,
        "cells": [
            {
                "cell": cell,
                "status": "unsupported",
                "reason": "no-official-renderer-proof",
                "fixture": FIXTURE,
                "check": CHECK,
            }
            for cell in derive_cells(root)
        ],
    }
    text = json.dumps(column, indent=2) + "\n"
    path = root / "rules/render/android.json"
    if args.check:
        if path.read_text() != text:
            raise SystemExit("rules/render/android.json is stale; run generate_column.py")
        print(f"column current: {len(column['cells'])} cells")
        return
    path.write_text(text)
    print(f"wrote {path}: {len(column['cells'])} cells")


if __name__ == "__main__":
    main()
