"""Score paired projections globally and inside reference regions."""
import json
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

geometry = json.loads(Path("geometry.json").read_text())
oracle = json.loads(Path("oracle.json").read_text())
width, height = geometry["width"], geometry["height"]
ref = Image.open("reference.png").convert("RGB")
metrics = geometry["results"]
regions = {"header": "site-header", "hero": "hero", "image": "showcase-frame"}
for mode, row in metrics.items():
    boxes = json.loads(Path(mode + ".json").read_text())
    img = Image.open(mode + ".png").convert("RGB")
    assert img.size == ref.size == (width, height)
    r, g, b = ImageChops.difference(img, ref).split()
    delta = ImageChops.lighter(r, ImageChops.lighter(g, b))
    row["regions"] = {}
    for region in ["viewport", *regions]:
        bounds = (0, 0, width, height)
        if region != "viewport":
            key, entry = next((k, v) for k, v in oracle.items() if regions[region] in v["classes"].split())
            if region == "image":
                key, entry = next((k, v) for k, v in oracle.items() if k.startswith(key + "/") and v["tag"] == "img")
            x, y, w, h = entry["box"]
            bounds = (max(0, round(x)), max(0, round(y)), min(width, round(x+w)), min(height, round(y+h)))
            row.setdefault("boxes", {})[region] = {"chrome": entry["box"], "projection": boxes[key]}
        x0, y0, x1, y1 = bounds
        count = max(0, x1-x0) * max(0, y1-y0)
        changed = sum(delta.crop(bounds).histogram()[21:]) if count else 0
        row["regions"][region] = {"changed": changed, "pixels": count}
cols = ["reference", "prior", "repaired"]
tw = min(width, 600)
th = round(tw * height / width)
sheet = Image.new("RGB", (tw*len(cols), th+24), "white")
for i, name in enumerate(cols):
    ImageDraw.Draw(sheet).text((tw*i+6, 5), f"{name} / {width} CSS px", fill="black")
    sheet.paste(Image.open(name+".png").resize((tw,th), Image.Resampling.LANCZOS),(tw*i,24))
sheet.save(f"follow-{width}.png")
Path(f"follow-{width}.json").write_text(json.dumps(geometry, indent=2)+"\n")
