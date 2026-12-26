"""Check the archive or a fresh draw-models run against the retained measurements."""
import csv
import hashlib
import json
from pathlib import Path
import sys

from PIL import Image, ImageChops

HERE = Path(__file__).resolve().parent
VIEWS = ("390x844", "1440x920")
SCENES = ("given", "omitted", "changed", "removed")
SIDES = ("before", "dui")


def read(path):
    return json.loads(path.read_bytes())


def rows(file):
    with (HERE / file).open() as stream:
        return list(csv.DictReader(stream, delimiter="\t"))


def rgb(file):
    with Image.open(file) as image:
        return image.convert("RGB")


def error(a, b):
    assert a.size == b.size
    red, green, blue = ImageChops.difference(a, b).split()
    counts = ImageChops.lighter(ImageChops.lighter(red, green), blue).histogram()
    return sum(counts[1:]), sum(counts[3:]), sum(i * n for i, n in enumerate(counts))


def crop(image, frame, scale):
    x, y, w, h = frame
    return image.crop(tuple(int(n * scale) for n in (x, y, x + w, y + h)))


def measured(node):
    lines = []

    def walk(box):
        for fragment in box.get("textLines", []):
            if not fragment["text"].strip():
                continue
            offset = fragment["style"]["font"].get("glyphs", {}).get("inkOffset", 0)
            baseline = round(fragment["baseline"] + box["y"] - node["y"] - offset, 6)
            if baseline not in lines:
                lines.append(baseline)
        for child in box.get("children", []):
            walk(child)

    walk(node)
    assert len(lines) == 3
    return [[node[k] for k in ("x", "y", "width", "height")], lines]


def layout(run, key):
    report = read(run / (key + ".json"))
    assert not report.get("error")
    for kind in ("unrenderable", "unresolved", "open"):
        assert report[kind] == [], (key, kind)
    result = [measured(tile["children"][0]) for tile in report["layoutRoot"]["children"]]
    assert len(result) == 12
    return result


def files():
    for view in VIEWS:
        for scene in SCENES:
            for scale in (1, 2):
                yield view, scene, scale, f"{view}/dui/{scene}-{scale}.png"


def verify_run(folder, side):
    expected = read(HERE / "layout.json")[side]
    for view, scene, _, key in files():
        saved = HERE / view / "native" / (scene + ".json")
        fresh = folder / view / "native" / saved.name
        assert read(fresh)["rows"] == read(saved)["rows"], fresh
        for who in ("dui", "native"):
            name = Path(key).name
            actual = folder / view / who / name
            reference = HERE / view / (side if who == "dui" else who) / name
            assert error(rgb(actual), rgb(reference))[0] == 0, actual
        assert layout(folder, key) == expected[key], key
    print(side, "16 windows and 192 paragraph rectangles with 576 baselines reproduced")


def verify_crop(row, data, layout_rows, images, given, scale):
    frame = data["frame"]
    parts = [crop(im, frame, scale) for im in images]
    effects = [error(part, crop(g, frame, scale))[0] for part, g in zip(parts, given)]
    assert effects == [int(row[k + "Effect"]) for k in ("host", "before", "after")]
    assert bool(effects[0]) == bool(effects[2])
    target = [round(line["baseline"], 6) for line in data["lines"]]
    assert target == json.loads(row["hostBaselines"]) and data["height"] == float(row["hostHeight"])
    totals = []
    for i, prefix in enumerate(("before", "after")):
        rect, lines = layout_rows[i]
        assert lines == json.loads(row[prefix + "Baselines"]) and rect[3] == float(row[prefix + "Height"])
        matches = sum(abs(a - b) < 0.001 for a, b in zip(target, lines))
        assert matches == int(row[prefix + "Matches"])
        _, gt, total = error(parts[0], parts[i + 1])
        assert (gt, total) == (int(row[prefix + "GT2"]), int(row[prefix + "Sum"]))
        same = all(abs(a - b) < 0.001 for a, b in zip(rect, data["rect"]))
        totals.extend([int(same), matches, gt, total])
    return totals


def verify_archive():
    boxes = read(HERE / "layout.json")
    scores = rows("scores.tsv")
    windows = rows("windows.tsv")
    assert len(windows) == 16 and len(scores) == 192
    by_case = {(r["view"], r["scene"], int(r["scale"]), r["case"]): r for r in scores}
    results = []
    for (view, scene, scale, key), window in zip(files(), windows):
        assert (view, scene, scale) == (window["view"], window["scene"], int(window["scale"]))
        d = HERE / view
        source = d / "native" / (scene + ".json")
        paths = [d / who / Path(key).name for who in ("native", *SIDES)]
        for file, label in zip([source, *paths], ("source", "host", "before", "after")):
            assert hashlib.sha256(file.read_bytes()).hexdigest() == window[label + "SHA"], file
        images = [rgb(p) for p in paths]
        assert images[0].size == tuple(int(n) * scale for n in view.split("x"))
        given = [rgb(p.with_name(f"given-{scale}.png")) for p in paths]
        for i, prefix in enumerate(("before", "after")):
            assert error(images[0], images[i + 1]) == tuple(int(window[prefix + k]) for k in ("RGB", "GT2", "Sum"))
        host = read(source)
        for i, (name, data) in enumerate(host["rows"].items()):
            facts = host["tree"]["children"][i]["children"][0]["facts"]
            active = any(f["path"] == "widgets.Text.strutStyle" for f in facts)
            layouts = [boxes[side][key][i] for side in SIDES]
            score = by_case[view, scene, scale, name]
            results.append((scene, active, verify_crop(score, data, layouts, images, given, scale)))
    for title, group in (("given", [r for s, _, r in results if s == "given"]),
                         ("active", [r for _, a, r in results if a]),
                         ("all", [r for _, _, r in results])):
        print(title, len(group), "before and after (rectangles, baselines, GT2, sum)", *map(sum, zip(*group)))
    assert len(results) == 192 and sum(a for _, a, _ in results) == 108
    print("improved crops", sum(r[6] < r[2] and r[7] < r[3] for _, _, r in results))
    print("unchanged scores", sum(r[6:] == r[2:4] for _, _, r in results))


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("run with Python assertions enabled")
    if len(sys.argv) == 1:
        verify_archive()
    else:
        verify_run(Path(sys.argv[1]), sys.argv[2])
