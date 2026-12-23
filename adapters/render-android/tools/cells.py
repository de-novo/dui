"""Derive the dui 0.4 render-cell list from the merged schema and validator.

The model is the only place that records which value kinds and keywords each style
property accepts, so this module asks the model validator instead of repeating it.
"""

from __future__ import annotations

import json
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "render-web/model-validator"))
from acceptance import value_kinds

ROOT_MARKERS = ("schemas/source-model.v1.schema.json", "adapters/render-web/model-validator/acceptance.py")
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


def property_rules(root: Path | None = None) -> dict[str, PropertyRule]:
    properties: list[str] = schema_data(root)["$defs"]["styleProperty"]["enum"]
    return {
        name: PropertyRule(
            length=kinds["length"],
            number=kinds["number"],
            color=kinds["color"],
            text=kinds["text"],
            tracks=kinds["tracks"],
            transforms=kinds["transforms"],
            fill_layers=kinds["fillLayers"],
            keywords=tuple(kinds["keywords"]),
        )
        for name, kinds in value_kinds(properties).items()
    }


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
