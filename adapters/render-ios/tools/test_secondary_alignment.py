#!/usr/bin/env python3
"""Fixtures and simulator integration tests for iOS secondary alignment support.

Covers all 21 supported values across justifyItems, justifySelf, alignSelf, and
alignContent on both the shared dui-layout path (IOSSharedLayoutView) and the
native SwiftUI path (SwiftUINativeModelView / DuiFlexLayout), plus negative
tests verifying that baseline, unknown keywords, and unresolved declarations
emit explicit diagnostic issues and orange fallback outlines instead of silent
approximations.
"""
import argparse
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
ADAPTER = ROOT / "adapters/render-ios"
FIXTURES = ADAPTER / "fixtures"

sys.path.insert(0, str(Path(__file__).parent))
import png

_CAPTURE_SPEC = importlib.util.spec_from_file_location(
    "capture_expanded", Path(__file__).with_name("capture-expanded.py")
)
capture_expanded = importlib.util.module_from_spec(_CAPTURE_SPEC)
_CAPTURE_SPEC.loader.exec_module(capture_expanded)

LOC = {"file": "fixture.txt", "line": 1, "column": 1, "start": 0, "end": 1}
SRC = {"syntax": "inline", "text": "fixture", "location": LOC}
ORANGE_ISSUE = (217, 119, 6)


def _length(value, unit="px"):
    return {"kind": "length", "value": value, "unit": unit}


def _kw(value):
    return {"kind": "keyword", "value": value}


def _color(value):
    return {"kind": "color", "value": value}


def _tracks(values):
    return {"kind": "tracks", "tracks": [{"value": v, "unit": "px"} for v in values]}


def _decl(prop, value):
    return {"property": prop, "value": value, "from": SRC}


def _el(node_id, style, children=None, tag="div"):
    node = {"kind": "element", "id": node_id, "tag": tag, "location": LOC, "style": style}
    if children:
        node["children"] = children
    return node


def _model(children):
    root = _el(
        "root",
        [
            _decl("width", _kw("fill")),
            _decl("height", _kw("fill")),
            _decl("background", _color("#ffffff")),
            _decl("writingDirection", _kw("ltr")),
            _decl("position", _kw("relative")),
        ],
        children,
    )
    return {
        "schemaVersion": 1,
        "extractor": {"name": "dui-render-ios-fixture", "version": "1"},
        "files": [{"path": "fixture.txt", "language": "json", "sha256": "0" * 64}],
        "screens": [],
        "components": [{"id": "component", "name": "Component", "location": LOC, "root": root}],
        "tokens": [],
        "edges": [],
        "diagnostics": [],
        "motion": [],
    }


