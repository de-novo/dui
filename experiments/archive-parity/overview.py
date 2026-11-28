"""Assemble the verified cards and their existing reference captures for reporting."""
from pathlib import Path
from PIL import Image, ImageDraw

root = Path(__file__).resolve().parent
for viewport in (390, 1440):
    columns = [
        ('shadcn-admin /403', 'stock v1', root/'admin'/f'comparison-{viewport}.png', 2, 1, 35),
        ('Obora /login', 'v1 + source CSS', root/'obora/evidence'/f'compare-{viewport}.png', 3, 2, 34),
        ('dui.sh /demo', 'packaged control', root/'demo/packaged'/f'comparison-{viewport}.png', 5, 4, 35)
    ]
    w = 165 if viewport == 390 else 245
    h = round(w * (844/390 if viewport == 390 else 920/1440))
    gap = 8
    sheet = Image.new('RGB', ((w*2+gap)*3, h+52), 'white')
    draw = ImageDraw.Draw(sheet)
    for index,(route,variant,file,count,candidate,header) in enumerate(columns):
        image = Image.open(file)
        assert image.width % count == 0
        cell = image.width // count
        left = index*(2*w+gap)
        draw.text((left+4,3), route, fill='black')
        for column,label,k in [(0,'Chrome',0),(1,variant,candidate)]:
            x=left+column*w
            draw.text((x+4,24),label,fill='black')
            tile=image.crop((k*cell,header,(k+1)*cell,image.height))
            sheet.paste(tile.resize((w,h),Image.Resampling.LANCZOS),(x,52))
    sheet.save(root/f'overview-{viewport}.png')
