"""Prepare the four unmodified generated cells and their independent diagnostic controls."""
import json
import sys
from copy import deepcopy
from pathlib import Path

CASES = ("literal", "omitted", "contrast", "rtl", "junction", "touch", "hidden",
         "zero", "continuation", "span", "separated", "alternate")


def add(node, name, value):
    source = {"syntax": "inline", "text": name + ": fixture", "location": node["location"]}
    node["style"].append({"property": name, "value": value, "from": source})


def px(amount):
    return {"kind": "length", "value": amount, "unit": "px"}


def position(item, axis):
    name = "grid" + axis.title() + "Start"
    return next(d for d in item["style"] if d["property"] == name)["value"]


def neighbours(grid, axis, other, end, case):
    side = 1 if end == "Start" else 3
    items = grid["children"]
    if case == "separated":
        for item in items:
            position(item, other)["value"] = 4 - side
    for i in range(2 if case in ("continuation", "separated") else 1):
        item = deepcopy(items[i])
        item["id"] = "root.0." + str(2 + i)
        position(item, other)["value"] = side
        if case == "span":
            add(item, "grid" + axis.title() + "Span", {"kind": "number", "value": 2})
        items.append(item)
    if case == "hidden":
        add(grid, other + "DividerStyle", {"kind": "keyword", "value": "hidden"})
    if case == "zero":
        add(grid, other + "DividerWidth", px(0))


def control(model, axis, other, end, prop, case):
    copy = deepcopy(model)
    grid = copy["components"][0]["root"]["children"][0]
    entries = grid["style"]
    tested = [d["value"] for d in entries if d["property"] == prop]
    assert tested == [{"kind": "length", "unit": "percent", "value": n} for n in (60, 30)]
    grid["style"] = [d for d in entries if d["property"] != prop]
    if case == "literal":
        add(grid, prop, px(6 if axis == "column" else 9))
    elif case != "omitted":
        name = prop.replace("Cap", "Junction") if case == "junction" else prop
        add(grid, name, tested[0 if case == "contrast" else 1])
    if case == "rtl":
        add(grid, "writingDirection", {"kind": "keyword", "value": "rtl"})
    if case == "alternate":
        for entry in grid["style"]:
            if entry["property"] == other + "Gap":
                entry["value"] = px(10)
            if other == "column" and entry["property"] == "width":
                entry["value"] = px(110)
    if case in ("touch", "hidden", "zero", "continuation", "span", "separated"):
        neighbours(grid, axis, other, end, case)
    return copy


def prepare(root):
    for group in ("cells", "controls"):
        (root / group).mkdir(parents=True)
    for axis, other in (("column", "row"), ("row", "column")):
        source = Path(f"adapters/render-web/fixtures/cell-sets/style.{axis}.json")
        cells = json.loads(source.read_bytes())["cells"]
        for end in ("Start", "End"):
            prop = axis + "DividerInsetCap" + end
            model = cells[f"style.{prop}=length:percent"]["model"]
            (root / "cells" / f"style.{prop}--length@percent.json").write_text(json.dumps(model))
            for case in CASES:
                data = control(model, axis, other, end, prop, case)
                (root / "controls" / f"{prop}-{case}.json").write_text(json.dumps(data))


if __name__ == "__main__":
    prepare(Path(sys.argv[1]))
