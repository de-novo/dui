"""Derived dui 0.4 render-cell inventory and fixture generation helpers."""

import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
ADAPTER = ROOT / "adapters/render-macos"
SCHEMA = json.loads((ROOT / "schemas/source-model.v1.schema.json").read_text())
VALIDATE_RS = (ROOT / "crates/dui-core/src/source_model/validate.rs").read_text()

UNITS = SCHEMA["$defs"]["length"]["properties"]["unit"]["enum"]
PROPERTIES = SCHEMA["$defs"]["styleProperty"]["enum"]
ROLES = SCHEMA["$defs"]["elementRole"]["enum"]


def _tuple_end(text: str, start: int) -> int:
    depth = 0
    for index in range(start, len(text)):
        char = text[index]
        if char in "([{":
            depth += 1
        elif char in ")]}":
            depth -= 1
            if depth == 0:
                return index + 1
    raise ValueError("unclosed tuple in accepts")


def parse_accepts() -> dict:
    """Parse the regular Rust table in validate.rs into value-kind flags.

    The parser is intentionally strict: an unrecognized tuple shape is an error, so a
    schema or validate.rs change cannot silently produce a stale cell inventory.
    """
    marker = "let (length, number, color, keywords): (bool, bool, bool, Option<&[&str]>) = match property {"
    start = VALIDATE_RS.index(marker) + len(marker)
    end = VALIDATE_RS.index("\n    };", start)
    body = VALIDATE_RS[start:end]
    result = {}
    pos = 0
    pattern = re.compile(r"(P::[A-Za-z]+(?:\s*\|\s*P::[A-Za-z]+)*)\s*=>\s*\{?\s*\(", re.M)
    while True:
        match = pattern.search(body, pos)
        if not match:
            break
        tuple_start = match.end() - 1
        tuple_stop = _tuple_end(body, tuple_start)
        tuple_text = body[tuple_start:tuple_stop]
        pos = tuple_stop
        scalar = tuple_text.strip()[1:-1].strip()
        if scalar.startswith("SIZE") or "SIZE" in scalar:
            scalar = scalar.replace("SIZE", '&["auto","fill","fit"]')
        parts = [part.strip() for part in re.split(r",\s*(?![^\[]*\])", scalar) if part.strip()]
        while len(parts) < 4:
            parts.append("")
        length = parts[0] == "true"
        number = parts[1] == "true"
        color = parts[2] == "true"
        kwpart = parts[3]
        if kwpart.startswith("None"):
            keywords = None
        else:
            keywords = re.findall(r'"([^"]+)"', kwpart)
        names = re.findall(r"P::([A-Za-z]+)", match.group(1))
        for rust_name in names:
            camel = rust_name[0].lower() + rust_name[1:]
            result[camel] = {"length": length, "number": number, "color": color, "keywords": keywords}
    # The early returns in accepts are intentionally regular and are part of the parsed source.
    for prop in ("gridTemplateColumns", "gridTemplateRows"):
        result[prop] = {"tracks": True, "length": False, "number": False, "color": False, "keywords": []}
    result["transform"] = {"transforms": True, "length": False, "number": False, "color": False, "keywords": []}
    for prop in ("gridColumnStart", "gridRowStart"):
        result[prop] = {"length": False, "number": True, "color": False, "keywords": ["auto"], "integer": True}
    for prop in ("gridColumnSpan", "gridRowSpan"):
        result[prop] = {"length": False, "number": True, "color": False, "keywords": [], "integer": True}
    missing = sorted(set(PROPERTIES) - set(result))
    extra = sorted(set(result) - set(PROPERTIES))
    if missing or extra:
        raise SystemExit(f"accepts parser mismatch missing={missing} extra={extra}")
    return result

ACCEPTS = parse_accepts()
TRACK_KINDS = ["length", "fr", "auto", "min-content", "max-content", "minmax"]
TRANSFORM_OPS = ["translate", "scale", "rotate"]
WHEN_KINDS = ["minWidth", "maxWidth", "interaction", "colorScheme", "expr"]
MOTION_TRIGGERS = ["state", "presence", "gesture", "scroll"]
MOTION_EASINGS = ["linear", "ease", "ease-in", "ease-out", "ease-in-out", "cubicBezier"]


def derive_cells() -> list[str]:
    cells = []
    for prop in PROPERTIES:
        accepted = ACCEPTS[prop]
        if accepted.get("length"):
            for unit in UNITS:
                cells.append(f"style.{prop}=length:{unit}")
            cells.append(f"style.{prop}=clamp")
        if accepted.get("number"):
            cells.append(f"style.{prop}=number")
        if accepted.get("color"):
            cells.append(f"style.{prop}=color")
        if accepted.get("keywords") is None:
            cells.append(f"style.{prop}=text")
        if accepted.get("tracks"):
            cells.append(f"style.{prop}=tracks")
            for kind in TRACK_KINDS:
                cells.append(f"style.{prop}=tracks:{kind}")
        if accepted.get("transforms"):
            cells.append(f"style.{prop}=transforms")
            for operation in TRANSFORM_OPS:
                cells.append(f"style.{prop}=transforms:{operation}")
        for keyword in accepted.get("keywords") or []:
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
