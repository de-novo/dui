import json, subprocess, sys
from pathlib import Path

ADAPTER = Path(__file__).resolve().parents[1]
REPO = ADAPTER.parents[1]
VALIDATOR = ADAPTER / "tools/model-validator/target/debug/dui-render-gtk-model-validator"

sys.path.insert(0, str(REPO / "adapters/render-web/model-validator"))
from acceptance import keywords as model_keywords

def schema():
    return json.loads((REPO / "schemas/source-model.v1.schema.json").read_text())

def probe(cases):
    out = subprocess.check_output([str(VALIDATOR), "probe"], input=json.dumps(cases), text=True)
    results = json.loads(out)["results"]
    return [any(r["index"] == i and r["valid"] for r in results) for i in range(len(cases))]

def derive_acceptance():
    s = schema()
    properties = s["$defs"]["styleProperty"]["enum"]
    units = s["$defs"]["length"]["properties"]["unit"]["enum"]
    roles = s["$defs"]["elementRole"]["enum"]
    keywords = sorted({word for words in model_keywords(properties) for word in words})
    cases, keys = [], []
    def add(property, kind, value, extra=None):
        keys.append((property, kind, extra)); cases.append({"property": property, "value": value})
    for p in properties:
        for unit in units: add(p, "length", {"kind":"length","value":10,"unit":unit}, unit)
        add(p, "clamp", {"kind":"clamp","min":{"value":1,"unit":"px"},"preferred":{"value":2,"unit":"px"},"max":{"value":3,"unit":"px"}})
        add(p, "number", {"kind":"number","value":2})
        add(p, "color", {"kind":"color","value":"#112233"})
        add(p, "tracks", {"kind":"tracks","tracks":[{"fr":1}]})
        add(p, "transforms", {"kind":"transforms","operations":[{"rotate":{"degrees":10}}]})
        add(p, "unresolved", {"kind":"unresolved","text":"probe","reason":"probe"})
        add(p, "inherit", {"kind":"keyword","value":"inherit"})
        add(p, "text", {"kind":"keyword","value":"zz-free-text-probe"})
        for keyword in keywords: add(p, "keyword", {"kind":"keyword","value":keyword}, keyword)
    valid = probe(cases)
    acc = {p: {"keywords":[], "lengthUnits":[], "clamp":False, "number":False, "color":False, "tracks":False, "transforms":False, "text":False, "unresolved":False, "inheritValid":False} for p in properties}
    for (p, kind, extra), ok in zip(keys, valid):
        if not ok: continue
        if kind == "length": acc[p]["lengthUnits"].append(extra)
        elif kind == "keyword": acc[p]["keywords"].append(extra)
        elif kind == "inherit": acc[p]["inheritValid"] = True
        elif kind in ("clamp", "number", "color", "tracks", "transforms", "text", "unresolved"): acc[p][kind] = True
    return properties, units, roles, acc

def derive_cells():
    properties, units, roles, acc = derive_acceptance()
    cells = []
    for p in properties:
        a = acc[p]
        for k in a["keywords"]:
            if k != "inherit" and not a["text"]: cells.append(f"style.{p}={k}")
        for unit in a["lengthUnits"]: cells.append(f"style.{p}=length:{unit}")
        if a["clamp"]: cells.append(f"style.{p}=clamp")
        if a["number"]: cells.append(f"style.{p}=number")
        if a["color"]: cells.append(f"style.{p}=color")
        if a["tracks"]:
            cells.append(f"style.{p}=tracks")
            for kind in ["length","fr","auto","min-content","max-content","minmax"]: cells.append(f"style.{p}=tracks:{kind}")
        if a["transforms"]:
            cells.append(f"style.{p}=transforms")
            for op in ["translate","scale","rotate"]: cells.append(f"style.{p}=transforms:{op}")
        if a["text"]: cells.append(f"style.{p}=text")
        # The v1 design requires inherit on every property. Keep the cell even
        # when the merged validator currently rejects it for tracks/transforms;
        # the column records those three cells unsupported instead of hiding them.
        cells.append(f"style.{p}=inherit")
        cells.append(f"style.{p}=token")
        cells.append(f"style.{p}=unresolved")
    cells += [f"when.{x}" for x in ["minWidth","maxWidth","interaction","colorScheme","expr"]]
    cells.append("node.layer")
    cells += [f"role.{x}" for x in roles]
    cells += [f"motion.trigger.{x}" for x in ["state","presence","gesture","scroll"]]
    cells += [f"motion.easing.{x}" for x in ["linear","ease","ease-in","ease-out","ease-in-out","cubicBezier"]]
    if len(cells) != len(set(cells)): raise RuntimeError("duplicate cell ids")
    return cells, roles, acc

def encode_cell(cell):
    return cell.replace("=", "__").replace(":", "-").replace("/", "_") + ".json"

if __name__ == "__main__":
    cells, _, _ = derive_cells()
    print(json.dumps({"count": len(cells), "cells": cells}, indent=2))
