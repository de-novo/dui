"""Generate the Android render-cell fixture model and its expectation manifest.

The fixture is one schema-v1 source model with one independently addressable component per
derived cell. Keeping every scenario in one validated model avoids thousands of tiny JSON
files while preserving a stable repository path for the column file.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent))
from cells import derive_cells, property_rules, repo_root

FILE_PATH = "fixture.ts"
SHA256_ZERO = "0" * 64


def location() -> dict[str, Any]:
    return {"file": FILE_PATH, "line": 1, "column": 1, "start": 0, "end": 1}


def style_source(text: str) -> dict[str, Any]:
    return {"syntax": "inline", "text": text, "location": location()}


def length(value: float, unit: str = "px") -> dict[str, Any]:
    return {"kind": "length", "value": value, "unit": unit}


def plain_length(value: float, unit: str = "px") -> dict[str, Any]:
    return {"value": value, "unit": unit}


def number(value: float) -> dict[str, Any]:
    return {"kind": "number", "value": value}


def color(value: str) -> dict[str, Any]:
    return {"kind": "color", "value": value}


def keyword(value: str) -> dict[str, Any]:
    return {"kind": "keyword", "value": value}


def declaration(property_name: str, value: dict[str, Any], when: dict[str, Any] | None = None) -> dict[str, Any]:
    result: dict[str, Any] = {
        "property": property_name,
        "value": value,
        "from": style_source(f"{property_name}: fixture"),
    }
    if when is not None:
        result["when"] = when
    return result


def element(node_id: str, style: list[dict[str, Any]] | None = None, children: list[dict[str, Any]] | None = None,
            *, tag: str = "div", role: str | None = None) -> dict[str, Any]:
    node: dict[str, Any] = {"kind": "element", "id": node_id, "tag": tag, "location": location()}
    if style:
        node["style"] = style
    if children:
        node["children"] = children
    if role is not None:
        node["role"] = role
    return node


def text_node(node_id: str, text: str) -> dict[str, Any]:
    return {
        "kind": "text",
        "id": node_id,
        "parts": [{"kind": "literal", "value": text}],
        "location": location(),
    }


def layer(node_id: str, style: list[dict[str, Any]], child: dict[str, Any], order: int) -> dict[str, Any]:
    return {
        "kind": "layer",
        "id": node_id,
        "style": style,
        "from": style_source(f"layer {order}"),
        "children": [child],
        "location": location(),
    }


def clamp() -> dict[str, Any]:
    return {
        "kind": "clamp",
        "min": plain_length(10),
        "preferred": plain_length(20),
        "max": plain_length(30),
    }


def tracks(kind: str | None = None) -> dict[str, Any]:
    if kind in (None, "length"):
        first: Any = plain_length(48)
    elif kind == "fr":
        first = {"fr": 1}
    elif kind in ("auto", "min-content", "max-content"):
        first = kind
    elif kind == "minmax":
        first = {"min": plain_length(24), "max": {"fr": 1}}
    else:
        raise ValueError(f"unknown track kind {kind}")
    return {"kind": "tracks", "tracks": [first, {"fr": 1}]}


def transforms(op: str | None = None) -> dict[str, Any]:
    operations = {
        "translate": {"translate": {"x": {"value": 12, "unit": "px"}, "y": {"value": 8, "unit": "px"}}},
        "scale": {"scale": {"x": 1.25, "y": 0.75}},
        "rotate": {"rotate": {"degrees": 15}},
    }
    selected = [operations[op]] if op else list(operations.values())
    return {"kind": "transforms", "operations": selected}


def fill_layers() -> dict[str, Any]:
    return {
        "kind": "fillLayers",
        "layers": [
            {
                "paint": {"kind": "solid", "color": "#ffff00"},
                "size": {"kind": "auto"},
                "position": {"x": {"alignment": 0}, "y": {"alignment": 0}},
                "repeat": {"x": "repeat", "y": "repeat"},
                "origin": "paddingBox",
                "clip": "borderBox",
            },
            {
                "paint": {
                    "kind": "linearGradient",
                    "angle": 90,
                    "stops": [
                        {"color": "#ff0000", "start": {"value": 0, "unit": "percent"}},
                        {"color": "#0000ff", "start": {"value": 100, "unit": "percent"}},
                    ],
                },
                "size": {"kind": "explicit", "width": {"value": 48, "unit": "px"}, "height": {"value": 32, "unit": "px"}},
                "position": {"x": {"alignment": 0}, "y": {"alignment": 0}},
                "repeat": {"x": "noRepeat", "y": "noRepeat"},
                "origin": "paddingBox",
                "clip": "borderBox",
            },
        ],
    }


def representative_value(property_name: str, rule: Any) -> dict[str, Any]:
    if rule.tracks:
        return tracks()
    if rule.transforms:
        return transforms()
    if rule.fill_layers:
        return fill_layers()
    if rule.color:
        return color("#336699")
    if rule.text:
        return keyword("sans-serif") if property_name == "fontFamily" else keyword("2px 2px 4px #000000")
    if rule.number:
        values = {
            "order": 1,
            "zIndex": 1,
            "opacity": 0.5,
            "fontWeight": 700,
            "lineHeight": 1.5,
            "gridColumnStart": 2,
            "gridRowStart": 2,
            "gridColumnSpan": 2,
            "gridRowSpan": 2,
        }
        return number(values.get(property_name, 1))
    if rule.length:
        return length(20)
    if rule.keywords:
        return keyword(rule.keywords[0])
    raise ValueError(f"no representative value for {property_name}")


def parse_cell(cell: str) -> tuple[str, str] | tuple[None, None]:
    if cell.startswith("style."):
        property_name, value_name = cell[len("style.") :].split("=", 1)
        return property_name, value_name
    return None, None


def fixture_amount_for(property_name: str, unit: str) -> float:
    if property_name.startswith("border") and property_name.endswith("Width") or property_name == "borderWidth":
        amounts = {"px": 6, "dp": 6, "rem": 0.25, "em": 0.25, "pt": 3, "sp": 10, "percent": 5}
        viewport_units = {"vw", "vh", "svw", "svh", "lvw", "lvh", "dvw", "dvh", "vmin", "vmax"}
        return amounts.get(unit, 10 if unit in viewport_units else 6)
    amounts = {"percent": 50, "pt": 18, "rem": 1, "em": 1}
    viewport_units = {"vw", "vh", "svw", "svh", "lvw", "lvh", "dvw", "dvh", "vmin", "vmax"}
    return amounts.get(unit, 50 if unit in viewport_units else 20)


def value_for_cell(cell: str, rule: Any) -> dict[str, Any]:
    property_name, value_name = parse_cell(cell)
    assert property_name is not None
    if value_name.startswith("length:"):
        unit = value_name.split(":", 1)[1]
        # Keep canonical probe geometry integral at both proof viewports. In particular 50%
        # rasterizes exactly for 390x844 and 1440x920, and 18pt is exactly 24px.
        return length(fixture_amount_for(property_name, unit), unit)
    if value_name == "clamp":
        return clamp()
    if value_name == "number":
        return representative_value(property_name, rule)
    if value_name == "color":
        return color("#7a3e9d")
    if value_name == "text":
        return representative_value(property_name, rule)
    if value_name == "tracks":
        return tracks()
    if value_name.startswith("tracks:"):
        return tracks(value_name.split(":", 1)[1])
    if value_name == "transforms":
        return transforms()
    if value_name.startswith("transforms:"):
        return transforms(value_name.split(":", 1)[1])
    if value_name == "fillLayers":
        return fill_layers()
    if value_name == "inherit":
        return keyword("inherit")
    if value_name == "token":
        resolved = representative_value(property_name, rule)
        return {"kind": "token", "token": token_id_for(resolved), "resolved": resolved}
    if value_name == "unresolved":
        return {
            "kind": "unresolved",
            "text": "var(--fixture)",
            "reason": "fixture unresolved value",
            "refinement": representative_value(property_name, rule),
        }
    return keyword(value_name)


def token_id_for(value: dict[str, Any]) -> str:
    digest = hashlib.sha256(json.dumps(value, sort_keys=True).encode()).hexdigest()[:12]
    return f"token-{digest}"


def token_group(value: dict[str, Any]) -> str:
    kind = value.get("kind")
    if kind == "color":
        return "color"
    if kind == "length":
        return "spacing"
    return "other"


def base_styles() -> list[dict[str, Any]]:
    return [
        declaration("width", length(320)),
        declaration("height", length(180)),
        declaration("background", color("#ffffff")),
    ]


def target_base_styles(property_name: str) -> list[dict[str, Any]]:
    height_px = 120 if property_name == "alignContent" else 80
    styles = [
        declaration("width", length(160)),
        declaration("height", length(height_px)),
        declaration("background", color("#e0e0e0")),
    ]
    if property_name in (
        "display", "direction", "alignItems", "alignSelf", "alignContent",
        "justifyContent", "wrap", "grow", "shrink", "flexBasis", "rowGap", "columnGap", "gap",
    ):
        styles.insert(0, declaration("display", keyword("flex")))
        if property_name != "direction":
            styles.insert(1, declaration("direction", keyword("row")))
        if property_name in ("rowGap", "gap", "alignContent"):
            styles.insert(2, declaration("wrap", keyword("wrap")))
    if property_name in ("justifyItems", "justifySelf") or property_name.startswith("gridTemplate") or property_name.startswith("gridColumn") or property_name.startswith("gridRow"):
        styles.insert(0, declaration("display", keyword("grid")))
    if property_name.startswith("border"):
        is_edge_width = property_name.endswith("Width") and property_name != "borderWidth"
        if not is_edge_width:
            styles.append(declaration("borderWidth", length(6)))
        edge = None
        for candidate in ("Top", "Right", "Bottom", "Left"):
            if property_name == f"border{candidate}Color" or property_name == f"border{candidate}Style":
                edge = candidate
        if edge is not None:
            for candidate in ("Top", "Right", "Bottom", "Left"):
                if candidate != edge:
                    styles.append(declaration(f"border{candidate}Width", length(0)))
        styles.append(declaration("borderColor", color("#000000")))
        styles.append(declaration("borderStyle", keyword("solid")))
    return styles


def scenario_tree(prefix: str, property_name: str | None, value: dict[str, Any] | None) -> dict[str, Any]:
    if property_name == "justifyItems":
        is_stretch = value == keyword("stretch")
        child_style = [declaration("height", length(24)), declaration("background", color("#2050a0"))]
        if not is_stretch:
            child_style.insert(0, declaration("width", length(32)))
        target_styles = target_base_styles(property_name)
        if value is not None:
            target_styles.append(declaration(property_name, value))
        child = element(f"{prefix}-child-a", child_style)
        target = element(f"{prefix}-target", target_styles, [child], role="container")
        return element(f"{prefix}-root", base_styles(), [target], role="container")

    if property_name == "justifySelf":
        is_stretch = value == keyword("stretch")
        resolved_keyword = (
            value.get("value")
            if isinstance(value, dict) and value.get("kind") == "keyword"
            else (value.get("resolved", {}).get("value") if isinstance(value, dict) and value.get("kind") == "token" else None)
        )
        container_justify = "end" if resolved_keyword in ("auto", "start") else "start"
        target_styles = target_base_styles(property_name) + [
            declaration("justifyItems", keyword(container_justify)),
        ]
        child_style = [declaration("height", length(24)), declaration("background", color("#2050a0"))]
        if not is_stretch:
            child_style.insert(0, declaration("width", length(32)))
        if value is not None:
            child_style.append(declaration(property_name, value))
        child = element(f"{prefix}-child-a", child_style)
        target = element(f"{prefix}-target", target_styles, [child], role="container")
        return element(f"{prefix}-root", base_styles(), [target], role="container")

    if property_name == "alignSelf":
        is_stretch = value == keyword("stretch")
        resolved_keyword = (
            value.get("value")
            if isinstance(value, dict) and value.get("kind") == "keyword"
            else (value.get("resolved", {}).get("value") if isinstance(value, dict) and value.get("kind") == "token" else None)
        )
        container_align = "end" if resolved_keyword in ("auto", "start") else "start"
        target_styles = target_base_styles(property_name) + [
            declaration("alignItems", keyword(container_align)),
        ]
        child_style = [declaration("width", length(32)), declaration("background", color("#2050a0"))]
        if not is_stretch:
            child_style.insert(1, declaration("height", length(24)))
        if value is not None:
            child_style.append(declaration(property_name, value))
        child = element(f"{prefix}-child-a", child_style)
        target = element(f"{prefix}-target", target_styles, [child], role="container")
        return element(f"{prefix}-root", base_styles(), [target], role="container")

    if property_name == "alignContent":
        is_stretch = value == keyword("stretch")
        child_a_style = [declaration("width", length(100)), declaration("background", color("#2050a0"))]
        child_b_style = [declaration("width", length(100)), declaration("background", color("#3c8c3c"))]
        if not is_stretch:
            child_a_style.insert(1, declaration("height", length(24)))
            child_b_style.insert(1, declaration("height", length(24)))
        target_styles = target_base_styles(property_name)
        if value is not None:
            target_styles.append(declaration(property_name, value))
        children = [
            element(f"{prefix}-child-a", child_a_style),
            element(f"{prefix}-child-b", child_b_style),
        ]
        target = element(f"{prefix}-target", target_styles, children, role="container")
        return element(f"{prefix}-root", base_styles(), [target], role="container")

    child_width = 100 if property_name == "wrap" else 32
    child_boxes = [
        element(f"{prefix}-child-a", [declaration("width", length(child_width)), declaration("height", length(24)), declaration("background", color("#2050a0"))]),
        element(f"{prefix}-child-b", [declaration("width", length(child_width)), declaration("height", length(24)), declaration("background", color("#3c8c3c"))]),
    ]
    if property_name == "rowGap":
        child_boxes = [
            element(f"{prefix}-child-a", [declaration("width", length(140)), declaration("height", length(24)), declaration("background", color("#2050a0"))]),
            element(f"{prefix}-child-b", [declaration("width", length(32)), declaration("height", length(24)), declaration("background", color("#3c8c3c"))]),
        ]
    elif property_name == "gap":
        child_boxes = [
            element(f"{prefix}-child-a", [declaration("width", length(56)), declaration("height", length(24)), declaration("background", color("#2050a0"))]),
            element(f"{prefix}-child-b", [declaration("width", length(56)), declaration("height", length(24)), declaration("background", color("#3c8c3c"))]),
            element(f"{prefix}-child-c", [declaration("width", length(32)), declaration("height", length(24)), declaration("background", color("#cc3333"))]),
        ]
    layout_properties = {
        "display", "direction", "alignItems", "justifyContent", "wrap", "grow", "shrink",
        "flexBasis", "rowGap", "columnGap", "gap", "order", "paddingTop", "paddingBottom", "paddingStart", "paddingEnd", "gridTemplateColumns",
        "gridTemplateRows", "gridColumnStart", "gridColumnSpan", "gridRowStart", "gridRowSpan",
        "position", "zIndex", "isolation", "writingDirection",
    }
    target_children: list[dict[str, Any]] = child_boxes if property_name in layout_properties else []
    if property_name in ("color", "fontFamily", "fontSize", "fontWeight", "fontStyle", "lineHeight", "letterSpacing", "textAlign", "textDecorationLine", "verticalAlign", "textTransform", "whiteSpace", "fontOpticalSize", "lineSpacing"):
        target_children = [text_node(f"{prefix}-text", "Aa fixture text")]
    target_styles = target_base_styles(property_name or "")
    validator_inherit_gap = property_name in ("gridTemplateColumns", "gridTemplateRows", "transform", "fillLayers") and value == keyword("inherit")
    if property_name is not None and value is not None and not validator_inherit_gap:
        target_styles.append(declaration(property_name, value))
    target = element(f"{prefix}-target", target_styles, target_children, role="container")
    return element(f"{prefix}-root", base_styles(), [target], role="container")


def whenScenario(prefix: str, condition_name: str) -> dict[str, Any]:
    if condition_name == "minWidth":
        condition: dict[str, Any] = {"minWidth": {"value": 300, "unit": "px"}}
    elif condition_name == "maxWidth":
        condition = {"maxWidth": {"value": 500, "unit": "px"}}
    elif condition_name == "interaction":
        condition = {"interaction": "pressed"}
    elif condition_name == "colorScheme":
        condition = {"colorScheme": "dark"}
    elif condition_name == "expr":
        condition = {"expr": {"kind": "literal", "value": True}, "equals": True}
    else:
        raise ValueError(condition_name)
    conditional = declaration("background", color("#123456"), condition)
    target = element(f"{prefix}-target", target_base_styles("background") + [conditional], role="container")
    return element(f"{prefix}-root", base_styles(), [target], role="container")


def layerScenario(prefix: str) -> dict[str, Any]:
    inner = element(
        f"{prefix}-target",
        [declaration("width", length(100)), declaration("height", length(60)), declaration("background", color("#204060"))],
        role="container",
    )
    middle = layer(f"{prefix}-layer-inner", [declaration("paddingStart", length(10)), declaration("background", color("#cc3333"))], inner, 2)
    outer = layer(f"{prefix}-layer-outer", [declaration("paddingStart", length(20)), declaration("background", color("#33cc33"))], middle, 1)
    return element(f"{prefix}-root", base_styles(), [outer], role="container")


def roleScenario(prefix: str, role: str) -> dict[str, Any]:
    children = [text_node(f"{prefix}-text", "role fixture")] if role in ("text", "button", "link", "listItem") else None
    target = element(f"{prefix}-target", target_base_styles(""), children, role=role)
    return element(f"{prefix}-root", base_styles(), [target], role="container")


def motion_spec(cell: str, prefix: str) -> tuple[dict[str, Any], dict[str, Any]]:
    if cell.startswith("motion.trigger."):
        trigger_name = cell.rsplit(".", 1)[1]
        if trigger_name == "state":
            trigger: dict[str, Any] = {"kind": "state", "condition": {"expr": {"kind": "literal", "value": True}, "equals": True}}
        elif trigger_name == "presence":
            trigger = {"kind": "presence", "phase": "enter"}
        else:
            trigger = {"kind": trigger_name}
        easing = {"kind": "linear"}
    else:
        trigger = {"kind": "presence", "phase": "enter"}
        easing_name = cell.rsplit(".", 1)[1]
        easing = {"kind": "cubicBezier", "points": [0.2, 0.0, 0.0, 1.0]} if easing_name == "cubicBezier" else {"kind": easing_name}
    target = element(
        f"{prefix}-target",
        target_base_styles("opacity") + [declaration("opacity", number(0.25))],
        role="container",
    )
    root = element(f"{prefix}-root", base_styles(), [target], role="container")
    motion = {
        "id": f"{prefix}-motion",
        "target": f"{prefix}-target",
        "property": "opacity",
        "trigger": trigger,
        "from": number(0.25),
        "to": number(1),
        "durationMs": 400,
        "easing": easing,
        "location": location(),
    }
    return root, motion


def build() -> tuple[dict[str, Any], dict[str, Any]]:
    cells = derive_cells()
    rules = property_rules()
    components: list[dict[str, Any]] = []
    motions: list[dict[str, Any]] = []
    expectations: list[dict[str, Any]] = []
    token_values: dict[str, dict[str, Any]] = {}

    for index, cell in enumerate(cells):
        prefix = f"n{index:04d}"
        component_id = f"cell-{index:04d}"
        property_name, value_name = parse_cell(cell)
        motion: dict[str, Any] | None = None
        if property_name is not None:
            value = value_for_cell(cell, rules[property_name])
            if value.get("kind") == "token":
                token_values[value["token"]] = value["resolved"]
            root = scenario_tree(prefix, property_name, value)
        elif cell.startswith("when."):
            root = whenScenario(prefix, cell.split(".", 1)[1])
        elif cell == "node.layer":
            root = layerScenario(prefix)
        elif cell.startswith("role."):
            root = roleScenario(prefix, cell.rsplit(".", 1)[1])
        elif cell.startswith("motion."):
            root, motion = motion_spec(cell, prefix)
            motions.append(motion)
        else:
            raise ValueError(f"unhandled cell {cell}")

        components.append({
            "id": component_id,
            "name": cell,
            "location": location(),
            "root": root,
        })
        expectations.append({
            "cell": cell,
            "component": component_id,
            "assertion": {
                "kind": "scene-contract",
                "note": "The scene isolates the cell value. A supported result requires a property-specific semantic probe derived from the meaning sentence; the current harness treats that probe as unimplemented and never counts capture existence as proof.",
            },
            "captures": [
                {"width": 390, "height": 844, "fontScale": 1.0},
                {"width": 1440, "height": 920, "fontScale": 1.0},
            ] + ([{"width": 390, "height": 844, "fontScale": 1.3}] if "=length:sp" in cell else []),
        })

    tokens = []
    for token_id in sorted(token_values):
        value = token_values[token_id]
        tokens.append({
            "id": token_id,
            "name": token_id,
            "group": token_group(value),
            "value": value,
            "syntax": "inline",
            "location": location(),
        })

    model = {
        "schemaVersion": 1,
        "extractor": {"name": "dui-render-android-fixture", "version": "0.4.0"},
        "files": [{"path": FILE_PATH, "language": "typescript", "sha256": SHA256_ZERO}],
        "components": components,
        "tokens": tokens,
        "motion": sorted(motions, key=lambda item: item["id"]),
    }
    manifest = {
        "schemaVersion": 1,
        "fixture": "adapters/render-android/fixtures/cells.json",
        "cellCount": len(cells),
        "expectations": expectations,
    }
    return model, manifest


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true", help="verify that the committed fixtures are current")
    args = parser.parse_args()
    root = repo_root()
    fixture_path = root / "adapters/render-android/fixtures/cells.json"
    manifest_path = root / "adapters/render-android/fixtures/expectations.json"
    model, manifest = build()
    model_text = json.dumps(model, separators=(",", ":"), sort_keys=False) + "\n"
    manifest_text = json.dumps(manifest, separators=(",", ":"), sort_keys=False) + "\n"
    if args.check:
        ok = fixture_path.read_text() == model_text and manifest_path.read_text() == manifest_text
        if not ok:
            raise SystemExit("fixtures are not current; run generate_fixtures.py")
        print(f"fixtures current: {manifest['cellCount']} cells")
        return
    fixture_path.write_text(model_text)
    manifest_path.write_text(manifest_text)
    print(f"wrote {fixture_path} and {manifest_path}: {manifest['cellCount']} cells")


if __name__ == "__main__":
    main()
