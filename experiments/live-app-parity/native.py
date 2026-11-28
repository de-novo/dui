"""Score the foreground stack in an official surface and a captured Mac GPUI window."""

from pathlib import Path
from PIL import Image, ImageDraw, ImageChops
import sys, json, statistics, math, zipfile

stage = Path(sys.argv[1])
out = Path("evidence")
rows = []


def white(path):
    fg = Image.open(path).convert("RGBA")
    bg = Image.new("RGBA", fg.size, "white")
    bg.alpha_composite(fg)
    return bg.convert("RGB")


def minimum(im):
    r, g, b = im.split()
    return ImageChops.darker(r, ImageChops.darker(g, b))


with zipfile.ZipFile(out / "native-full.zip", "w", zipfile.ZIP_DEFLATED) as archive:
    for w, h in [(390, 844), (1440, 920)]:
        sheet = Image.new("RGB", (640, 460), "#eef2f5")
        draw = ImageDraw.Draw(sheet)
        for i, p in enumerate(["ios", "android"]):
            d = stage / f"{p}-Stack-{w}-cosmic"
            source = stage / (
                f"ios-stack-{w}.png" if p == "ios" else f"android-{w}.png"
            )
            ref, app = white(source), white(d / "baseline.png")
            assert ref.size == app.size == (w, h)
            for j, (label, im) in enumerate([("Reference", ref), ("GPUI", app)]):
                y = i * 230
                draw.text(
                    (10 + 320 * j, y + 8), f"{p}  /  {w}  /  {label}", fill="black"
                )
                sheet.paste(
                    im.crop((w // 2 - 150, h // 2 - 98, w // 2 + 150, h // 2 + 98)),
                    (8 + 320 * j, y + 30),
                )
            rect = (32, 32, w - 32, h - 32)
            a, b = [
                minimum(im).crop(rect).point(lambda v: 255 if v < 235 else 0)
                for im in (ref, app)
            ]
            assert a.getbbox() and b.getbbox()
            r, g, blue = ImageChops.difference(ref, app).split()
            diff = ImageChops.lighter(r, ImageChops.lighter(g, blue)).point(
                lambda v: 255 if v > 20 else 0
            )
            union = ImageChops.lighter(a, b)
            bad = ImageChops.multiply(union, diff.crop(rect))
            t = json.loads((d / "result.json").read_text())
            valid = sorted(x for x in t if x is not None)
            rows.append(
                dict(
                    platform=p,
                    width=w,
                    fullChanged=diff.histogram()[255],
                    pixels=w * h,
                    inkChanged=bad.histogram()[255],
                    inkUnion=union.histogram()[255],
                    boundsError=max(
                        abs(x - y) for x, y in zip(a.getbbox(), b.getbbox())
                    ),
                    saveToObservedMs=t,
                    median=statistics.median(valid),
                    p95=valid[math.ceil(0.95 * len(valid)) - 1],
                )
            )
            archive.write(source, f"{p}-{w}-reference.png")
            archive.write(d / "baseline.png", f"{p}-{w}-gpui.png")
        sheet.save(out / f"native-{w}.png")
(out / "native.json").write_text(json.dumps(rows, indent=2))
