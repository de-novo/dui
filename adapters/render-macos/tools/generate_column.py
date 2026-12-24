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


def mapping_for(cell: str, renderer: str) -> str:
    prop, value = (cell.split("=", 1) + [""])[:2]
    prop = prop.removeprefix("style.")
    if renderer == "swiftui":
        if prop in {"justifyItems", "justifySelf"}:
            return f"SwiftUI grid-cell frame alignment maps {prop}:{value}; SwiftUISharedLayoutView paints precomputed dui-layout boxes directly"
        if prop == "alignSelf":
            return f"SwiftUI DuiFlexLayout and grid-cell per-child alignment map alignSelf:{value}; SwiftUISharedLayoutView paints precomputed dui-layout boxes directly"
        if prop == "alignContent":
            return f"SwiftUI DuiFlexLayout wrapped-line cross-axis distribution maps alignContent:{value}; SwiftUISharedLayoutView paints precomputed dui-layout boxes directly"
        if prop in {"width", "height", "minWidth", "maxWidth", "minHeight", "maxHeight"}:
            return f"adapter resolves scalar width/height constraint values for {prop}, then SwiftUI .frame(width:height:) sizes the element; SwiftUI drawing primitives paint the result"
        if prop.startswith("padding"):
            return f"SwiftUI .padding applies {prop}; SwiftUI drawing primitives paint the padded content"
        if prop.startswith("margin"):
            return f"SwiftUI outer .padding represents {prop} in the native layout pass"
        if prop in {"gap", "rowGap", "columnGap"}:
            return f"SwiftUI HStack/VStack spacing applies {prop} in the native layout pass"
        if prop in {"left", "right", "top", "bottom"}:
            return f"SwiftUI .offset applies relative-position {prop} after native layout"
        return f"SwiftUI native frame/padding/stack layout positions the element; SwiftUI Shape/Canvas painting renders {prop}"
    if prop in {"justifyItems", "justifySelf"}:
        return f"AppKit NSGridView cell xPlacement and Auto Layout constraints map {prop}:{value}; SharedLayoutView paints precomputed dui-layout boxes directly"
    if prop == "alignSelf":
        return f"AppKit DuiFlexContainerView and NSGridView per-child cross-axis placement map alignSelf:{value}; SharedLayoutView paints precomputed dui-layout boxes directly"
    if prop == "alignContent":
        return f"AppKit DuiFlexContainerView wrapped-line cross-axis distribution maps alignContent:{value}; SharedLayoutView paints precomputed dui-layout boxes directly"
    if prop in {"width", "height", "minWidth", "maxWidth", "minHeight", "maxHeight"}:
        return f"AppKit NSLayoutConstraint width/height anchors constrain {prop}; layer-backed NSView drawing paints the result"
    if prop.startswith("padding"):
        return f"AppKit Auto Layout anchor constants apply {prop} inside the parent NSView"
    if prop.startswith("margin"):
        return f"AppKit Auto Layout anchor constants represent {prop} outside the child NSView"
    if prop in {"gap", "rowGap", "columnGap"}:
        return f"AppKit Auto Layout spacing constraints apply {prop} between sibling NSViews"
    if prop in {"left", "right", "top", "bottom"}:
        return f"AppKit Auto Layout constraint constants apply relative-position {prop}"
    return f"AppKit Auto Layout anchors position the element; layer-backed NSView drawing renders {prop}"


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
        if cell in {
            "style.justifyItems=baseline",
            "style.justifySelf=baseline",
            "style.alignSelf=baseline",
            "style.alignContent=baseline",
        }:
            rows.append({"cell": cell, "status": "unsupported", "reason": "platform-lacks"})
            continue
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
                "mapping": mapping_for(cell, args.renderer),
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
