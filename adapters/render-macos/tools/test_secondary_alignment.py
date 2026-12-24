#!/usr/bin/env python3
"""End-to-end macOS real-capture proof and negative diagnostic suite for secondary alignment.

Verifies all 21 supported secondary alignment cells across:
  - Native SwiftUI (`SwiftUINativeModelView`)
  - Native AppKit (`AppKitNativeModelView`)
  - Shared `dui-layout` SwiftUI (`SwiftUISharedLayoutView`)
  - Shared `dui-layout` AppKit (`SharedLayoutView`)

Also verifies negative diagnostics (`baseline`, unknown keywords, non-applicable native
containers, and `unresolved` values) produce explicit issue records and visible dashed
orange fallback outlines without altering box geometry.
"""

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_cells import HOST, MANIFEST, ROOT, ADAPTER, VIEWPORTS, build_host, check_assertion, read_capture_rgba, validate_fixtures

SECONDARY_CELLS = [
    "style.justifyItems=start",
    "style.justifyItems=center",
    "style.justifyItems=end",
    "style.justifyItems=stretch",
    "style.justifySelf=auto",
    "style.justifySelf=start",
    "style.justifySelf=center",
    "style.justifySelf=end",
    "style.justifySelf=stretch",
    "style.alignSelf=auto",
    "style.alignSelf=start",
    "style.alignSelf=center",
    "style.alignSelf=end",
    "style.alignSelf=stretch",
    "style.alignContent=start",
    "style.alignContent=center",
    "style.alignContent=end",
    "style.alignContent=stretch",
    "style.alignContent=spaceBetween",
    "style.alignContent=spaceAround",
    "style.alignContent=spaceEvenly",
]


def find_dui_binary(explicit: str | None) -> Path | None:
    if explicit:
        path = Path(explicit)
        return path if path.exists() else None
    env_bin = os.environ.get("DUI_BIN")
    if env_bin and Path(env_bin).exists():
        return Path(env_bin)
    for candidate in (
        ROOT / "target/debug/dui",
        ROOT / "target/release/dui",
        Path("/Users/denovo/dui/target/debug/dui"),
        Path("/Users/denovo/dui/target/release/dui"),
    ):
        if candidate.exists():
            return candidate
    which = shutil.which("dui")
    return Path(which) if which else None


def run_host(renderer: str, jobs: list[dict]) -> None:
    with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as temp:
        json.dump({"jobs": jobs}, temp)
        manifest_path = temp.name
    try:
        result = subprocess.run(
            [str(HOST), "--renderer", renderer, "--manifest", manifest_path],
            cwd=ADAPTER,
            text=True,
            capture_output=True,
        )
        if result.returncode != 0:
            raise RuntimeError(f"dui-mac-render ({renderer}) failed:\n{result.stderr}\n{result.stdout[-4000:]}")
    finally:
        os.unlink(manifest_path)


def compute_shared_layout(dui_bin: Path, fixture: Path, width: int, height: int, out_path: Path) -> None:
    model_data = json.loads(fixture.read_text())
    component_id = model_data["components"][0]["id"]
    result = subprocess.run(
        [
            str(dui_bin),
            "layout-boxes",
            str(fixture),
            "--component",
            component_id,
            "--tree-out",
            str(out_path),
            "--width",
            str(width),
            "--height",
            str(height),
            "--color-scheme",
            "light",
        ],
        cwd=ROOT,
        text=True,
        capture_output=True,
    )
    if result.returncode != 0:
        raise RuntimeError(f"dui layout-boxes failed for {fixture} ({width}x{height}):\n{result.stderr}\n{result.stdout}")


def has_orange_outline(png_path: Path, x0: int, y0: int, w: int, h: int, scale: int = 2) -> bool:
    image = read_capture_rgba(png_path)
    hits = 0
    sx0, sy0, sw, sh = x0 * scale, y0 * scale, w * scale, h * scale
    for x in range(max(0, sx0 - 2), min(image.width, sx0 + sw + 2)):
        for y in (sy0, sy0 + 1, sy0 + sh - 1, sy0 + sh - 2):
            if 0 <= y < image.height:
                r, g, b, _ = image.pixel(x, y)
                if r >= 180 and 85 <= g <= 155 and b <= 45:
                    hits += 1
    return hits >= 10


