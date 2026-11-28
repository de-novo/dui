from pathlib import Path
import json, math
from PIL import Image, ImageChops, ImageDraw
import freetype as ft
from shape import shape

face = ft.Face("Korean.ttf")
rows = []
for viewport in [390, 1440]:
    sheet = Image.new("L", (viewport, 844 if viewport == 390 else 920), 255)
    y = 8
    for i, c in enumerate(json.loads(Path("cases.json").read_text())):
        if c["width"] != viewport or c["text"] not in [
            "한글 글꼴과 화면",
            "서울 2026 Seoul",
        ]:
            continue
        face.set_pixel_sizes(0, c["size"])
        runs = shape(c["text"], c["size"])
        assert len(runs) == len(c["text"])
        ref = Image.open(f"ref-{i}.png").convert("L")
        prefixes = [0] + json.loads(Path(f"ref-{i}.txt").read_text())
        images = []
        for hinted in [True, False]:
            for placement in ["fractional", "ft-advance", "chrome-prefix"]:
                im = Image.new("L", ref.size, 255)
                pen = 0
                for index, (gid, adv, dx, dy) in enumerate(runs):
                    pos = (
                        prefixes[index] if placement == "chrome-prefix" else pen
                    ) + dx
                    start = math.floor(pos)
                    sub = round((pos - start) * 64)
                    face.set_transform(
                        ft.Matrix(65536, 0, 0, 65536), ft.Vector(sub, round(dy * 64))
                    )
                    face.load_glyph(
                        gid,
                        ft.FT_LOAD_RENDER
                        | (ft.FT_LOAD_DEFAULT if hinted else ft.FT_LOAD_NO_HINTING),
                    )
                    g = face.glyph
                    bm = g.bitmap
                    if bm.width and bm.rows:
                        mask = Image.frombytes(
                            "L",
                            (bm.width, bm.rows),
                            bytes(bm.buffer),
                            "raw",
                            "L",
                            bm.pitch,
                        )
                        im.paste(
                            0,
                            (
                                12 + start + g.bitmap_left,
                                54 - g.bitmap_top,
                                12 + start + g.bitmap_left + bm.width,
                                54 - g.bitmap_top + bm.rows,
                            ),
                            mask,
                        )
                    pen += g.advance.x / 64 if placement == "ft-advance" else adv
                union = ImageChops.darker(im, ref).point(
                    lambda v: 255 if v < 235 else 0
                )
                diff = ImageChops.difference(im, ref).point(
                    lambda v: 255 if v > 20 else 0
                )
                rows.append(
                    dict(
                        **c,
                        hinted=hinted,
                        placement=placement,
                        bad=ImageChops.multiply(union, diff).histogram()[255],
                        ink=union.histogram()[255],
                    )
                )
                if (
                    hinted
                    and placement == "fractional"
                    or not hinted
                    and placement == "chrome-prefix"
                ):
                    images.append((f"hint={hinted}, {placement}", im))
        if c["size"] == 24:
            for label, img in [("Chrome", ref)] + images:
                ImageDraw.Draw(sheet).text((12, y), label, fill=0)
                sheet.paste(img.crop((0, 18, viewport, 65)), (0, y + 18))
                y += 74
    sheet.save(f"pixels-{viewport}.png")
Path("pixels.json").write_text(json.dumps(rows))
