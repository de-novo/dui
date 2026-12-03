#!/usr/bin/env python3
"""Compare web-renderer and iOS-renderer node bounds for the PR 687 evidence fixtures."""
import json, pathlib, sys
ROOT = pathlib.Path(__file__).resolve().parent
TOLERANCE = 2.0
FIXTURES = ["svg-geometry", "fill-layers", "placeholders", "placeholders-dark", "unresolved-marker", "long-text-wrap"]
PLACEHOLDER_IDS = ["placeholder-subject", "placeholder-fallback"]

def rows_by_id(path):
    return {row["id"]: row for row in json.loads(path.read_text())}

def compare_box(web, ios):
    deltas = {key: abs(float(web[key]) - float(ios[key])) for key in ("x", "y", "width", "height")}
    return max(deltas.values()), deltas

def compare_fixture(name):
    base = name.removesuffix("-dark")
    web = rows_by_id(ROOT / "web" / f"{name}.boxes.json")
    ios = rows_by_id(ROOT / "ios" / f"{name}.frames.json")
    rows = []
    ids = sorted(set(web))
    for node_id in ids:
        if node_id in web and node_id in ios:
            maximum, deltas = compare_box(web[node_id], ios[node_id])
            rows.append({"id": node_id, "web": {k: web[node_id][k] for k in ("x","y","width","height")}, "ios": {k: ios[node_id][k] for k in ("x","y","width","height")}, "maxDelta": maximum, "deltas": deltas, "pass": maximum <= TOLERANCE})
        else:
            rows.append({"id": node_id, "missing": "ios", "pass": False})
    if base == "placeholders":
        placeholder_file = ROOT / "web" / f"{name}.placeholders.json"
        if placeholder_file.exists():
            for index, web_row in enumerate(json.loads(placeholder_file.read_text())):
                node_id = PLACEHOLDER_IDS[index] if index < len(PLACEHOLDER_IDS) else f"placeholder-{index}"
                ios_row = ios.get(node_id)
                if ios_row:
                    maximum, deltas = compare_box(web_row, ios_row)
                    rows.append({"id": node_id, "web": {k: web_row[k] for k in ("x","y","width","height")}, "ios": {k: ios_row[k] for k in ("x","y","width","height")}, "maxDelta": maximum, "deltas": deltas, "pass": maximum <= TOLERANCE})
                else:
                    rows.append({"id": node_id, "missing": "ios", "pass": False})
    return {"fixture": name, "pass": all(row["pass"] for row in rows), "rows": rows}

results = [compare_fixture(name) for name in FIXTURES]
summary = {
    "viewport": {"width": 390, "height": 844},
    "tolerancePx": TOLERANCE,
    "fixtures": results,
    "pass": all(result["pass"] for result in results),
}
(ROOT / "bounds-comparison.json").write_text(json.dumps(summary, indent=2) + "\n")
lines = [
    "| fixture | compared nodes | max delta px | result |",
    "|---|---:|---:|---|",
]
for result in results:
    maximum = max((row.get("maxDelta", 999) for row in result["rows"]), default=999)
    lines.append(f"| `{result['fixture']}` | {len(result['rows'])} | {maximum:.2f} | {'PASS' if result['pass'] else 'FAIL'} |")
lines += [
    "",
    "Notes: web bounds are `getBoundingClientRect()` output from dui's render-web adapter; iOS bounds are the adapter's `frames.json` export. Placeholder boxes are extracted from `.dui-placeholder` in the web page because placeholder nodes intentionally do not carry `data-dui-node` in render-web. SVG child bounds therefore compare like-for-like vector geometry boxes. Fill-layer ordering, gradient/image painting, light/dark placeholder palettes, and the unresolved marker are shown in the paired PNG captures; the marker itself is outside the node box and does not change measured geometry.",
]
(ROOT / "bounds-table.md").write_text("\n".join(lines) + "\n")
print("\n".join(lines))
sys.exit(0 if summary["pass"] else 1)
