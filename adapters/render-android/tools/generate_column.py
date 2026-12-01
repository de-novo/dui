#!/usr/bin/env python3
"""Write the Android render column from the derived cell list and emulator proof report."""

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
PROOF = "adapters/render-android/build/captures/proof-report.json"
ENVIRONMENT = (
    "dui-compose-api37 AVD; emulator device emu64a16k, model sdk_gphone16k_arm64, "
    "Android 17/API 37 arm64-v8a image; physical panel 1080x2400 at density 420; "
    "capture viewports 390x844 and 1440x920 with wm density override 160 "
    "(scale factor 1.0); font scale 1.0 plus 1.3 for sp cells"
)


def mapping_for(cell: str) -> str:
    if cell.startswith("style.width=") or cell.startswith("style.height="):
        return "DuiLayoutEngine dimension resolution plus Compose Canvas drawRect geometry"
    if cell.startswith("style.background="):
        return "Compose Canvas drawRect filled with the resolved sRGB background color"
    if cell.startswith(("style.direction=", "style.alignItems=", "style.justifyContent=", "style.columnGap=", "style.wrap=", "style.display=")):
        return "DuiLayoutEngine flex/block placement plus Compose Canvas solid child rectangles"
    if cell.startswith("style.border"):
        return "DuiLayoutEngine resolved border geometry plus Compose Canvas per-edge rectangle paint"
    if cell.startswith(("style.opacity=", "style.color=")):
        return "Compose Canvas alpha compositing or native text paint color"
    if cell.startswith("when."):
        return "DuiLayoutEngine condition evaluation plus Compose Canvas background paint"
    if cell == "node.layer":
        return "nested layer layout containers plus Compose Canvas background paint order"
    return "adapters/render-android Compose renderer"


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--proof-report", default=PROOF)
    args = parser.parse_args()
    root = repo_root()
    proof_path = root / args.proof_report
    proof_by_cell = {}
    proof_environment = None
    if proof_path.exists():
        proof = json.loads(proof_path.read_text())
        entries = proof["cells"] if isinstance(proof, dict) and "cells" in proof else proof
        proof_by_cell = {entry["cell"]: entry for entry in entries}

    rows = []
    for cell in derive_cells(root):
        proof = proof_by_cell.get(cell)
        if proof and proof.get("status") == "supported":
            rows.append({
                "cell": cell,
                "status": "supported",
                "mapping": mapping_for(cell),
                "fixture": FIXTURE,
                "check": CHECK,
            })
        else:
            reason = proof.get("reason", "no-official-renderer-proof") if proof else "no-official-renderer-proof"
            rows.append({
                "cell": cell,
                "status": "unsupported",
                "reason": reason,
                "fixture": FIXTURE,
                "check": CHECK,
            })
    column = {
        "schemaVersion": 1,
        "platform": "android",
        "renderer": {
            "name": "Jetpack Compose on Android emulator",
            "version": "Compose BOM 2026.11.01; Android SDK 37.1; Kotlin 2.4.21; AGP 9.5.2; Gradle 9.9.3",
            "environment": ENVIRONMENT if proof_by_cell else "proof not captured on this machine",
        },
        "sourceModelCommit": SOURCE_MODEL_COMMIT,
        "cells": rows,
    }
    text = json.dumps(column, indent=2) + "\n"
    path = root / "rules/render/android.json"
    if args.check:
        if path.read_text() != text:
            raise SystemExit("rules/render/android.json is stale; run generate_column.py")
        print(f"column current: {len(column['cells'])} cells")
        return
    path.write_text(text)
    supported = sum(1 for row in rows if row["status"] == "supported")
    print(f"wrote {path}: {supported}/{len(rows)} supported")


if __name__ == "__main__":
    main()
