#!/usr/bin/env python3
"""Repeatable strict proof for iOS cells currently claimed as supported.

The proof locks the shared metric: two logical viewport inputs (390x844 and
1440x920), exact rectangle geometry, and RGB channel tolerance 2 on the real
3x iPhone Simulator screenshot. Large PNGs stay in ignored build output; the
small JSON report is committed.
"""
import argparse, hashlib, json, os, shutil, subprocess, sys, time
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
import check, png, test_secondary_alignment

ROOT=check.ROOT
ADAPTER=check.ADAPTER
REPORT=ADAPTER/"proof-report.json"
OUT=ADAPTER/"build/proof-captures"
VIEWPORTS=[{"viewportWidth":390,"viewportHeight":844},{"viewportWidth":1440,"viewportHeight":920}]
PROOFS={
 "style.width=length:px":{
   "rects":[{"rect":[41,111,38,38],"rgb":[255,0,0]}],
   "absent":[{"rect":[80,111,4,38],"rgb":[255,0,0]},{"rect":[41,150,38,4],"rgb":[255,0,0]}]},
 "style.height=length:px":{
   "rects":[{"rect":[41,111,48,38],"rgb":[255,0,0]}],
   "absent":[{"rect":[41,150,48,4],"rgb":[255,0,0]}]},
 "style.background=color":{
   "rects":[{"rect":[41,111,78,58],"rgb":[0,0,255]}],
   "absent":[{"rect":[120,111,4,58],"rgb":[0,0,255]},{"rect":[41,170,78,4],"rgb":[0,0,255]}]},
}
for _cell, _spec in test_secondary_alignment.secondary_alignment_specs().items():
    PROOFS[_cell] = {
        "rects": _spec["rects"],
        "absent": _spec["absent"],
        "sharedLayout": True,
    }

def close(a,b): return all(abs(int(x)-int(y))<=2 for x,y in zip(a,b))
def evaluate_image(path,spec):
    width,height,channels,rows=png.read_png(str(path))
    errors=[]
    for item in spec["rects"]:
        x,y,w,h=item["rect"]; bad=None
        for yy in range(y*3,(y+h)*3):
            for xx in range(x*3,(x+w)*3):
                actual=png.pixel(rows,channels,xx,yy)
                if not close(actual,item["rgb"]): bad=(xx//3,yy//3,actual); break
            if bad: break
        if bad: errors.append(f"geometry/color mismatch in {item['rect']} at {bad[0]},{bad[1]} got {bad[2]} want {item['rgb']}")
    for item in spec["absent"]:
        x,y,w,h=item["rect"]; found=None
        for yy in range(y*3,(y+h)*3):
            for xx in range(x*3,(x+w)*3):
                actual=png.pixel(rows,channels,xx,yy)
                if close(actual,item["rgb"]): found=(xx//3,yy//3,actual); break
            if found: break
        if found: errors.append(f"color outside exact geometry in {item['rect']} at {found[0]},{found[1]}")
    return {"width":width,"height":height,"errors":errors}

def run_cell(docs,udid,cell):
    fixture=ADAPTER/"fixtures"/(cell+".json")
    spec=PROOFS[cell]
    rows=[]
    for view in VIEWPORTS:
        nonce=int(time.time()*1000000)
        control={"cell":cell,"fixture":fixture.name,"nonce":nonce,"environment":view,"unresolvedLabels":False}
        if spec.get("sharedLayout"):
            layout_name=f"{cell}--{view['viewportWidth']}x{view['viewportHeight']}.layout.json".replace("=","--").replace(":","@")
            layout_path=docs/"fixtures"/layout_name
            test_secondary_alignment.compute_layout_tree(fixture, layout_path, view["viewportWidth"], view["viewportHeight"])
            control["layoutTree"]=layout_name
        check.write_atomic(docs/"control.json",json.dumps(control).encode())
        deadline=time.time()+8
        ready=None
        while time.time()<deadline:
            try:
                candidate=json.load(open(docs/"ready.json"))
                if candidate.get("nonce")==nonce: ready=candidate; break
            except Exception: pass
            time.sleep(0.025)
        if not ready: raise RuntimeError(f"{cell}: renderer did not become ready")
        if not ready.get("ok"): raise RuntimeError(f"{cell}: {ready.get('error')}")
        time.sleep(0.5)
        tag=f"{cell}--{view['viewportWidth']}x{view['viewportHeight']}.png".replace("=","--").replace(":","@")
        path=OUT/tag
        subprocess.run(["xcrun","simctl","io",udid,"screenshot",str(path)],check=True,stdout=subprocess.DEVNULL)
        result=evaluate_image(path,spec)
        if spec.get("sharedLayout") and (ready.get("issues") or {}):
            result["errors"].append(f"unexpected diagnostic issues: {ready.get('issues')}")
        rows.append({
          "viewport":f"{view['viewportWidth']}x{view['viewportHeight']}",
          "png":str(path.relative_to(ROOT)),
          "sha256":hashlib.sha256(path.read_bytes()).hexdigest(),
          "width":result["width"],"height":result["height"],
          "result":"pass" if not result["errors"] else "fail",
          "errors":result["errors"],
        })
    return rows

def main():
    ap=argparse.ArgumentParser()
    ap.add_argument("--cell",action="append")
    args=ap.parse_args()
    cells=args.cell or sorted(PROOFS)
    unknown=[c for c in cells if c not in PROOFS]
    if unknown: raise SystemExit("no strict proof definition: "+", ".join(unknown))
    check.compile_app()
    udid,owned,name=check.simulator()
    check.boot(udid)
    # Lock simulator chrome so committed PNG digests are reproducible.
    subprocess.run(["xcrun","simctl","status_bar",udid,"override","--time","09:41","--batteryState","charged","--batteryLevel","100","--wifiBars","3","--cellularBars","4"],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    docs=check.install(udid)
    OUT.mkdir(parents=True,exist_ok=True)
    try:
        report=json.load(open(REPORT)) if REPORT.exists() else {"schemaVersion":1,"metric":{"viewports":["390x844","1440x920"],"rgbTolerance":2,"geometry":"exact interior rectangles with immediate exterior absence probes","captures":"xcrun simctl io screenshot on iPhone 17 Pro iOS Simulator"},"cells":{}}
        for cell in cells:
            rows=run_cell(docs,udid,cell)
            report["cells"][cell]={"result":"pass" if all(r["result"]=="pass" for r in rows) else "fail","command":f"python3 adapters/render-ios/tools/prove.py --cell {cell}","runs":rows}
            print(("PASS" if report["cells"][cell]["result"]=="pass" else "FAIL"),cell)
        REPORT.write_text(json.dumps(report,indent=2)+"\n")
        failed=[c for c in cells if report["cells"][c]["result"]!="pass"]
        print(f"strict proof: {len(cells)-len(failed)} passed, {len(failed)} failed")
        return 1 if failed else 0
    finally:
        subprocess.run(["xcrun","simctl","shutdown",udid],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        if owned: subprocess.run(["xcrun","simctl","delete",udid],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
if __name__=="__main__": raise SystemExit(main())
