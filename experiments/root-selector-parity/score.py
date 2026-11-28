import json
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

width = int(sys.argv[1])
rows = json.loads(Path(f"web-{width}.json").read_text())
assert len(rows) == 8 and all("error" not in row for row in rows), rows
thumb = 240 if width == 390 else 360
height = round(thumb * (844 if width == 390 else 920) / width)
sheet = Image.new("RGB", (5 * thumb, 4 * (height + 22)), "white")
draw = ImageDraw.Draw(sheet)
for index, row in enumerate(rows):
    name, mode = row["name"], row["mode"]
    ref = Image.open(f"{name}-reference.png").convert("RGB")
    def record(image, label, column):
        x, y = column * thumb, index // 2 * (height + 22)
        sheet.paste(image.resize((thumb, height), Image.Resampling.LANCZOS), (x, y + 22))
        draw.text((x + 3, y + 3), f"{name} | {label}", fill="black")
    def changed(image):
        r, g, b = ImageChops.difference(ref, image).split()
        return sum(ImageChops.lighter(r, ImageChops.lighter(g, b)).histogram()[21:])
    record(ref, "Chrome", 0)
    row["pixels"] = ref.width * ref.height
    row["compiledControlChanged"] = changed(Image.open(f"{name}-compiled-control.png").convert("RGB"))
    for i, stage in enumerate(["style", "preview"]):
        image = Image.open(f"{name}-{mode}-{stage}.png").convert("RGB")
        row[stage + "Changed"] = changed(image)
        record(image, f"{stage} {mode}", 1 + 2 * i + int(mode == "fixed"))
sheet.save(f"paired-{width}.png")
Path(f"paired-{width}.json").write_text(json.dumps(rows, indent=2) + "\n")
