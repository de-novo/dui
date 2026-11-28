from pathlib import Path
from PIL import Image, ImageDraw, ImageChops
import json, zipfile, sys

w = int(sys.argv[1])
data = json.loads(Path(f"web-{w}.json").read_text())
thumb = 390 if w == 390 else 590
height = round(thumb * (844 if w == 390 else 920) / w)
sheet = Image.new("RGB", (thumb * 2, 4 * (height + 30)), "#eef2f5")
with zipfile.ZipFile(f"web-{w}.zip", "w", zipfile.ZIP_DEFLATED) as z:
    for i, row in enumerate(data):
        assert "error" not in row, row
        name = row["name"]

        def load(tag):
            path = f"{name}-{tag}.png"
            z.write(path)
            return Image.open(path).convert("RGB")

        ref, control, app = map(load, ["reference", "style", "preview"])
        for tag, im in [("style", control), ("preview", app)]:
            delta = ImageChops.difference(ref, im)
            r, g, b = delta.split()
            hist = ImageChops.lighter(r, ImageChops.lighter(g, b)).histogram()
            row[tag + "Changed"] = sum(hist[21:])
            row["pixels"] = ref.width * ref.height
        y = i * (height + 30)
        draw = ImageDraw.Draw(sheet)
        for j, (label, im) in enumerate([("Chrome", ref), ("Taffy projection", app)]):
            draw.text(
                (j * thumb + 6, y + 8), f"{name}  /  {label}  /  {w}", fill="black"
            )
            sheet.paste(
                im.resize((thumb, height), Image.Resampling.LANCZOS),
                (j * thumb, y + 30),
            )
sheet.save(f"web-{w}.png")
Path(f"web-{w}.json").write_text(json.dumps(data, indent=2))
