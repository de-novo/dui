from pathlib import Path
import json
from PIL import Image, ImageDraw, ImageChops

for width, height in [(1440,920), (390,844)]:
    tw = 420 if width == 1440 else 230
    th = round(tw*height/width)
    sheet = Image.new("RGB",(3*tw,3*(th+22)),"white")
    draw = ImageDraw.Draw(sheet)
    rows = []
    for row_index, route in enumerate(["shadcn","demo","obora"]):
        folder=Path("app-transfer")/f"{route}-{width}"
        row=json.loads((folder/"result.json").read_text())
        ref=Image.open(folder/"reference.png").convert("RGB")
        for i,mode in enumerate(["reference","prior","final"]):
            im=Image.open(folder/(mode+".png")).convert("RGB")
            assert im.size==ref.size==(width,height)
            if mode!="reference":
                r,g,b=ImageChops.difference(ref, im).split()
                hist=ImageChops.lighter(r,ImageChops.lighter(g,b)).histogram()
                row["results"][mode]["changed"]=sum(hist[21:])
                row["results"][mode]["pixels"]=width*height
            x=i*tw
            y=row_index*(th+22)
            draw.text((x+5,y+4),f"{route} / {mode} / {width}",fill="black")
            sheet.paste(im.resize((tw,th),Image.Resampling.LANCZOS),(x,y+22))
        rows.append(row)
    sheet.save(f"app-transfer-{width}.png")
    Path(f"app-transfer-{width}.json").write_text(json.dumps(rows,indent=2)+"\n")
