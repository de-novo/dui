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
        return "Compose Modifier.width/height and widthIn/heightIn with adapter-resolved units"
    if cell.startswith("style.background="):
        return "Compose Modifier.background with the resolved sRGB color"
    if cell.startswith("style.direction="):
        return "Compose Row, Column, or Box native layout"
    if cell.startswith("style.alignItems="):
        return "Compose Row/Column Alignment"
    if cell.startswith("style.justifyItems="):
        return "Compose GridContent Box alignment (native) or shared dui-layout precomputed box placement"
    if cell.startswith("style.justifySelf="):
        return "Compose GridContent per-child Box alignment (native) or shared dui-layout precomputed box placement"
    if cell.startswith("style.alignSelf="):
        return "Compose RowScope/ColumnScope Modifier.align, DuiFlexLayout/GridContent per-child placement (native) or shared dui-layout precomputed box placement"
    if cell.startswith("style.alignContent="):
        return "Compose DuiFlexLayout cross-axis line distribution (native) or shared dui-layout precomputed box placement"
    if cell.startswith("style.justifyContent="):
        return "Compose Row Arrangement distribution"
    if cell.startswith("style.columnGap="):
        return "Compose Row + Arrangement.spacedBy, with unbounded wrapContentWidth for overflow measurement"
    if cell.startswith("style.rowGap=") or cell.startswith("style.gap="):
        return "Compose FlowRow main-axis Arrangement.spacedBy and cross-axis Arrangement.spacedBy"
    if cell.startswith("style.padding"):
        return "Compose Modifier.padding for content-box geometry"
    if cell.startswith("style.margin"):
        return "Compose outer Modifier.padding for margin geometry"
    if cell.startswith("style.wrap="):
        return "Compose FlowRow native wrapping"
    if cell.startswith("style.display="):
        return "Compose conditional composition for display:none"
    if cell.startswith("style.border"):
        return "Compose Modifier.width/height plus padding for border-box geometry and drawBehind per-edge border paint"
    if cell.startswith("style.opacity="):
        return "Compose Color alpha compositing through framework painting"
    if cell.startswith("style.color="):
        return "Compose Text color"
    if cell.startswith("when."):
        return "adapter-resolved conditional style plus Compose Modifier.background"
    if cell == "node.layer":
        return "Compose Column/Box native layout with Modifier.padding and Modifier.background"
    return "Jetpack Compose native layout renderer"


PLATFORM_LACKS_CELLS = {
    "style.justifyItems=baseline",
    "style.justifySelf=baseline",
    "style.alignSelf=baseline",
    "style.alignContent=baseline",
}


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

    previous_by_cell = {}
    column_path = root / "rules/render/android.json"
    if not proof_by_cell and column_path.exists():
        try:
            previous = json.loads(column_path.read_text())
            previous_by_cell = {entry["cell"]: entry for entry in previous.get("cells", []) if isinstance(entry, dict)}
        except json.JSONDecodeError:
            previous_by_cell = {}

    rows = []
    for cell in derive_cells(root):
        proof = proof_by_cell.get(cell)
        carried = previous_by_cell.get(cell)
        if proof and proof.get("status") == "supported":
            rows.append({
                "cell": cell,
                "status": "supported",
                "mapping": mapping_for(cell),
                "fixture": FIXTURE,
                "check": CHECK,
            })
        elif carried and carried.get("status") == "supported":
            rows.append({
                "cell": cell,
                "status": "supported",
                "mapping": carried.get("mapping", mapping_for(cell)),
                "fixture": carried.get("fixture", FIXTURE),
                "check": carried.get("check", CHECK),
            })
        else:
            if proof:
                reason = proof.get("reason", "not-implemented")
            elif cell in PLATFORM_LACKS_CELLS:
                reason = "platform-lacks"
            else:
                reason = "not-implemented" if proof_by_cell else "no-official-renderer-proof"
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
