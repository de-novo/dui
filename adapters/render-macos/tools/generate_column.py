#!/usr/bin/env python3
"""Generate one macOS render-platform column from the derived 0.4 cell inventory."""

import argparse
import json
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rendercells

ROOT = Path(__file__).resolve().parents[3]
ADAPTER = ROOT / "adapters/render-macos"


def load_results(path: Path | None) -> dict[str, bool]:
    results = {}
    if not path or not path.exists():
        return results
    for line in path.read_text().splitlines():
        try:
            row = json.loads(line)
        except json.JSONDecodeError:
            continue
        if "cell" in row and "ok" in row:
            results[row["cell"]] = bool(row["ok"])
    return results


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--renderer", choices=("swiftui", "appkit"), required=True)
    parser.add_argument("--results", type=Path)
    args = parser.parse_args()

    manifest = json.loads((ADAPTER / "fixtures/cells/manifest.json").read_text())
    attempted = {row["cell"]: row for row in manifest["cells"]}
    results = load_results(args.results)
    source_commit = subprocess.run(
        ["git", "rev-parse", "origin/main"], cwd=ROOT, text=True, capture_output=True, check=True
    ).stdout.strip()
    macos_version = subprocess.run(["sw_vers", "-productVersion"], text=True, capture_output=True, check=True).stdout.strip()
    arch = subprocess.run(["uname", "-m"], text=True, capture_output=True, check=True).stdout.strip()
    xcode = subprocess.run(["xcodebuild", "-version"], text=True, capture_output=True).stdout.splitlines()[0].replace("Xcode ", "")
    platform = f"macos-{args.renderer}"
    rows = []
    for cell in rendercells.CELLS:
        item = attempted.get(cell)
        if item is None:
            rows.append({"cell": cell, "status": "unsupported", "reason": "not-implemented"})
            continue
        if cell.endswith("=unresolved"):
            rows.append({"cell": cell, "status": "unsupported", "reason": "placeholder-only"})
            continue
        if results and not results.get(cell, False):
            rows.append({"cell": cell, "status": "unsupported", "reason": "assertion-failed"})
            continue
        rows.append(
            {
                "cell": cell,
                "status": "supported",
                "mapping": (
                f"shared adapter layout engine in DuiMacModel/Layout.swift resolves {cell} into deterministic geometry and paint primitives; "
                + ("SwiftUI only draws those primitives in a Canvas" if args.renderer == "swiftui" else "AppKit only draws those primitives in NSView.draw")
            ),
                "fixture": item["fixture"],
                "check": f"python3 adapters/render-macos/tools/check_cells.py --renderer {args.renderer} --cell '{cell}'",
            }
        )
    renderer_name = "SwiftUI" if args.renderer == "swiftui" else "AppKit"
    column = {
        "schemaVersion": 1,
        "platform": platform,
        "renderer": {
            "name": renderer_name,
            "version": f"macOS {macos_version}, Xcode {xcode}",
            "environment": (
                f"macOS {macos_version} {arch}; real borderless on-screen NSWindow captures through ScreenCaptureKit "
                "at the backing scale; fixture font scale 1; viewports 390x844 and 1440x920"
            ),
        },
        "sourceModelCommit": source_commit,
        "cells": rows,
    }
    out = ROOT / "rules/render" / f"{platform}.json"
    out.write_text(json.dumps(column, indent=2) + "\n")
    supported = sum(1 for row in rows if row["status"] == "supported")
    print(json.dumps({"platform": platform, "cells": len(rows), "supported": supported, "unsupported": len(rows) - supported}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
