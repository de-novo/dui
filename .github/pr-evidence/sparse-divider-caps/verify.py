"""Verify exact coordinates and all controls from the two Chrome/GPUI comparisons."""
import csv
import hashlib
import json
import struct
import subprocess
import sys
from pathlib import Path

SIZES = ("390x844", "1440x920")
CONTROLS = ("literal", "omitted", "contrast", "rtl", "junction", "touch", "hidden",
            "zero", "continuation", "span", "separated", "alternate")
SIDES = ("chrome", "dui")


def read_images(paths, size):
    width, height = map(int, size.split("x"))
    data = [path.read_bytes() for path in paths]
    for png in data:
        assert struct.unpack(">II", png[16:24]) == (width, height)
    pixels = subprocess.check_output([
        "ffmpeg", "-loglevel", "error", "-threads", "1", "-f", "image2pipe",
        "-c:v", "png", "-i", "-", "-f", "rawvideo", "-pix_fmt", "rgba", "-threads", "1", "-"
    ], input=b"".join(data))
    length = 4 * width * height
    assert len(pixels) == length * len(paths)
    return [pixels[i:i + length] for i in range(0, len(pixels), length)]


def compare(left, right):
    assert len(left) == len(right)
    if left == right:
        return (0,) * 5
    rgb = alpha = over = alpha_over = peak = 0
    for a, b in zip(memoryview(left).cast("I"), memoryview(right).cast("I")):
        if a == b:
            continue
        d = max(abs(((a >> shift) & 255) - ((b >> shift) & 255)) for shift in (0, 8, 16))
        opacity = abs((a >> 24) - (b >> 24))
        rgb += d > 0
        over += d > 2
        alpha += opacity > 0
        alpha_over += opacity > 2
        peak = max(peak, d, opacity)
    return rgb, over, alpha, alpha_over, peak


def capture(root, size, prop, case):
    group = "cells" if case == "percent" else "controls"
    name = f"style.{prop}--length@percent" if case == "percent" else f"{prop}-{case}"
    directory = root / size / group
    paths = [directory / side / f"{name}.json.png" for side in SIDES]
    chrome, gpui = [json.loads(Path(str(p) + ".json").read_bytes()) for p in paths]
    assert chrome == [], (paths[0], chrome)
    assert "error" not in gpui and all(gpui[k] == [] for k in ("unresolved", "unrenderable", "open")), (paths[1], gpui)
    images = read_images(paths, size)
    digests = [hashlib.sha256(p.read_bytes()).hexdigest() for p in paths]
    results = json.loads((directory / "comparison.json").read_text())
    row, = [r for r in results if r["name"] == name + ".json"]
    assert not row["reported"] and "undrawn" not in row and row["pixels"] >= 0
    return images, digests, row


def check(root, before, writer):
    failures = []
    for size in SIZES:
        for axis in ("column", "row"):
            for end in ("Start", "End"):
                prop = axis + "DividerInsetCap" + end
                expected = 24 if axis == "column" else 36
                for case in ("percent", *CONTROLS):
                    images, digests, score = capture(root, size, prop, case)
                    if case == "percent":
                        original = images
                    if case == "literal":
                        assert images[0] == original[0]
                        if not before:
                            assert images[1] == original[1]
                    delta = compare(*images)
                    effects = [compare(x, y)[0] for x, y in zip(original, images)]
                    writer.writerow([size, prop, case, score["pixels"], *delta, *effects, *digests])
                    if delta[-1] or not score["equal"]:
                        failures.append((size, prop, case, delta))
                    if case in ("literal", "omitted", "contrast", "junction"):
                        assert effects[0] == (0 if case == "literal" else expected), (prop, case, effects)
                        if not before:
                            assert effects[1] == effects[0], (size, prop, case, effects)
                    if case in ("percent", "omitted", "literal", "rtl", "alternate", "contrast"):
                        color = bytes.fromhex("0000aaff" if axis == "column" else "cc0000ff")
                        full = 4 * (20 if axis == "column" else 30)
                        removed = {"omitted": 0, "contrast": 2 * expected, "alternate": 12}.get(case, expected)
                        assert images[0].count(color) == full - removed, (prop, case, size)
                print(size, prop, "complete", flush=True)
    print(len(failures), "different pictures")
    for failure in failures:
        print(*failure)
    if not before:
        assert not failures


if __name__ == "__main__":
    assert sys.byteorder == "little" and __debug__
    with Path(sys.argv[2]).open("w") as f:
        output = csv.writer(f, delimiter="\t", lineterminator="\n")
        output.writerow(["viewport", "property", "case", "comparatorPixels", "RGB", "RGBOver2",
                         "alpha", "alphaOver2", "maxRGBA", "chromeVsPercent", "gpuiVsPercent",
                         "chromeSHA256", "gpuiSHA256"])
        check(Path(sys.argv[1]), "--before" in sys.argv, output)