def secondary_alignment_specs():
    """Return {cell_name: {model, rects, absent}} for all 21 supported cells."""
    specs = {}

    # justifyItems: start, center, end, stretch
    for value, x, w in [
        ("start", 40, 60),
        ("center", 110, 60),
        ("end", 180, 60),
        ("stretch", 40, 200),
    ]:
        child_style = [_decl("height", _length(40)), _decl("background", _color("#ff0000"))]
        if value != "stretch":
            child_style.insert(0, _decl("width", _length(60)))
        case = _el(
            "case",
            [
                _decl("position", _kw("absolute")),
                _decl("left", _length(40)),
                _decl("top", _length(110)),
                _decl("width", _length(200)),
                _decl("height", _length(100)),
                _decl("background", _color("#e5e7eb")),
                _decl("display", _kw("grid")),
                _decl("gridTemplateColumns", _tracks([200])),
                _decl("gridTemplateRows", _tracks([100])),
                _decl("alignItems", _kw("start")),
                _decl("justifyItems", _kw(value)),
            ],
            [_el("target", child_style)],
        )
        absent = [{"rect": [x + 1, 151, w - 2, 4], "rgb": [255, 0, 0]}]
        if x > 40:
            absent.append({"rect": [41, 111, x - 42, 38], "rgb": [255, 0, 0]})
        if x + w < 240:
            absent.append({"rect": [x + w + 1, 111, 240 - (x + w) - 2, 38], "rgb": [255, 0, 0]})
        else:
            absent.append({"rect": [241, 111, 4, 38], "rgb": [255, 0, 0]})
        specs[f"style.justifyItems={value}"] = {
            "model": _model([case]),
            "rects": [{"rect": [x + 1, 111, w - 2, 38], "rgb": [255, 0, 0]}],
            "absent": absent,
        }

    # justifySelf: auto, start, center, end, stretch
    for value, parent_default, x, w in [
        ("auto", "center", 110, 60),
        ("start", "end", 40, 60),
        ("center", "start", 110, 60),
        ("end", "start", 180, 60),
        ("stretch", "start", 40, 200),
    ]:
        child_style = [
            _decl("height", _length(40)),
            _decl("background", _color("#ff0000")),
            _decl("justifySelf", _kw(value)),
        ]
        if value != "stretch":
            child_style.insert(0, _decl("width", _length(60)))
        case = _el(
            "case",
            [
                _decl("position", _kw("absolute")),
                _decl("left", _length(40)),
                _decl("top", _length(110)),
                _decl("width", _length(200)),
                _decl("height", _length(100)),
                _decl("background", _color("#e5e7eb")),
                _decl("display", _kw("grid")),
                _decl("gridTemplateColumns", _tracks([200])),
                _decl("gridTemplateRows", _tracks([100])),
                _decl("alignItems", _kw("start")),
                _decl("justifyItems", _kw(parent_default)),
            ],
            [_el("target", child_style)],
        )
        absent = [{"rect": [x + 1, 151, w - 2, 4], "rgb": [255, 0, 0]}]
        if x > 40:
            absent.append({"rect": [41, 111, x - 42, 38], "rgb": [255, 0, 0]})
        if x + w < 240:
            absent.append({"rect": [x + w + 1, 111, 240 - (x + w) - 2, 38], "rgb": [255, 0, 0]})
        else:
            absent.append({"rect": [241, 111, 4, 38], "rgb": [255, 0, 0]})
        specs[f"style.justifySelf={value}"] = {
            "model": _model([case]),
            "rects": [{"rect": [x + 1, 111, w - 2, 38], "rgb": [255, 0, 0]}],
            "absent": absent,
        }

    # alignSelf: auto, start, center, end, stretch
    for value, parent_default, y, h in [
        ("auto", "center", 150, 40),
        ("start", "end", 110, 40),
        ("center", "start", 150, 40),
        ("end", "start", 190, 40),
        ("stretch", "start", 110, 120),
    ]:
        child_style = [
            _decl("width", _length(60)),
            _decl("background", _color("#ff0000")),
            _decl("alignSelf", _kw(value)),
        ]
        if value != "stretch":
            child_style.insert(1, _decl("height", _length(40)))
        case = _el(
            "case",
            [
                _decl("position", _kw("absolute")),
                _decl("left", _length(40)),
                _decl("top", _length(110)),
                _decl("width", _length(200)),
                _decl("height", _length(120)),
                _decl("background", _color("#e5e7eb")),
                _decl("display", _kw("flex")),
                _decl("direction", _kw("row")),
                _decl("alignItems", _kw(parent_default)),
            ],
            [_el("target", child_style)],
        )
        absent = [{"rect": [101, y + 1, 4, h - 2], "rgb": [255, 0, 0]}]
        if y > 110:
            absent.append({"rect": [41, 111, 58, y - 112], "rgb": [255, 0, 0]})
        if y + h < 230:
            absent.append({"rect": [41, y + h + 1, 58, 230 - (y + h) - 2], "rgb": [255, 0, 0]})
        else:
            absent.append({"rect": [41, 231, 58, 4], "rgb": [255, 0, 0]})
        specs[f"style.alignSelf={value}"] = {
            "model": _model([case]),
            "rects": [{"rect": [41, y + 1, 58, h - 2], "rgb": [255, 0, 0]}],
            "absent": absent,
        }

    # alignContent: start, center, end, stretch, spaceBetween, spaceAround, spaceEvenly
    align_content_geometry = {
        "start": ((110, 30), (140, 30), [{"rect": [41, 171, 98, 118], "rgb": [255, 0, 0]}, {"rect": [41, 171, 98, 118], "rgb": [0, 0, 255]}]),
        "center": ((170, 30), (200, 30), [{"rect": [41, 111, 98, 58], "rgb": [255, 0, 0]}, {"rect": [41, 231, 98, 58], "rgb": [0, 0, 255]}]),
        "end": ((230, 30), (260, 30), [{"rect": [41, 111, 98, 118], "rgb": [255, 0, 0]}, {"rect": [41, 291, 98, 4], "rgb": [0, 0, 255]}]),
        "stretch": ((110, 90), (200, 90), [{"rect": [141, 111, 4, 178], "rgb": [255, 0, 0]}, {"rect": [41, 291, 98, 4], "rgb": [0, 0, 255]}]),
        "spaceBetween": ((110, 30), (260, 30), [{"rect": [41, 141, 98, 118], "rgb": [255, 0, 0]}, {"rect": [41, 141, 98, 118], "rgb": [0, 0, 255]}]),
        "spaceAround": ((140, 30), (230, 30), [{"rect": [41, 111, 98, 28], "rgb": [255, 0, 0]}, {"rect": [41, 171, 98, 58], "rgb": [255, 0, 0]}, {"rect": [41, 171, 98, 58], "rgb": [0, 0, 255]}, {"rect": [41, 261, 98, 28], "rgb": [0, 0, 255]}]),
        "spaceEvenly": ((150, 30), (220, 30), [{"rect": [41, 111, 98, 38], "rgb": [255, 0, 0]}, {"rect": [41, 181, 98, 38], "rgb": [255, 0, 0]}, {"rect": [41, 181, 98, 38], "rgb": [0, 0, 255]}, {"rect": [41, 251, 98, 38], "rgb": [0, 0, 255]}]),
    }
    for value, ((y1, h1), (y2, h2), absent) in align_content_geometry.items():
        if value == "stretch":
            c1 = _el("line1", [_decl("width", _length(100)), _decl("minHeight", _length(30)), _decl("background", _color("#ff0000"))])
            c2 = _el("line2", [_decl("width", _length(100)), _decl("minHeight", _length(30)), _decl("background", _color("#0000ff"))])
            align_items = "stretch"
        else:
            c1 = _el("line1", [_decl("width", _length(100)), _decl("height", _length(30)), _decl("background", _color("#ff0000"))])
            c2 = _el("line2", [_decl("width", _length(100)), _decl("height", _length(30)), _decl("background", _color("#0000ff"))])
            align_items = "start"
        case = _el(
            "case",
            [
                _decl("position", _kw("absolute")),
                _decl("left", _length(40)),
                _decl("top", _length(110)),
                _decl("width", _length(120)),
                _decl("height", _length(180)),
                _decl("background", _color("#e5e7eb")),
                _decl("display", _kw("flex")),
                _decl("direction", _kw("row")),
                _decl("wrap", _kw("wrap")),
                _decl("alignItems", _kw(align_items)),
                _decl("alignContent", _kw(value)),
            ],
            [c1, c2],
        )
        specs[f"style.alignContent={value}"] = {
            "model": _model([case]),
            "rects": [
                {"rect": [41, y1 + 1, 98, h1 - 2], "rgb": [255, 0, 0]},
                {"rect": [41, y2 + 1, 98, h2 - 2], "rgb": [0, 0, 255]},
            ],
            "absent": absent,
        }

    return specs


