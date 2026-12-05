"""Derive the dui 0.4 render-cell list from the merged schema and validator.

The validator is the only place that records which scalar kinds and keywords each
style property accepts, so this module parses that table instead of repeating it.
The parser is deliberately strict: when the table shape changes, derivation fails
rather than silently producing an incomplete column.
"""

from __future__ import annotations

import json
import re
from dataclasses import dataclass
from pathlib import Path
from typing import Any

ROOT_MARKERS = ("schemas/source-model.v1.schema.json", "crates/dui-core/src/source_model/validate.rs")
TRACK_KINDS = ("length", "fr", "auto", "min-content", "max-content", "minmax")
TRANSFORM_OPS = ("translate", "scale", "rotate")
WHEN_CONDITIONS = ("minWidth", "maxWidth", "interaction", "colorScheme", "expr")
MOTION_TRIGGERS = ("state", "presence", "gesture", "scroll")
MOTION_EASINGS = ("linear", "ease", "ease-in", "ease-out", "ease-in-out", "cubicBezier")
COMMON_CELLS = ("inherit", "token", "unresolved")


@dataclass(frozen=True)
class PropertyRule:
    length: bool = False
    number: bool = False
    color: bool = False
    text: bool = False
    tracks: bool = False
    transforms: bool = False
    fill_layers: bool = False
    keywords: tuple[str, ...] = ()


def repo_root(start: Path | None = None) -> Path:
    here = (start or Path(__file__)).resolve()
    for candidate in (here, *here.parents):
        if all((candidate / marker).exists() for marker in ROOT_MARKERS):
            return candidate
    raise RuntimeError("could not find the dui repository root")


def _lower_first(variant: str) -> str:
    return variant[0].lower() + variant[1:]


def _parse_scalar_accept_table(validate_text: str) -> dict[str, PropertyRule]:
    start = validate_text.index("let (length, number, color, keywords)")
    end = validate_text.index("    };\n    match value", start)
    body = validate_text[start:end]
    body = body[body.index("match property {") + len("match property {") :]
    normalized = re.sub(r"\s+", " ", body)
    arm_pattern = re.compile(r"(P::[A-Za-z0-9]+(?:\s*\|\s*P::[A-Za-z0-9]+)*)\s*=>")
    arms = list(arm_pattern.finditer(normalized))
    if not arms:
        raise RuntimeError("no property arms found in accepts()")

    rules: dict[str, PropertyRule] = {}
    for index, match in enumerate(arms):
        variants = re.findall(r"P::([A-Za-z0-9]+)", match.group(1))
        expr_end = arms[index + 1].start() if index + 1 < len(arms) else len(normalized)
        expr = normalized[match.end() : expr_end]
        if "unreachable!" in expr:
            continue
        tuple_match = re.search(
            r"\(\s*(true|false),\s*(true|false),\s*(true|false),\s*(None|Some)", expr
        )
        if tuple_match is None:
            raise RuntimeError(f"could not parse accepts() tuple for {match.group(1)}")
        length, number, color = (part == "true" for part in tuple_match.groups()[:3])
        text = bool(re.search(r",\s*None\s*\)", expr))
        keywords: list[str] = []
        if not text:
            if re.search(r"Some\(SIZE\)", expr):
                keywords = ["auto", "fill", "fit"]
            else:
                keyword_match = re.search(r"Some\s*\(\s*&\[(.*?)\]\s*\)", expr)
                if keyword_match is None:
                    raise RuntimeError(f"could not parse accepts() keywords for {match.group(1)}")
                keywords = re.findall(r'"([^"]+)"', keyword_match.group(1))
        for variant in variants:
            rules[_lower_first(variant)] = PropertyRule(
                length=length,
                number=number,
                color=color,
                text=text,
                keywords=tuple(keywords),
            )
    return rules


