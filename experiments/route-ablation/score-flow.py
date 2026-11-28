from pathlib import Path
from PIL import Image, ImageChops, ImageDraw
import json

for w in [390, 1440]:
    ref, img = [
        Image.open(f"flow-{name}-{w}.png").convert("RGB") for name in ["ref", "out"]
    ]
    a, b, c = ImageChops.difference(ref, img).split()
    changed = sum(ImageChops.lighter(a, ImageChops.lighter(b, c)).histogram()[21:])
    data = json.loads(Path(f"flow-{w}.json").read_text())
    data.update(changed=changed, pixels=ref.width * ref.height)
    Path(f"flow-result-{w}.json").write_text(json.dumps(data))
    tw = min(540, w)
    h = round(tw * ref.height / w)
    sheet = Image.new("RGB", (2 * tw, h + 30), "#eef1f5")
    d = ImageDraw.Draw(sheet)
    for j, (im, label) in enumerate(
        [(ref, "Chrome reference"), (img, "Reconstructed typed nodes / browser layout")]
    ):
        d.text((j * tw + 4, 8), label, fill="black")
        sheet.paste(im.resize((tw, h), Image.Resampling.LANCZOS), (j * tw, 30))
    sheet.save(f"flow-plate-{w}.png")