def negative_cases():
    """Return negative diagnostic test cases for baseline, unknown keywords, and unresolved."""
    cases = []

    def grid_case(node_id, extra_container, extra_child, expected_node, expected_prefix, expected_prop):
        child = _el(
            "target",
            [_decl("width", _length(60)), _decl("height", _length(40)), _decl("background", _color("#ff0000"))] + extra_child,
        )
        container = _el(
            "case",
            [
                _decl("position", _kw("absolute")),
                _decl("left", _length(40)),
                _decl("top", _length(110)),
                _decl("width", _length(200)),
                _decl("height", _length(100)),
                _decl("background", _color("#e5e7eb")),
                _decl("display", _kw("grid")),
                _decl("gridTemplateColumns", _tracks([200])),
                _decl("gridTemplateRows", _tracks([100])),
            ]
            + extra_container,
            [child],
        )
        cases.append({
            "name": node_id,
            "model": _model([container]),
            "expectedNode": expected_node,
            "expectedPrefix": expected_prefix,
            "expectedProp": expected_prop,
        })

    def flex_case(node_id, extra_container, extra_child, expected_node, expected_prefix, expected_prop):
        child = _el(
            "target",
            [_decl("width", _length(60)), _decl("height", _length(40)), _decl("background", _color("#ff0000"))] + extra_child,
        )
        container = _el(
            "case",
            [
                _decl("position", _kw("absolute")),
                _decl("left", _length(40)),
                _decl("top", _length(110)),
                _decl("width", _length(200)),
                _decl("height", _length(120)),
                _decl("background", _color("#e5e7eb")),
                _decl("display", _kw("flex")),
                _decl("direction", _kw("row")),
                _decl("wrap", _kw("wrap")),
            ]
            + extra_container,
            [child],
        )
        cases.append({
            "name": node_id,
            "model": _model([container]),
            "expectedNode": expected_node,
            "expectedPrefix": expected_prefix,
            "expectedProp": expected_prop,
        })

    grid_case("neg-justifyItems-baseline", [_decl("justifyItems", _kw("baseline"))], [], "case", "unrenderable:", "justifyItems")
    grid_case("neg-justifySelf-baseline", [], [_decl("justifySelf", _kw("baseline"))], "target", "unrenderable:", "justifySelf")
    flex_case("neg-alignSelf-baseline", [], [_decl("alignSelf", _kw("baseline"))], "target", "unrenderable:", "alignSelf")
    flex_case("neg-alignContent-baseline", [_decl("alignContent", _kw("baseline"))], [], "case", "unrenderable:", "alignContent")

    grid_case("neg-justifyItems-unknown", [_decl("justifyItems", _kw("safe-center"))], [], "case", "unrenderable:", "justifyItems")
    grid_case("neg-justifySelf-unknown", [], [_decl("justifySelf", _kw("left"))], "target", "unrenderable:", "justifySelf")
    flex_case("neg-alignSelf-unknown", [], [_decl("alignSelf", _kw("self-end"))], "target", "unrenderable:", "alignSelf")
    flex_case("neg-alignContent-unknown", [_decl("alignContent", _kw("normal"))], [], "case", "unrenderable:", "alignContent")

    for prop, is_child, builder in [
        ("justifyItems", False, grid_case),
        ("justifySelf", True, grid_case),
        ("alignSelf", True, flex_case),
        ("alignContent", False, flex_case),
    ]:
        unresolved = _decl(prop, {"kind": "unresolved", "text": "safe center", "reason": "unsupported-keyword"})
        builder(
            f"neg-{prop}-unresolved",
            [] if is_child else [unresolved],
            [unresolved] if is_child else [],
            "target" if is_child else "case",
            "unresolved:",
            prop,
        )

    return cases


