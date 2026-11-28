from pathlib import Path
import json
from PIL import Image, ImageChops, ImageDraw

data = json.loads(Path('geometry.json').read_text())
width, height = data['width'], data['height']
reference = Image.open('reference.png').convert('RGB')
modes = list(data['results'])
for mode in modes:
    image = Image.open(mode + '.png').convert('RGB')
    assert image.size == reference.size == (width, height)
    r, g, b = ImageChops.difference(reference, image).split()
    histogram = ImageChops.lighter(r, ImageChops.lighter(g, b)).histogram()
    data['results'][mode]['changed'] = sum(histogram[21:])
    data['results'][mode]['pixels'] = width * height
cols = ['reference', 'stock', 'fixed']
tw = min(width, 600)
th = round(tw * height / width)
sheet = Image.new('RGB', (tw * len(cols), th + 25), 'white')
for i, label in enumerate(cols):
    ImageDraw.Draw(sheet).text((i * tw + 5, 6), f'{label}  /  {width} CSS px', fill='black')
    sheet.paste(Image.open(label+'.png').resize((tw, th), Image.Resampling.LANCZOS),(tw*i,25))
sheet.save(f'home-{width}.png')
Path(f'home-{width}.json').write_text(json.dumps(data, indent=2)+'\n')