def property_rules(root: Path | None = None) -> dict[str, PropertyRule]:
    root = root or repo_root()
    schema = json.loads((root / "schemas/source-model.v1.schema.json").read_text())
    validate_text = (root / "crates/dui-core/src/source_model/validate.rs").read_text()
    properties: list[str] = schema["$defs"]["styleProperty"]["enum"]
    rules = _parse_scalar_accept_table(validate_text)

    # Grid and transform values return before the scalar table in accepts().
    for property_name in ("gridTemplateColumns", "gridTemplateRows"):
        rules[property_name] = PropertyRule(tracks=True)
    rules["transform"] = PropertyRule(transforms=True)
    rules["gridColumnStart"] = PropertyRule(number=True, keywords=("auto",))
    rules["gridRowStart"] = PropertyRule(number=True, keywords=("auto",))
    rules["gridColumnSpan"] = PropertyRule(number=True)
    rules["gridRowSpan"] = PropertyRule(number=True)
    rules["gridColumnEnd"] = PropertyRule(number=True, keywords=("auto",))
    rules["gridRowEnd"] = PropertyRule(number=True, keywords=("auto",))
    rules["fillLayers"] = PropertyRule(fill_layers=True)

    missing = [name for name in properties if name not in rules]
    extra = [name for name in rules if name not in properties]
    if missing or extra:
        raise RuntimeError(f"accepts() derivation mismatch: missing={missing}, extra={extra}")
    return {name: rules[name] for name in properties}


def schema_data(root: Path | None = None) -> dict[str, Any]:
    root = root or repo_root()
    return json.loads((root / "schemas/source-model.v1.schema.json").read_text())


def derive_cells(root: Path | None = None) -> list[str]:
    root = root or repo_root()
    schema = schema_data(root)
    units: list[str] = schema["$defs"]["length"]["properties"]["unit"]["enum"]
    roles: list[str] = schema["$defs"]["elementRole"]["enum"]
    rules = property_rules(root)

    cells: list[str] = []
    for property_name, rule in rules.items():
        if rule.length:
            cells.extend(f"style.{property_name}=length:{unit}" for unit in units)
            cells.append(f"style.{property_name}=clamp")
        if rule.number:
            cells.append(f"style.{property_name}=number")
        if rule.color:
            cells.append(f"style.{property_name}=color")
        if rule.text:
            cells.append(f"style.{property_name}=text")
        if rule.tracks:
            cells.append(f"style.{property_name}=tracks")
            cells.extend(f"style.{property_name}=tracks:{kind}" for kind in TRACK_KINDS)
        if rule.transforms:
            cells.append(f"style.{property_name}=transforms")
            cells.extend(f"style.{property_name}=transforms:{op}" for op in TRANSFORM_OPS)
        if rule.fill_layers:
            cells.append(f"style.{property_name}=fillLayers")
        cells.extend(f"style.{property_name}={keyword}" for keyword in rule.keywords)
        cells.extend(f"style.{property_name}={kind}" for kind in COMMON_CELLS)

    cells.extend(f"when.{condition}" for condition in WHEN_CONDITIONS)
    cells.append("node.layer")
    cells.extend(f"role.{role}" for role in roles)
    cells.extend(f"motion.trigger.{trigger}" for trigger in MOTION_TRIGGERS)
    cells.extend(f"motion.easing.{easing}" for easing in MOTION_EASINGS)

    if len(cells) != len(set(cells)):
        duplicates = sorted({cell for cell in cells if cells.count(cell) > 1})
        raise RuntimeError(f"duplicate derived cells: {duplicates}")
    return cells


def load_column(path: Path) -> dict[str, Any]:
    return json.loads(path.read_text())


def column_cell_errors(column: dict[str, Any], root: Path | None = None) -> list[str]:
    expected = derive_cells(root)
    actual_value = column.get("cells", [])
    actual = [item.get("cell") for item in actual_value if isinstance(item, dict)]
    errors: list[str] = []
    missing = [cell for cell in expected if cell not in actual]
    unknown = [cell for cell in actual if cell not in expected]
    duplicated = sorted({cell for cell in actual if actual.count(cell) > 1})
    if missing:
        errors.append(f"missing {len(missing)} cells, first: {missing[0]}")
    if unknown:
        errors.append(f"unknown {len(unknown)} cells, first: {unknown[0]}")
    if duplicated:
        errors.append(f"duplicated cells: {duplicated[:5]}")
    return errors


if __name__ == "__main__":
    for cell in derive_cells():
        print(cell)