def obora_place_items_center_case():
    """Real-screen pattern: `main` with `display: grid; justifyItems: center; alignItems: center`."""
    card = _el(
        "login-card",
        [
            _decl("width", _length(200)),
            _decl("height", _length(160)),
            _decl("background", _color("#0000ff")),
        ],
    )
    main = _el(
        "main",
        [
            _decl("position", _kw("absolute")),
            _decl("left", _length(0)),
            _decl("top", _length(100)),
            _decl("width", _length(390)),
            _decl("height", _length(400)),
            _decl("background", _color("#e5e7eb")),
            _decl("display", _kw("grid")),
            _decl("justifyItems", _kw("center")),
            _decl("alignItems", _kw("center")),
        ],
        [card],
    )
    # Centered horizontally at (390 - 200)/2 = 95, vertically at 100 + (400 - 160)/2 = 220.
    return {
        "model": _model([main]),
        "rects": [{"rect": [96, 221, 198, 158], "rgb": [0, 0, 255]}],
        "absent": [
            {"rect": [10, 221, 80, 158], "rgb": [0, 0, 255]},
            {"rect": [300, 221, 80, 158], "rgb": [0, 0, 255]},
            {"rect": [96, 110, 198, 100], "rgb": [0, 0, 255]},
            {"rect": [96, 390, 198, 100], "rgb": [0, 0, 255]},
        ],
    }


def dui_bin():
    env_bin = os.environ.get("DUI_BIN")
    if env_bin:
        return [env_bin]
    for candidate in (ROOT / "target/debug/dui", ROOT / "target/release/dui"):
        if candidate.exists():
            return [str(candidate)]
    return ["cargo", "run", "--quiet", "--bin", "dui", "--"]


