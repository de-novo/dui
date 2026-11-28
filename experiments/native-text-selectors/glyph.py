import hashlib, json, shutil, subprocess
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont, ImageChops, features
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

assert features.check("raqm")
font = TTFont("kr.ttf")
instantiateVariableFont(font, {"wght": 400}, inplace=True)
font.save("Korean.ttf")
shutil.copyfile("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "Bidi.ttf")
samples = [
    ("Korean", "한글 글꼴과 화면", "ltr"),
    ("Korean", "서울 2026 Seoul", "ltr"),
    ("Bidi", "العربية 123 ABC", "rtl"),
    ("Bidi", "ABC אבג 123", "ltr"),
    ("Bidi", "ABC אבג 123", "rtl"),
]
cases = [
    dict(width=w, size=s, family=f, text=t, dir=d)
    for w in (390, 1440)
    for s in (17, 24)
    for f, t, d in samples
]
Path("cases.json").write_text(json.dumps(cases))
for family, text, _ in samples:
    cmap = TTFont(family + ".ttf").getBestCmap()
    assert all(ord(c) in cmap for c in text)
subprocess.run(["node", "oracle.mjs"], check=True)
rows = []
for w in [390, 1440]:
    sheet = Image.new("RGB", (w, 844 if w == 390 else 920), "white")
    painter = ImageDraw.Draw(sheet)
    y = 8
    for i, c in enumerate(cases):
        if c["width"] != w:
            continue
        ref = Image.open(f"ref-{i}.png").convert("L")
        advance = float(Path(f"ref-{i}.txt").read_text())
        for scale in [1, 4]:
            font = ImageFont.truetype(
                c["family"] + ".ttf",
                c["size"] * scale,
                layout_engine=ImageFont.Layout.RAQM,
            )
            candidate = Image.new("L", (w * scale, 80 * scale), 255)
            draw = ImageDraw.Draw(candidate)
            draw.text(
                (12 * scale, 54 * scale),
                c["text"],
                font=font,
                direction=c["dir"],
                anchor="ls",
                fill=0,
            )
            candidate = candidate.resize(ref.size, Image.Resampling.LANCZOS)
            ink = ImageChops.darker(ref, candidate).point(
                lambda x: 255 if x < 235 else 0
            )
            diff = ImageChops.difference(ref, candidate).point(
                lambda x: 255 if x > 20 else 0
            )
            bad = ImageChops.multiply(ink, diff).histogram()[255]
            total = ink.histogram()[255]
            assert total > 0 and ref.getextrema()[0] < 235
            rows.append(
                dict(
                    **c,
                    scale=scale,
                    chromeAdvance=advance,
                    previewAdvance=font.getlength(c["text"], direction=c["dir"])
                    / scale,
                    badInk=bad,
                    unionInk=total,
                )
            )
            if c["size"] == 24 and scale == 1:
                painter.text(
                    (8, y),
                    c["family"]
                    + " / "
                    + c["dir"]
                    + "    Chrome (top), FreeType + RAQM (bottom)",
                    fill="black",
                )
                y += 18
                for im in (ref, candidate):
                    sheet.paste(im.crop((0, 22, w, 64)), (0, y))
                    y += 43
                y += 16
    sheet.save(f"glyph-{w}.png")
Path("glyph.json").write_text(
    json.dumps(
        {
            "fontSHA256": {
                p: hashlib.sha256(Path(p).read_bytes()).hexdigest()
                for p in ["kr.ttf", "Korean.ttf", "Bidi.ttf"]
            },
            "rows": rows,
        }
    )
)
