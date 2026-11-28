"""Pair reference and projection captures from independent Chrome launches."""
from pathlib import Path
import argparse
import json
from PIL import Image, ImageChops, ImageDraw

parser = argparse.ArgumentParser()
parser.add_argument("output", type=Path)
parser.add_argument("runs", nargs="+", type=Path)
parser.add_argument("--baseline", default="prior.png")
parser.add_argument("--candidate", default="final.png")
args = parser.parse_args()
args.output.mkdir(exist_ok=True, parents=True)
rows = []
for path in args.runs:
    ref, prior, final = (Image.open(path / name).convert("RGB")
                         for name in ["reference.png", args.baseline, args.candidate])
    width, height = ref.size
    assert prior.size == final.size == ref.size
    def changed(image):
        r, g, b = ImageChops.difference(ref, image).split()
        return sum(ImageChops.lighter(r, ImageChops.lighter(g, b)).histogram()[21:])
    pixels = width * height
    rows.append({"run": path.name or "first", "pixels": pixels, "prior": changed(prior),
                 "final": changed(final), "pass": 100 * changed(final) < pixels})
    if len(rows) == 1:
        tw = min(600, width)
        th = round(height * tw / width)
        sheet = Image.new("RGB", (3*tw, th+22), "white")
        draw = ImageDraw.Draw(sheet)
        for col, (label, image) in enumerate(zip(("Chrome", "Prior", "Final"), (ref, prior, final))):
            draw.text((col*tw+6, 4), f"{label} / {width} CSS px", fill="black")
            sheet.paste(image.resize((tw, th), Image.Resampling.LANCZOS), (tw*col, 22))
        sheet.save(args.output / f"checked-{width}.png")
(args.output / f"checked-{width}.json").write_text(json.dumps(rows, indent=2) + "\n")
