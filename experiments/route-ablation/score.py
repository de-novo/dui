from pathlib import Path
from PIL import Image, ImageDraw, ImageChops
import json, sys

kind = sys.argv[1]
for w in (390, 1440):
    out = {}
    panels = []
    for app in ["home"] if kind == "home" else ["shadcn", "obora"]:
        base = f"{app}-{w}"
        data = json.loads(Path(base + ".json").read_text())
        ref = Image.open(base + "-reference.png").convert("RGB")
        total = ref.width * ref.height
        results = {}
        for p in Path(".").glob(base + "-*.png"):
            m = p.stem[len(base) + 1 :]
            im = Image.open(p).convert("RGB")
            r, g, b = ImageChops.difference(ref, im).split()
            hist = ImageChops.lighter(r, ImageChops.lighter(g, b)).histogram()
            results[m] = sum(hist[21:])
        out[app] = {"pixels": total, "changed": results, "observations": data}
        modes = (
            [
                "reference",
                "taffy",
                "assets-clip",
                "flow-grid",
                "flow-inline",
                "flow-intact",
            ]
            if kind == "home"
            else ["reference", "guard", "keepBoth"]
        )
        for m in modes:
            panels.append(
                (app + " / " + m, Image.open(base + "-" + m + ".png").convert("RGB"))
            )
    thumb = min(w, 510)
    h = round(thumb * ref.height / w)
    sheet = Image.new("RGB", (thumb * 3, (h + 30) * 2), "#edf1f3")
    draw = ImageDraw.Draw(sheet)
    for i, (label, im) in enumerate(panels):
        x = (i % 3) * thumb
        y = (i // 3) * (h + 30)
        draw.text((x + 6, y + 6), label, fill="black")
        sheet.paste(im.resize((thumb, h), Image.Resampling.LANCZOS), (x, y + 30))
    sheet.save(f"{kind}-plate-{w}.png")
    Path(f"{kind}-result-{w}.json").write_text(json.dumps(out))
