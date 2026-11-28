"""Score original RGB pixels; produce contact sheets separately from numerical comparisons."""
import json
import sys
from pathlib import Path
from PIL import Image, ImageChops, ImageDraw

out, reference, *variants = map(Path, sys.argv[1:])
out.mkdir(parents=True, exist_ok=True)
report = []
for width in (390, 1440):
    ref = Image.open(reference / f'reference-{width}.png').convert('RGB')
    thumb = 250 if width == 390 else 380
    height = round(thumb * ref.height / ref.width)
    sheet = Image.new('RGB', ((len(variants) + 1) * thumb, height + 35), 'white')
    for col, source in enumerate([reference, *variants]):
        tag = 'reference' if col == 0 else 'card'
        im = Image.open(source / f'{tag}-{width}.png').convert('RGB')
        assert im.size == ref.size
        sheet.paste(im.resize((thumb, height), Image.Resampling.LANCZOS), (col * thumb, 35))
        draw = ImageDraw.Draw(sheet)
        label = 'Chrome reference' if col == 0 else source.name
        draw.text((col * thumb + 6, 8), f'{label} / {width}', fill='black')
        if col:
            diff = ImageChops.difference(im, ref)
            r, g, b = diff.split()
            channel = ImageChops.lighter(r, ImageChops.lighter(g, b))
            hist = channel.histogram()
            report.append(dict(width=width, variant=source.name, changed=sum(hist[21:]), anyChanged=sum(hist[1:]),
                               maxDelta=channel.getextrema()[1], pixels=ref.width*ref.height,
                               observed=json.loads((source / f'observed-{width}.json').read_text())))
    sheet.save(out / f'comparison-{width}.png')
(out / 'results.json').write_text(json.dumps(report,indent=2)+'\n')
