"""Collect paired raw rows from independent disposable viewer runs."""
import json, math, statistics, sys
from pathlib import Path
from PIL import Image, ImageDraw

root, dest = map(Path, sys.argv[1:])
dest.mkdir(exist_ok=True)
sources = {"dui-site":{1440:"dui-site",390:"dui-site"},"shadcn-admin":{1440:"shadcn-admin",390:"shadcn-mobile"}}
summary=[]
for name, by_width in sources.items():
    raw=None
    for w, subdir in by_width.items():
        run=json.loads((root/subdir/"result.json").read_text())
        if raw is None: raw={**run, "rows":[]}
        assert raw["modelSha256"]==run["modelSha256"]
        row=next(r for r in run["rows"] if r["width"]==w)
        raw["rows"].append(row)
        rows=row["samples"]
        paired=[r for r in rows if r["paired"]]
        for r in paired:
            r["codecMs"]=r["encodeMs"]+r["parseMs"]
            r["codecPercent"]=100*r["codecMs"]/r["totalMs"]
        params=["totalMs","watchScanMs","extractMs","diffMs","projectionMs","publishMs","encodeMs","parseMs","parseToDomMs","domToSecondRafMs","wireBytes","codecMs","codecPercent"]
        def quant(vals):
            vals=sorted(vals)
            return {"median":statistics.median(vals),"p95":vals[math.ceil(len(vals)*.95)-1],"max":max(vals)}
        stats={key:quant([r[key] for r in paired]) for key in params}
        summary.append({"app":name,"width":w,"all":len(rows),"paired":len(paired),"firstMs":rows[0]["totalMs"],"stats":stats})
    (dest/(name+".json")).write_text(json.dumps(raw,indent=2)+"\n")
for w in [1440,390]:
    dst=500 if w==1440 else 300
    height=round(dst*(920 if w==1440 else 844)/w)
    im=Image.new("RGB",(len(sources)*dst,height+24),"white")
    draw=ImageDraw.Draw(im)
    for i,(name,by_width) in enumerate(sources.items()):
        shot=Image.open(root/by_width[w]/f"visible-{w}.png").convert("RGB")
        assert shot.width==w
        draw.text((i*dst+6,5),f'{name} / mounted marker {w}px', fill='black')
        im.paste(shot.resize((dst,height),Image.Resampling.LANCZOS),(i*dst,24))
    im.save(dest/f"mounted-{w}.png")
(dest/"summary.json").write_text(json.dumps(summary,indent=2)+"\n")
