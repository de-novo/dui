"""Produce only model inputs. All picture bytes come from the headless GPUI host."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

SCREENS = [(390, 844), (1440, 920)]
ROWS = ["Omitted geometry", "Explicit zeros", "Offset and blur", "Triangle path",
        "Path then nil", "Half opacity fill", "Two islands"]
API = ["UIKit", "CALayer"]
CONVERT = """
import {readFileSync} from "node:fs";
import {convertElements} from "./scripts/platforms/convert.mjs";
process.stdout.write(JSON.stringify(convertElements(JSON.parse(readFileSync(0,"utf8")))));
"""


def run(root, target, data):
    env = dict(os.environ, CARGO_TARGET_DIR=str(target))
    return json.loads(subprocess.check_output(["node", "--input-type=module", "-e", CONVERT],
                                              cwd=root, env=env, input=data))


def raw(value):
    return json.dumps(value, separators=(",", ":")).encode()


def dp(n):
    return {"unit": "dp", "value": n}


def shadow(col, row, w, h):
    values = {"opacity": 0.74}
    if row:
        x, y, radius = (0, 0, 0) if row == 1 else (10, 8, 4)
        values.update(offset=dict(width=dp(x), height=dp(y)), radius=radius)
    parts = list(values.items())
    if row in [3, 4]:
        parts.append(("path", {"data": f"M0 0H{w+12}L{w//2} {h+4}Z", "fillType": "nonzero"}))
    if row == 4:
        parts.append(("path", None))
    for name, value in parts:
        path = "QuartzCore.CALayer.shadow" + name.title() if col else "UIKit.UIShadowProperties." + name
        yield dict(path=path, value=value, **({"unit": "dp"} if name == "radius" else {}))


def scene(width, height):
    mobile = width == 390
    source = bytearray(b"[\n")
    nodes, groups = [], []

    def add(key, box, color=None, text=None, size=14, weight="regular", more=(), parent="page"):
        fields = dict(zip(["x", "y", "width", "height"], map(dp, box)))
        inputs = [dict(path="QuartzCore.CALayer.frame", value=fields)]
        if color:
            inputs.append(dict(path="UIKit.UILabel.textColor" if text else "QuartzCore.CALayer.backgroundColor", value=color))
        if text:
            inputs.append(dict(path="UIKit.UILabel.font", value=dict(pointSize=dp(size), weight=dict(value=weight))))
        inputs.extend(more)
        line = raw(dict(id=key, text=text, inputs=inputs))
        if nodes:
            source.extend(b",\n")
        loc = dict(file="facts.json", line=len(nodes)+2, column=1, start=len(source), end=len(source)+len(line))
        source.extend(line)
        origin = dict(syntax="inline", text=line.decode(), location=loc)
        groups.append([dict(platform="iOS", **item, **{"from": origin}) for item in inputs])
        nodes.append((key, loc, parent, text))

    dark, slate = [23, 40, 67, 255], [63, 83, 107, 255]
    margin = 18 if mobile else 84
    add("page", [0, 0, width, height], [247, 249, 252, 255])
    add("title", [margin, 15, width-2*margin, 38], dark, "Shadow geometry", 23 if mobile else 30, "bold")
    left = [margin, 205] if mobile else [494, 956]
    w, h = (112, 37) if mobile else (270, 46)
    for col, api in enumerate(API):
        add("head"+str(col), [left[col], 56, 165, 28], dark, api, 16 if mobile else 21, "semibold")
    for i, label in enumerate(ROWS):
        y = (90 + 106*i) if mobile else (109 + 114*i)
        add("line"+str(i), [margin, y-5, width-2*margin, 1], [214, 222, 233, 255])
        add("label"+str(i), [margin, y+(3 if mobile else 33), 260, 27], slate,
            f"0{i+1}   {label}", 13 if mobile else 19, "medium")
        for col, api in enumerate(API):
            key = f"{api}{i}"
            x, top = left[col] + (13 if mobile else 0), y + (34 if mobile else 21)
            ink = [13, 120, 118] if not col else [52, 90, 172]
            add(key, [x, top, w, h], ink+[128 if i==5 else 0 if i==6 else 255],
                more=shadow(col, i, w, h))
            if i == 6:
                for j in range(2):
                    add(key+"child"+str(j), [j*(w-w//3), 0, w//3, h], ink+[255], parent=key)
    return bytes(source+b"\n]\n"), nodes, groups


def model(source, nodes, results):
    elements = {}
    for (key, loc, parent, text), result in zip(nodes, results, strict=True):
        children = []
        if text:
            children.append(dict(kind="text", id=key+"Text", location=loc, parts=[dict(kind="literal", value=text)]))
        node = dict(kind="element", id=key, location=loc, tag="UILabel" if text else "CALayer",
                    children=children, **result)
        elements[key] = node
        if key != "page":
            elements[parent]["children"].append(node)
    root = elements["page"]
    return dict(schemaVersion=1, extractor=dict(name="shadow-controls", version="1"),
                files=[dict(path="facts.json", language="json", sha256=hashlib.sha256(source).hexdigest())],
                documentStyle=dict(rootFontSize=dict(unit="px", value=16), colorScheme="light"),
                components=[dict(id="facts.json#Sheet", name="Sheet", location=root["location"], root=root)])


def draw(out, base, pin, final):
    jobs = []
    for w,h in SCREENS:
        folder = out / f"{w}x{h}"
        folder.mkdir(parents=True, exist_ok=True)
        source, nodes, groups = scene(w,h)
        (folder/"facts.json").write_bytes(source)
        data = raw(groups)
        (folder/"input.json").write_bytes(data)
        omit = [[f for f in row if not f["path"].endswith((".opacity", "shadowOpacity"))] for row in groups]
        for phase, repo, payload in [("before",base,data), ("pin",pin,data), ("after",final,data), ("omit",final,raw(omit))]:
            result = run(repo,repo/"target",payload)
            gaps = {node[0]:r["unresolvedStyle"][0]["reason"] for node,r in zip(nodes,result) if r["unresolvedStyle"]}
            print(w,phase,gaps,flush=True)
            assert set(gaps) == ({"UIKit4","CALayer4"} if phase=="before" else set())
            path = folder/(phase+".json")
            path.write_bytes(raw(model(source,nodes,result)))
            jobs.append(f"{path}\t{folder}/{phase}.png\t{w}\t{h}\n")
        assert (folder/"pin.json").read_bytes()==(folder/"after.json").read_bytes()
    batch = out/"draw.tsv"
    batch.write_text("".join(jobs))
    subprocess.run([final/"target/debug/draw-models", batch],check=True,
                   env=dict(os.environ,DUI_DRAW_BOXES="1",DUI_DRAW_RGBA="1"))


if __name__ == "__main__":
    draw(*map(Path,sys.argv[1:]))