def compute_layout_tree(model_path, tree_path, width=390, height=844):
    cmd = dui_bin() + [
        "layout-boxes",
        str(model_path),
        "--component",
        "component",
        "--tree-out",
        str(tree_path),
        "--width",
        str(width),
        "--height",
        str(height),
    ]
    subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL)


def close(actual, expected, tol=2):
    return all(abs(int(a) - int(b)) <= tol for a, b in zip(actual, expected))


def check_pixels(png_path, rects, absent):
    width, height, channels, rows = png.read_png(str(png_path))
    if (width, height) != (1170, 2532):
        raise AssertionError(f"{png_path}: got {width}x{height}, want 1170x2532")
    for item in rects:
        x, y, w, h = item["rect"]
        for yy in range(y * 3, (y + h) * 3):
            for xx in range(x * 3, (x + w) * 3):
                actual = png.pixel(rows, channels, xx, yy)
                if not close(actual, item["rgb"]):
                    raise AssertionError(
                        f"{png_path.name}: rect {item['rect']} mismatch at {xx // 3},{yy // 3} got {actual} want {item['rgb']}"
                    )
    for item in absent:
        x, y, w, h = item["rect"]
        for yy in range(y * 3, (y + h) * 3):
            for xx in range(x * 3, (x + w) * 3):
                actual = png.pixel(rows, channels, xx, yy)
                if close(actual, item["rgb"]):
                    raise AssertionError(
                        f"{png_path.name}: unexpected color {item['rgb']} in absent {item['rect']} at {xx // 3},{yy // 3}"
                    )


def has_orange_outline(png_path, region):
    _w, _h, channels, rows = png.read_png(str(png_path))
    x, y, w, h = region
    hits = 0
    for yy in range(y * 3, (y + h) * 3):
        for xx in range(x * 3, (x + w) * 3):
            r, g, b = png.pixel(rows, channels, xx, yy)[:3]
            if r > 170 and 75 <= g <= 155 and b < 50:
                hits += 1
    return hits


def write_fixtures():
    FIXTURES.mkdir(parents=True, exist_ok=True)
    specs = secondary_alignment_specs()
    for cell, spec in specs.items():
        path = FIXTURES / f"{cell}.json"
        path.write_text(json.dumps(spec["model"], separators=(",", ":")) + "\n")
    print(f"wrote {len(specs)} secondary alignment fixtures to {FIXTURES.relative_to(ROOT)}")


