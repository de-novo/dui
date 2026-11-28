import json
import sys
from pathlib import Path
from PIL import Image, ImageChops, ImageDraw

directory = Path(sys.argv[1])
scores = []
for width in (390, 1440):
    panels = [Image.open(directory / f'{name}-{width}.png').convert('RGB') for name in ('reference', 'card', 'source')]
    sheet = Image.new('RGB', (width * 3, panels[0].height + 34), 'white')
    for i, (label, panel) in enumerate(zip(('Chrome reference', 'Production v1 card', 'v1 + compiled CSS + semantic elements'), panels)):
        sheet.paste(panel, (i * width, 34))
        ImageDraw.Draw(sheet).text((i * width + 8, 8), label, fill='black')
        if i:
            bands = ImageChops.difference(panels[0], panel).split()
            histogram = ImageChops.lighter(ImageChops.lighter(*bands[:2]), bands[2]).histogram()
            scores.append(dict(width=width, candidate=label, different=sum(histogram[21:]), total=sum(histogram)))
    static = Image.open(directory / f'static-{width}.png').convert('RGB')
    bands = ImageChops.difference(static, panels[2]).split()
    histogram = ImageChops.lighter(ImageChops.lighter(*bands[:2]), bands[2]).histogram()
    scores.append(dict(width=width, candidate='source vs unhydrated static control', different=sum(histogram[21:]), total=sum(histogram)))
    sheet.save(directory / f'compare-{width}.png')
(directory / 'scores.json').write_text(json.dumps(scores, indent=2)+'\n')
