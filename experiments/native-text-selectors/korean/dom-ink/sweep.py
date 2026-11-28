import sys, json, itertools, math
from pathlib import Path
import freetype as ft, numpy as np
from PIL import Image, ImageDraw
from shape import shape

width = int(sys.argv[1])
original = Image.open("original.png").convert("L")
face = ft.Face("Korean.ttf")
samples = json.loads(Path("rows.json").read_text())
phases = [-0.5, -0.25, 0, 0.25, 0.5]
gammas = [0.5, 0.67, 0.8, 1.0, 1.25, 1.5, 2.0]
groups = {
    "default": [(0, 0, 1.0)],
    "gamma": [(0, 0, g) for g in gammas],
    "phase": [(x, y, 1.0) for x, y in itertools.product(phases, repeat=2)],
    "both": list(itertools.product(phases, phases, gammas)),
}


def raster(row, dx, dy):
    im = Image.new("L", (width, 60), 255)
    face.set_pixel_sizes(0, row["size"])
    pen = row["x"] + dx
    for gid, advance, offset, vertical in shape(row["text"], row["size"]):
        x = pen + offset
        y = row["y"] + dy - vertical
        left = math.floor(x)
        top = math.floor(y)
        face.set_transform(
            ft.Matrix(65536, 0, 0, 65536),
            ft.Vector(round((x - left) * 64), -round((y - top) * 64)),
        )
        face.load_glyph(gid, ft.FT_LOAD_RENDER)
        g = face.glyph
        b = g.bitmap
        if b.width and b.rows:
            m = Image.frombytes(
                "L", (b.width, b.rows), bytes(b.buffer), "raw", "L", b.pitch
            )
            im.paste(0, (left + g.bitmap_left, top - g.bitmap_top), m)
        pen += advance
    return np.asarray(im)


def transfer(img, g):
    return np.rint(255 * (img.astype(float) / 255) ** g).astype("uint8")


def reference(row):
    return np.asarray(original.crop((0, row["top"], width, row["top"] + 60)))


scores = {}
for i, row in enumerate(samples):
    ref = reference(row)
    for x, y in itertools.product(phases, repeat=2):
        img = raster(row, x, y)
        for g in gammas:
            a = transfer(img, g)
            ink = np.minimum(a, ref) < 235
            bad = (abs(a.astype(int) - ref) > 20) & ink
            scores[i, x, y, g] = (int(bad.sum()), int(ink.sum()))


def pooled(ids, p):
    counts = [scores[(i, *p)] for i in ids]
    return sum(n for n, d in counts) / sum(d for n, d in counts)


train = [i for i in range(12) if i % 6 < 2]
test = [i for i in range(12) if i not in train]
rows = {}
for name, opts in groups.items():
    p = min(
        opts, key=lambda p: (pooled(train, p), abs(p[0]) + abs(p[1]) + abs(p[2] - 1))
    )
    rows[name] = dict(
        params=p,
        train=pooled(train, p),
        test=pooled(test, p),
        byCase=[scores[i, *p] for i in range(12)],
    )
sheet = Image.new("L", (width, 844 if width == 390 else 920), 255)
y = 8
for i in [8, 9, 10, 11]:
    row = samples[i]
    for name in ["Chrome DOM", "default", "both"]:
        ImageDraw.Draw(sheet).text((12, y), name, fill=0)
        if name == "Chrome DOM":
            img = reference(row)
        else:
            x, dy, g = rows[name]["params"]
            img = transfer(raster(row, x, dy), g)
        sheet.paste(Image.fromarray(img).crop((0, 7, width, 50)), (0, y + 14))
        y += 62
sheet.save(f"ink-{width}.png")
Path(f"ink-{width}.json").write_text(
    json.dumps(dict(samples=samples, train=train, test=test, results=rows))
)
