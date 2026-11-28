import json
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

source, evidence = map(Path, sys.argv[1:])
modes = ["system", "ui-default", "point-size", "21", "28"]
rows = []
for width, height in [(390, 844), (1440, 920)]:
    top = (height - 8 * 48) // 2
    left = (width - 370) // 2
    sheet = Image.new("RGB", (370 * len(modes), 410), "white")
    draw = ImageDraw.Draw(sheet)
    for col, mode in enumerate(modes):
        im = Image.open(source / f"{mode}-{width}.png").convert("L")
        crop = im.crop((left, top, left + 370, top + 384))
        if mode == "system":
            ref = crop
        draw.text((370 * col + 6, 5), f"SwiftUI {mode} / {width} px", fill="black")
        sheet.paste(crop, (370 * col, 26))
        for index in range(8):
            bounds = (0, index * 48, 370, (index + 1) * 48)
            actual, expected = crop.crop(bounds), ref.crop(bounds)
            a, b = [x.point(lambda v: 255 if v < 235 else 0) for x in (actual, expected)]
            union = ImageChops.lighter(a, b)
            diff = ImageChops.difference(actual, expected).point(lambda v: 255 if v > 20 else 0)
            rows.append(dict(width=width, mode=mode, size=[13, 16, 20, 28][index // 2],
                             sample=index % 2, edge=a.getbbox()[2] - b.getbbox()[2],
                             badInk=ImageChops.multiply(union, diff).histogram()[255],
                             unionInk=union.histogram()[255]))
    sheet.save(evidence / f"swift-{width}.png")
(evidence / "scores.json").write_text(json.dumps(rows, indent=2) + "\n")
