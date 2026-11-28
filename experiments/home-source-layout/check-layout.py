"""Exercise grid track selection and anonymous inline runs independently."""
import json
import subprocess
import sys

binary = sys.argv[1]


def node(name, display, children=(), *, css=None, advance=0):
    return {
        "id": name, "tag": "#text" if advance else "div",
        "css": {"display": display, "line-height": "20px", **(css or {})},
        "children": list(children), "lines": [advance] if advance else [],
        "words": [advance] if advance else [],
    }


def layout(tree, *options):
    data = json.dumps({"width": 300, "height": 300, "tree": tree})
    return json.loads(subprocess.check_output([binary, *options], input=data, text=True))


a = node("a", "inline", advance=30)
b = node("b", "inline", advance=50)
inline = node("root", "block", [a, b], css={"width": "300px"})
assert layout(inline)["b"][:2] == [30, 0]
assert layout(inline, "--no-inline")["b"][:2] == [0, 20]

for columns in ["repeat(2, minmax(0, 1fr))", "repeat(auto-fit, minmax(140px, 1fr))"]:
    grid = node("root", "grid", [a, b], css={"width": "300px", "grid-template-columns": columns, "column-gap": "10px"})
    assert layout(grid)["b"] == [155, 0, 145, 20]
    assert layout(grid, "--no-grid", "--no-inline")["b"][:2] == [0, 20]
print("Inline run, fixed repeat, auto-fit repeat, and disabled controls passed.")

items = [
    node("first", "block", css={"order": "2", "width": "25px"}),
    node("second", "block", css={"order": "1", "width": "50px"}),
    node("third", "block", css={"order": "2", "width": "75px"}),
]
ordered = node("header", "flex", items, css={"width": "300px"})
positions = layout(ordered)
assert [positions[n][0] for n in ("second", "first", "third")] == [0, 50, 75]
assert layout(ordered, "--no-order")["second"][0] == 25
print("CSS order and equal-order source stability passed.")