def run_tests():
    specs = secondary_alignment_specs()
    negs = negative_cases()
    obora = obora_place_items_center_case()

    with tempfile.TemporaryDirectory(prefix="dui-ios-secondary-align-") as tmp:
        tmp_path = Path(tmp)
        jobs = []

        # 1. All 21 supported cells in BOTH shared-layout mode and native SwiftUI mode.
        for cell, spec in specs.items():
            safe = cell.replace("=", "--")
            model_path = tmp_path / f"{safe}.json"
            tree_path = tmp_path / f"{safe}.layout.json"
            model_path.write_text(json.dumps(spec["model"]))
            compute_layout_tree(model_path, tree_path, 390, 844)
            jobs.append({
                "kind": "supported-shared",
                "cell": cell,
                "spec": spec,
                "name": f"shared-{safe}",
                "model": str(model_path),
                "layoutTree": str(tree_path),
                "png": str(tmp_path / f"shared-{safe}.png"),
                "frames": str(tmp_path / f"shared-{safe}.frames.json"),
                "diagnostics": str(tmp_path / f"shared-{safe}.diag.json"),
                "unresolvedLabels": False,
            })
            jobs.append({
                "kind": "supported-native",
                "cell": cell,
                "spec": spec,
                "name": f"native-{safe}",
                "model": str(model_path),
                "png": str(tmp_path / f"native-{safe}.png"),
                "frames": str(tmp_path / f"native-{safe}.frames.json"),
                "unresolvedLabels": False,
            })

        # 2. Real-screen Obora `place-items: center` card centering (shared + native).
        obora_model = tmp_path / "obora.json"
        obora_tree = tmp_path / "obora.layout.json"
        obora_model.write_text(json.dumps(obora["model"]))
        compute_layout_tree(obora_model, obora_tree, 390, 844)
        jobs.append({
            "kind": "obora-shared",
            "cell": "obora-place-items-center",
            "spec": obora,
            "name": "shared-obora",
            "model": str(obora_model),
            "layoutTree": str(obora_tree),
            "png": str(tmp_path / "shared-obora.png"),
            "frames": str(tmp_path / "shared-obora.frames.json"),
            "diagnostics": str(tmp_path / "shared-obora.diag.json"),
            "unresolvedLabels": False,
        })
        jobs.append({
            "kind": "obora-native",
            "cell": "obora-place-items-center",
            "spec": obora,
            "name": "native-obora",
            "model": str(obora_model),
            "png": str(tmp_path / "native-obora.png"),
            "frames": str(tmp_path / "native-obora.frames.json"),
            "unresolvedLabels": False,
        })

        # 3. Negative cases: baseline, unknown keywords, unresolved (shared + native).
        for neg in negs:
            model_path = tmp_path / f"{neg['name']}.json"
            tree_path = tmp_path / f"{neg['name']}.layout.json"
            model_path.write_text(json.dumps(neg["model"]))
            compute_layout_tree(model_path, tree_path, 390, 844)
            jobs.append({
                "kind": "negative-shared",
                "neg": neg,
                "name": f"shared-{neg['name']}",
                "model": str(model_path),
                "layoutTree": str(tree_path),
                "png": str(tmp_path / f"shared-{neg['name']}.png"),
                "frames": str(tmp_path / f"shared-{neg['name']}.frames.json"),
                "diagnostics": str(tmp_path / f"shared-{neg['name']}.diag.json"),
                "unresolvedLabels": True,
            })
            jobs.append({
                "kind": "negative-native",
                "neg": neg,
                "name": f"native-{neg['name']}",
                "model": str(model_path),
                "png": str(tmp_path / f"native-{neg['name']}.png"),
                "frames": str(tmp_path / f"native-{neg['name']}.frames.json"),
                "unresolvedLabels": True,
            })

        capture_expanded.render_jobs(jobs)

        for job in jobs:
            kind = job["kind"]
            png_path = Path(job["png"])
            if kind in ("supported-shared", "supported-native", "obora-shared", "obora-native"):
                check_pixels(png_path, job["spec"]["rects"], job["spec"]["absent"])
                if "diagnostics" in job:
                    diag = json.loads(Path(job["diagnostics"]).read_text())
                    issues = diag.get("issues") or {}
                    if issues:
                        raise AssertionError(f"{job['name']}: unexpected issues {issues}")
                print(f"PASS {job['name']}")
            elif kind == "negative-shared":
                neg = job["neg"]
                diag = json.loads(Path(job["diagnostics"]).read_text())
                issues = (diag.get("issues") or {}).get(neg["expectedNode"], [])
                matched = [
                    entry for entry in issues
                    if entry.startswith(neg["expectedPrefix"]) and neg["expectedProp"] in entry
                ]
                if not matched:
                    raise AssertionError(
                        f"{job['name']}: missing diagnostic ({neg['expectedPrefix']} / {neg['expectedProp']}) on {neg['expectedNode']}; got {diag.get('issues')}"
                    )
                hits = has_orange_outline(png_path, (36, 106, 208, 128))
                if hits < 20:
                    raise AssertionError(f"{job['name']}: expected orange diagnostic outline, found only {hits} pixels")
                print(f"PASS {job['name']} ({matched[0]})")
            elif kind == "negative-native":
                hits = has_orange_outline(png_path, (36, 106, 208, 128))
                if hits < 20:
                    raise AssertionError(f"{job['name']}: expected native orange fallback outline, found only {hits} pixels")
                print(f"PASS {job['name']} (native outline hits={hits})")

    print(
        f"iOS secondary alignment tests passed: "
        f"{len(specs)} supported values (shared + native), obora place-items:center (shared + native), "
        f"{len(negs)} negative diagnostic cases (shared + native)"
    )
    return 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--write-fixtures", action="store_true", help="Write the 21 alignment cell fixtures to adapters/render-ios/fixtures/")
    ap.add_argument("--skip-tests", action="store_true", help="Skip simulator test execution")
    args = ap.parse_args()
    if args.write_fixtures:
        write_fixtures()
    if not args.skip_tests:
        return run_tests()
    return 0


if __name__ == "__main__":
    sys.exit(main())
