"""Derived dui 0.4 render-cell inventory and fixture generation helpers."""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "render-web/model-validator"))
from acceptance import value_kinds

ROOT = Path(__file__).resolve().parents[3]
ADAPTER = ROOT / "adapters/render-macos"
SCHEMA = json.loads((ROOT / "schemas/source-model.v1.schema.json").read_text())

UNITS = SCHEMA["$defs"]["length"]["properties"]["unit"]["enum"]
PROPERTIES = SCHEMA["$defs"]["styleProperty"]["enum"]
ROLES = SCHEMA["$defs"]["elementRole"]["enum"]


ACCEPTS = value_kinds(PROPERTIES)
TRACK_KINDS = ["length", "fr", "auto", "min-content", "max-content", "minmax"]
TRANSFORM_OPS = ["translate", "scale", "rotate"]
WHEN_KINDS = ["minWidth", "maxWidth", "interaction", "colorScheme", "expr"]
MOTION_TRIGGERS = ["state", "presence", "gesture", "scroll"]
MOTION_EASINGS = ["linear", "ease", "ease-in", "ease-out", "ease-in-out", "cubicBezier"]


def derive_cells() -> list[str]:
    cells = []
    for prop in PROPERTIES:
        accepted = ACCEPTS[prop]
        if accepted["length"]:
            for unit in UNITS:
                cells.append(f"style.{prop}=length:{unit}")
            cells.append(f"style.{prop}=clamp")
        if accepted["number"]:
            cells.append(f"style.{prop}=number")
        if accepted["color"]:
            cells.append(f"style.{prop}=color")
        if accepted["text"]:
            cells.append(f"style.{prop}=text")
        if accepted["tracks"]:
            cells.append(f"style.{prop}=tracks")
            for kind in TRACK_KINDS:
                cells.append(f"style.{prop}=tracks:{kind}")
        if accepted["transforms"]:
            cells.append(f"style.{prop}=transforms")
            for operation in TRANSFORM_OPS:
                cells.append(f"style.{prop}=transforms:{operation}")
        for keyword in accepted["keywords"]:
            cells.append(f"style.{prop}={keyword}")
        cells.extend([f"style.{prop}=inherit", f"style.{prop}=token", f"style.{prop}=unresolved"])
    cells.extend(f"when.{kind}" for kind in WHEN_KINDS)
    cells.append("node.layer")
    cells.extend(f"role.{role}" for role in ROLES)
    cells.extend(f"motion.trigger.{kind}" for kind in MOTION_TRIGGERS)
    cells.extend(f"motion.easing.{kind}" for kind in MOTION_EASINGS)
    if len(cells) != len(set(cells)):
        duplicates = sorted({cell for cell in cells if cells.count(cell) > 1})
        raise SystemExit(f"duplicate cells: {duplicates}")
    return cells

CELLS = derive_cells()

# ---- source-model fixture construction helpers ----

LOC = {"file": "fixture.swift", "line": 1, "column": 1, "start": 0, "end": 1}


def length(value, unit="px"):
    return {"kind": "length", "value": value, "unit": unit}


def clamp(minimum, preferred, maximum):
    return {"kind": "clamp", "min": minimum, "preferred": preferred, "max": maximum}


def color(value):
    return {"kind": "color", "value": value}


def number(value):
    return {"kind": "number", "value": value}


def keyword(value):
    return {"kind": "keyword", "value": value}


def unresolved(text="unsupported source", refinement=None):
    value = {"kind": "unresolved", "text": text, "reason": "fixture-unresolved"}
    if refinement is not None:
        value["refinement"] = refinement
    return value


def token(token_id, resolved):
    return {"kind": "token", "token": token_id, "resolved": resolved}


def declaration(property_name, value, when=None):
    result = {"property": property_name, "value": value, "from": {"syntax": "inline", "text": f"{property_name}", "location": LOC}}
    if when is not None:
        result["when"] = when
    return result


def element(node_id, style=None, children=None, role=None, tag="div"):
    node = {"kind": "element", "id": node_id, "tag": tag, "style": style or [], "children": children or [], "location": LOC}
    if role:
        node["role"] = role
    return node


def layer(node_id, style, child):
    return {"kind": "layer", "id": node_id, "style": style, "from": {"syntax": "modifier", "text": node_id, "location": LOC}, "children": [child], "location": LOC}


def text_node(node_id, text):
    return {"kind": "text", "id": node_id, "parts": [{"kind": "literal", "value": text}], "location": LOC}


def model(root, tokens=None, motion=None):
    result = {
        "schemaVersion": 1,
        "extractor": {"name": "dui-render-macos-fixture", "version": "0.2.0"},
        "files": [{"path": "fixture.swift", "language": "swift", "sha256": "0" * 64}],
        "components": [{"id": "component", "name": "Fixture", "location": LOC, "root": root}],
    }
    if tokens:
        result["tokens"] = tokens
    if motion:
        result["motion"] = motion
    return result


def design_token(token_id, value):
    return {"id": token_id, "name": token_id, "group": "other", "value": value, "syntax": "inline", "location": LOC}


def lane_container(index, y, height, children, style=None):
    declarations = [
        declaration("width", length(360)),
        declaration("height", length(height)),
        declaration("position", keyword("relative")),
        declaration("top", length(y)),
    ]
    declarations.extend(style or [])
    return element(f"lane{index}", declarations, children)


def write_json(path: Path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2, sort_keys=False) + "\n")