def make_negative_model(node_id: str, container_style: list[dict], child_style: list[dict]) -> dict:
    loc = {"file": "src/App.tsx", "line": 1, "column": 1, "start": 0, "end": 1}

    def decl(prop: str, value: dict) -> dict:
        return {"property": prop, "value": value, "from": {"syntax": "inline", "text": f"{prop}: negative", "location": loc}}

    return {
        "schemaVersion": 1,
        "extractor": {"name": "dui-render-macos-negative-test", "version": "0.1.0"},
        "files": [{"path": "src/App.tsx", "language": "typescript", "sha256": "0" * 64}],
        "components": [
            {
                "id": "component:App",
                "name": "App",
                "location": loc,
                "root": {
                    "kind": "element",
                    "id": "node:root",
                    "tag": "div",
                    "location": loc,
                    "role": "container",
                    "style": [
                        decl("display", {"kind": "keyword", "value": "flex"}),
                        decl("direction", {"kind": "keyword", "value": "column"}),
                        decl("alignItems", {"kind": "keyword", "value": "start"}),
                        decl("paddingStart", {"kind": "length", "value": 20, "unit": "px"}),
                        decl("paddingTop", {"kind": "length", "value": 20, "unit": "px"}),
                        decl("width", {"kind": "keyword", "value": "fill"}),
                        decl("height", {"kind": "keyword", "value": "fill"}),
                        decl("background", {"kind": "color", "value": "#ffffff"}),
                    ],
                    "children": [
                        {
                            "kind": "element",
                            "id": "node:case",
                            "tag": "div",
                            "location": loc,
                            "role": "container",
                            "style": container_style,
                            "children": [
                                {
                                    "kind": "element",
                                    "id": node_id,
                                    "tag": "div",
                                    "location": loc,
                                    "role": "container",
                                    "style": child_style,
                                    "children": [],
                                }
                            ],
                        }
                    ],
                },
            }
        ],
        "screens": [{"id": "screen:app", "name": "App", "component": "component:App", "origin": "syntax", "location": loc}],
        "itemSchemas": [],
        "tokens": [],
        "edges": [],
        "diagnostics": [],
        "motion": [],
    }


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--no-build", action="store_true")
    parser.add_argument("--dui-bin", default=None)
    parser.add_argument("--skip-shared", action="store_true")
    args = parser.parse_args()

    if not args.no_build:
        build_host()

    manifest = json.loads(MANIFEST.read_text())
    by_cell = {row["cell"]: row for row in manifest["cells"]}
    missing = [cell for cell in SECONDARY_CELLS if cell not in by_cell]
    if missing:
        raise SystemExit(f"missing secondary alignment cells in manifest: {missing}")

    fixtures = [ROOT / by_cell[cell]["fixture"] for cell in SECONDARY_CELLS]
    validate_fixtures(fixtures)

    dui_bin = None if args.skip_shared else find_dui_binary(args.dui_bin)
    if not args.skip_shared and dui_bin is None:
        raise SystemExit("could not locate dui binary for shared dui-layout proof (pass --dui-bin or set DUI_BIN)")

    passed = 0
    failed = 0
    errors: list[str] = []

    with tempfile.TemporaryDirectory(prefix="dui-macos-sec-align-") as tmpdir:
        tmp = Path(tmpdir)

        # Precompute shared layout trees once per (cell, viewport)
        shared_trees: dict[tuple[str, str], Path] = {}
        if dui_bin is not None:
            for cell in SECONDARY_CELLS:
                row = by_cell[cell]
                safe = row["fixture"].rsplit("/", 1)[-1][:-5]
                for width, height in VIEWPORTS:
                    key = f"{width}x{height}"
                    tree_path = tmp / "layout" / f"{safe}.{key}.layout.json"
                    tree_path.parent.mkdir(parents=True, exist_ok=True)
                    compute_shared_layout(dui_bin, ROOT / row["fixture"], width, height, tree_path)
                    shared_trees[(cell, key)] = tree_path

        # 1. Positive proofs: native SwiftUI, native AppKit, shared SwiftUI, shared AppKit
        modes = ["native", "shared"] if dui_bin is not None else ["native"]
        for renderer in ("swiftui", "appkit"):
            for mode in modes:
                jobs = []
                meta = []
                for cell in SECONDARY_CELLS:
                    row = by_cell[cell]
                    safe = row["fixture"].rsplit("/", 1)[-1][:-5]
                    for width, height in VIEWPORTS:
                        key = f"{width}x{height}"
                        out_png = tmp / mode / renderer / f"{safe}.{key}.png"
                        out_diag = tmp / mode / renderer / f"{safe}.{key}.diag.json"
                        out_bounds = tmp / mode / renderer / f"{safe}.{key}.bounds.json"
                        job = {
                            "fixture": str(ROOT / row["fixture"]),
                            "width": width,
                            "height": height,
                            "output": str(out_png),
                            "diagnosticsOutput": str(out_diag),
                            "boundsOutput": str(out_bounds),
                            "input": {"fontScale": 1.0},
                        }
                        if mode == "shared":
                            job["layoutTree"] = str(shared_trees[(cell, key)])
                        jobs.append(job)
                        meta.append((cell, key, ROOT / row["checks"][key], out_png, out_diag, out_bounds))

                run_host(renderer, jobs)
                for cell, key, assert_path, out_png, out_diag, out_bounds in meta:
                    case_errors: list[str] = []
                    check_assertion(out_png, assert_path, case_errors)
                    diag = json.loads(out_diag.read_text()) if out_diag.exists() else {}
                    issues = diag.get("issues", {})
                    if issues:
                        case_errors.append(f"unexpected diagnostics: {issues}")
                    if not out_bounds.exists() or not json.loads(out_bounds.read_text()):
                        case_errors.append("missing bounds output")
                    if case_errors:
                        failed += 1
                        errors.append(f"[{renderer}/{mode}] {cell} ({key}): {'; '.join(case_errors)}")
                    else:
                        passed += 1

        # 2. Negative diagnostic & fallback-outline proofs
        loc = {"file": "src/App.tsx", "line": 1, "column": 1, "start": 0, "end": 1}

        def decl(prop: str, value: dict) -> dict:
            return {"property": prop, "value": value, "from": {"syntax": "inline", "text": f"{prop}: negative", "location": loc}}

        negative_specs = [
            (
                "baseline-justifyItems",
                make_negative_model(
                    "node:target",
                    [
                        decl("display", {"kind": "keyword", "value": "grid"}),
                        decl("width", {"kind": "length", "value": 200, "unit": "px"}),
                        decl("height", {"kind": "length", "value": 100, "unit": "px"}),
                        decl("gridTemplateColumns", {"kind": "tracks", "tracks": [{"value": 200, "unit": "px"}]}),
                        decl("gridTemplateRows", {"kind": "tracks", "tracks": [{"value": 100, "unit": "px"}]}),
                        decl("justifyItems", {"kind": "keyword", "value": "baseline"}),
                        decl("background", {"kind": "color", "value": "#e5e7eb"}),
                    ],
                    [
                        decl("width", {"kind": "length", "value": 60, "unit": "px"}),
                        decl("height", {"kind": "length", "value": 40, "unit": "px"}),
                        decl("background", {"kind": "color", "value": "#ff0000"}),
                    ],
                ),
                "node:case",
                "unrenderable: justifyItems: baseline",
                (20, 20, 200, 100),
                True,
            ),
            (
                "unresolved-alignSelf",
                make_negative_model(
                    "node:target",
                    [
                        decl("display", {"kind": "keyword", "value": "flex"}),
                        decl("direction", {"kind": "keyword", "value": "row"}),
                        decl("width", {"kind": "length", "value": 200, "unit": "px"}),
                        decl("height", {"kind": "length", "value": 120, "unit": "px"}),
                        decl("alignItems", {"kind": "keyword", "value": "start"}),
                        decl("background", {"kind": "color", "value": "#e5e7eb"}),
                    ],
                    [
                        decl("alignSelf", {"kind": "unresolved", "text": "var(--missing)", "reason": "unresolved test"}),
                        decl("width", {"kind": "length", "value": 60, "unit": "px"}),
                        decl("height", {"kind": "length", "value": 40, "unit": "px"}),
                        decl("background", {"kind": "color", "value": "#ff0000"}),
                    ],
                ),
                "node:target",
                "unresolved: alignSelf: var(--missing)",
                (20, 20, 60, 40),
                True,
            ),
            (
                "unknown-alignContent",
                make_negative_model(
                    "node:target",
                    [
                        decl("display", {"kind": "keyword", "value": "flex"}),
                        decl("direction", {"kind": "keyword", "value": "row"}),
                        decl("wrap", {"kind": "keyword", "value": "wrap"}),
                        decl("width", {"kind": "length", "value": 120, "unit": "px"}),
                        decl("height", {"kind": "length", "value": 120, "unit": "px"}),
                        decl("alignContent", {"kind": "keyword", "value": "bogus-align"}),
                        decl("background", {"kind": "color", "value": "#e5e7eb"}),
                    ],
                    [
                        decl("width", {"kind": "length", "value": 80, "unit": "px"}),
                        decl("height", {"kind": "length", "value": 30, "unit": "px"}),
                        decl("background", {"kind": "color", "value": "#ff0000"}),
                    ],
                ),
                "node:case",
                "unrenderable: alignContent: bogus-align",
                (20, 20, 120, 120),
                False,
            ),
            (
                "non-applicable-justifySelf-in-flex",
                make_negative_model(
                    "node:target",
                    [
                        decl("display", {"kind": "keyword", "value": "flex"}),
                        decl("direction", {"kind": "keyword", "value": "row"}),
                        decl("alignItems", {"kind": "keyword", "value": "start"}),
                        decl("width", {"kind": "length", "value": 200, "unit": "px"}),
                        decl("height", {"kind": "length", "value": 100, "unit": "px"}),
                        decl("background", {"kind": "color", "value": "#e5e7eb"}),
                    ],
                    [
                        decl("justifySelf", {"kind": "keyword", "value": "end"}),
                        decl("width", {"kind": "length", "value": 60, "unit": "px"}),
                        decl("height", {"kind": "length", "value": 40, "unit": "px"}),
                        decl("background", {"kind": "color", "value": "#ff0000"}),
                    ],
                ),
                "node:target",
                "unrenderable: justifySelf: end",
                (20, 20, 60, 40),
                False,
            ),
        ]

        neg_dir = tmp / "neg"
        neg_dir.mkdir(parents=True, exist_ok=True)
        for name, neg_model, expected_node, expected_substr, outline_rect, run_shared in negative_specs:
            model_path = neg_dir / f"{name}.json"
            model_path.write_text(json.dumps(neg_model, indent=2) + "\n")
            shared_tree_path = None
            if dui_bin is not None and run_shared:
                shared_tree_path = neg_dir / f"{name}.layout.json"
                compute_shared_layout(dui_bin, model_path, 390, 844, shared_tree_path)

            for renderer in ("swiftui", "appkit"):
                # Native with labels on vs off (geometry invariance + visible orange outline + diagnostic record)
                png_on = neg_dir / f"{name}.{renderer}.native.on.png"
                png_off = neg_dir / f"{name}.{renderer}.native.off.png"
                diag_on = neg_dir / f"{name}.{renderer}.native.on.diag.json"
                bounds_on = neg_dir / f"{name}.{renderer}.native.on.bounds.json"
                bounds_off = neg_dir / f"{name}.{renderer}.native.off.bounds.json"
                run_host(
                    renderer,
                    [
                        {
                            "fixture": str(model_path),
                            "width": 390,
                            "height": 844,
                            "output": str(png_on),
                            "unresolvedLabels": True,
                            "diagnosticsOutput": str(diag_on),
                            "boundsOutput": str(bounds_on),
                            "input": {"fontScale": 1.0},
                        },
                        {
                            "fixture": str(model_path),
                            "width": 390,
                            "height": 844,
                            "output": str(png_off),
                            "unresolvedLabels": False,
                            "boundsOutput": str(bounds_off),
                            "input": {"fontScale": 1.0},
                        },
                    ],
                )
                case_errors = []
                issues = json.loads(diag_on.read_text()).get("issues", {}).get(expected_node, [])
                if not any(expected_substr in item for item in issues):
                    case_errors.append(f"missing diagnostic '{expected_substr}' on {expected_node}, got {issues}")
                if not has_orange_outline(png_on, *outline_rect):
                    case_errors.append(f"missing orange outline around {outline_rect}")
                b_on = {b["id"]: b for b in json.loads(bounds_on.read_text())}
                b_off = {b["id"]: b for b in json.loads(bounds_off.read_text())}
                for key in ("node:case", "node:target"):
                    if key in b_on and key in b_off:
                        for coord in ("x", "y", "width", "height"):
                            if abs(b_on[key][coord] - b_off[key][coord]) > 0.5:
                                case_errors.append(f"geometry changed on {key}.{coord}: {b_on[key][coord]} vs {b_off[key][coord]}")
                if case_errors:
                    failed += 1
                    errors.append(f"[{renderer}/native-neg] {name}: {'; '.join(case_errors)}")
                else:
                    passed += 1

                if shared_tree_path is not None:
                    spng = neg_dir / f"{name}.{renderer}.shared.png"
                    sdiag = neg_dir / f"{name}.{renderer}.shared.diag.json"
                    run_host(
                        renderer,
                        [
                            {
                                "fixture": str(model_path),
                                "width": 390,
                                "height": 844,
                                "output": str(spng),
                                "unresolvedLabels": True,
                                "diagnosticsOutput": str(sdiag),
                                "layoutTree": str(shared_tree_path),
                                "input": {"fontScale": 1.0},
                            }
                        ],
                    )
                    s_errors = []
                    s_issues = json.loads(sdiag.read_text()).get("issues", {}).get(expected_node, [])
                    if not any(expected_substr in item for item in s_issues):
                        s_errors.append(f"missing shared diagnostic '{expected_substr}' on {expected_node}, got {s_issues}")
                    if not has_orange_outline(spng, *outline_rect):
                        s_errors.append(f"missing shared orange outline around {outline_rect}")
                    if s_errors:
                        failed += 1
                        errors.append(f"[{renderer}/shared-neg] {name}: {'; '.join(s_errors)}")
                    else:
                        passed += 1

    print(json.dumps({"passed": passed, "failed": failed, "errors": errors}, indent=2))
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
