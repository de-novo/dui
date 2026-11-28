"""Summarize serial matched runs and check the complete product state after every edit."""
import argparse
import json
import math
import statistics
from pathlib import Path
from PIL import Image, ImageDraw

parser = argparse.ArgumentParser()
parser.add_argument("artifacts", type=Path)
parser.add_argument("out", type=Path)
args = parser.parse_args()
args.out.mkdir(exist_ok=True, parents=True)
sources = {"full": "full-audit-control", "route": "shard-audit-route",
           "graph": "shard-audit-graph", "view": "shard-audit-view", "deck":"shard-audit-deck"}
summary = []
for app in ("dui-site","astro-paper"):
    variants = {}
    for mode, tail in sources.items():
        data = json.loads((args.artifacts/f"{app}-{tail}"/"result.json").read_text())
        (args.out/f"{app}-{mode}.json").write_text(json.dumps(data,indent=2)+"\n")
        variants[mode] = {r["width"]:r["samples"] for r in data["rows"]}
    for w in (1440,390):
        full = variants["full"][w]
        for mode, runs in variants.items():
            samples = runs[w]
            assert len(samples) == len(full) == 10
            if mode in {"full","route","graph"}:
                assert all(s["paired"] and s["visible"] for s in samples)
            equal=sum(s["i"] == f["i"] and s["modelDigest"] == f["modelDigest"] and
                      s["graphDigest"] == f["graphDigest"] for s,f in zip(samples,full))
            if mode in {"full","route","graph"}:assert equal == len(samples)
            def duration(name):
                vals=sorted(s[name] for s in samples if s.get(name) is not None)
                if not vals:return None
                return {"median":statistics.median(vals),"p95":vals[math.ceil(.95*len(vals))-1]}
            summary.append({"app":app,"width":w,"variant":mode,"totalMs":duration("totalMs"),
                            "extractionMs":duration("extractMs"),"projectionMs":duration("projectionMs"),
                            "parseToDomMs":duration("parseToDomMs"),"domToSecondRafMs":duration("domToSecondRafMs"),
                            "within66":sum(s.get("totalMs") is not None and s["totalMs"]<=66 for s in samples),"total":len(samples),
                            "visible":sum(s["visible"] for s in samples),"publishedModelAndGraphExact":equal,
                            "actualRendererCalls":sorted(set(len(s["renders"]) for s in samples)),
                            "parsedFiles":sorted(set(s["parsedFiles"] for s in samples)),
                            "selectedRoutes":sorted({x for s in samples for x in (s["shard"] or {}).get("routes",[])})})
for w in (1440,390):
    thumb=min(630,w); height=round(thumb*(920 if w==1440 else 844)/w)
    sheet=Image.new("RGB",(2*thumb,2*(height+26)),"white");draw=ImageDraw.Draw(sheet)
    for i,app in enumerate(("astro-paper","dui-site")):
        y=i*(height+26)
        for j,mode in enumerate(("full","graph")):
            cap=Image.open(args.artifacts/f"{app}-{sources[mode]}"/f"visible-{w}.png").convert("RGB")
            assert cap.size==(w,920 if w==1440 else 844)
            draw.text((j*thumb+5,y+6),f"{app} / {mode} / {w} CSS px",fill="black")
            sheet.paste(cap.resize((thumb,height),Image.Resampling.LANCZOS),(j*thumb,y+26))
    sheet.save(args.out/f"mounted-{w}.png")
(args.out/"summary.json").write_text(json.dumps(summary,indent=2)+"\n")
