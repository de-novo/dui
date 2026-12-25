"""Check the raw scroll comparisons independently of the official verdicts."""
import hashlib
import json
import subprocess
import sys
from pathlib import Path

host, run = map(Path, sys.argv[1:])
draw = run / "draw"


def read(path):
    return json.loads(path.read_bytes())


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def rgb(path):
    # The whole layoutlib capture occupies the top left of the GPUI screen.
    data = subprocess.check_output([
        "ffmpeg", "-v", "error", "-i", str(path), "-vf", "crop=272:200:0:0",
        "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-",
    ])
    assert len(data) == 272 * 200 * 3
    return data


def changed(a, b):
    return sum(any(abs(a[i + j] - b[i + j]) > 2 for j in range(3))
               for i in range(0, len(a), 3))


def remove(node, prop):
    for declaration in list(node.get("style", [])):
        if declaration["property"] == prop:
            node["style"].remove(declaration)
            yield declaration
    for child in node.get("children", []):
        yield from remove(child, prop)


# Find the actual redraw by matching the entire expanded model after
# removing one declaration. The numbering of redraws can change.
redraws = {p: read(p) for p in (draw / "without").glob("*.json")
           if not p.name.endswith(".png.json") and b"layout.scroll_initial_" in p.read_bytes()}
rows = {(row["id"], row["scene"]): row for row in read(run / "results.json")}
print("case", "dp", "verdict", "officialPixels", "rawPixels", "removedRawPixels",
      "hostChange", "gpuiChange", "hostSHA256", "gpuiSHA256", "redrawSHA256", sep="\t")
for axis, distance in [("x", 27), ("y", 41)]:
    for scheme in ["light", "dark"]:
        base = f"layout.scroll_initial_{axis}"
        before = rgb(host / f"{base}_zero-{scheme}@2x.png")
        for case, amount in [(base, distance), (base + "_zero", 0)]:
            name = f"{case}-{scheme}"
            result = rows[case, scheme]
            model = read(draw / "expanded" / f"{name}.json")
            prop = "initialScrollOffset" + axis.upper()
            decl, = remove(model["components"][0]["root"], prop)
            assert decl["value"] == {"kind": "length", "value": amount, "unit": "dp"}
            assert decl["from"]["text"] == f'android:scroll{axis.upper()}="{amount}dp"'
            match, = [p for p, data in redraws.items() if data == model]
            reference = host / f"{name}@2x.png"
            output = draw / "dui" / f"{name}.png"
            redraw = match.with_suffix(".png")
            actual, rendered, without = map(rgb, [reference, output, redraw])
            counts = (changed(actual, rendered), changed(before, without),
                      changed(actual, before), changed(rendered, without))
            print(name, amount, result["verdict"], result["pixels"], *counts,
                  digest(reference), digest(output), digest(redraw), sep="\t")
            assert result["verdict"] == "equal" and result["pixels"] == 0
            assert actual == rendered and before == without
            assert counts[2] == counts[3] and (counts[2] > 0) == (amount > 0)
