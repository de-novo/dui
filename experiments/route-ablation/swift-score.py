from pathlib import Path
import json, sys
from PIL import Image, ImageDraw, ImageChops

stage, previous = map(Path, sys.argv[1:])


def surface(path):
    im = Image.open(path).convert("RGBA")
    bg = Image.new("RGBA", im.size, "white")
    bg.alpha_composite(im)
    return bg.convert("L")


def bands(im):
    mask = im.point(lambda v: 255 if v < 235 else 0)
    runs = []
    start = None
    for y in range(mask.height + 1):
        ink = y < mask.height and mask.crop((0, y, mask.width, y + 1)).getbbox()
        if ink and start is None:
            start = y
        if not ink and start is not None:
            b = mask.crop((0, start, mask.width, y)).getbbox()
            runs.append([b[0], start, b[2], y])
            start = None
    return runs


for w, h in [(390, 844), (1440, 920)]:
    roi = (w // 2 - 144, h // 2 - 90, w // 2 + 144, h // 2 + 90)
    base = previous / f"ios-stack-{w}.png"
    inputs = {
        "SwiftUI": base,
        "GPUI default": previous / f"ios-Stack-{w}-cosmic/baseline.png",
    }
    for m in ["system", "custom", "tight"]:
        inputs["SwiftUI " + m] = stage / f"ios-{m}-{w}.png"
    for m in [17, 20, 21, 22, 28]:
        inputs["GPUI opsz " + str(m)] = (
            stage / f"optical-{m}/ios-Stack-{w}-cosmic/baseline.png"
        )
    frames = {k: surface(p).crop(roi) for k, p in inputs.items()}
    ref = frames["SwiftUI"]
    rows = {}
    sheet = Image.new("RGB", (3 * 300, 210), "#eef1f4")
    draw = ImageDraw.Draw(sheet)
    for k, im in frames.items():
        b = bands(im)
        ink = ImageChops.darker(im, ref).point(lambda x: 255 if x < 235 else 0)
        bad = ImageChops.difference(im, ref).point(lambda x: 255 if x > 20 else 0)
        rows[k] = dict(
            bands=b,
            inkError=ImageChops.multiply(ink, bad).histogram()[255]
            / ink.histogram()[255],
        )
    for j, k in enumerate(["SwiftUI", "GPUI default", "GPUI opsz 21"]):
        draw.text((j * 300 + 6, 6), k, fill="black")
        sheet.paste(frames[k], (j * 300 + 6, 25))
    sheet.save(f"evidence/swift-{w}.png")
    Path(f"evidence/swift-{w}.json").write_text(json.dumps(rows))
