#!/usr/bin/env python3
import argparse,json,sys,traceback
from pathlib import Path
sys.path.insert(0,str(Path(__file__).parent))
import gtk_renderer
try:
    from PIL import Image
except Exception:
    Image=None
import io

def check_pixels(png,spec):
    im=Image.open(io.BytesIO(png)).convert("RGB")
    if im.size!=(spec["width"],spec["height"]): return [{"error":f"capture size {im.size[0]}x{im.size[1]}, expected {spec['width']}x{spec['height']}"}]
    failures=[]
    for s in spec.get("samples",[]):
        x,y=int(s["x"]),int(s["y"])
        if x<0 or y<0 or x>=im.width or y>=im.height:
            failures.append({"x":x,"y":y,"error":"sample outside capture"}); continue
        got=im.getpixel((x,y)); exp=s["rgb"].lstrip("#"); expected=tuple(int(exp[i:i+2],16) for i in (0,2,4))
        tol=s.get("tolerance",2); diff=max(abs(a-b) for a,b in zip(got,expected))
        if diff>tol: failures.append({"x":x,"y":y,"expected":s["rgb"],"got":"#%02x%02x%02x"%got,"diff":diff})
    for region in spec.get("present",[]):
        x0,y0,w,h=[int(round(region[k])) for k in ("x","y","width","height")]
        exp=region["rgb"].lstrip("#"); expected=tuple(int(exp[i:i+2],16) for i in (0,2,4)); tol=region.get("tolerance",2)
        found=False
        for yy in range(max(0,y0),min(im.height,y0+h)):
            for xx in range(max(0,x0),min(im.width,x0+w)):
                got=im.getpixel((xx,yy))
                if max(abs(a-b) for a,b in zip(got,expected))<=tol: found=True; break
            if found: break
        if not found: failures.append({"region":[x0,y0,w,h],"expected":region["rgb"],"error":"color not present"})
    return failures

def run_files(files,outdir=None,limit=None):
    gtk_renderer.init_gtk()
    results=[]
    for path in files:
        try:
            model=json.loads(Path(path).read_text())
            sidecar=Path(path).with_name(Path(path).stem+".assert.json")
            meta=json.loads(sidecar.read_text()) if sidecar.exists() else {}
            fixture={"cell":meta.get("cell",Path(path).stem),"model":model,"assertions":meta.get("assertions",{})}
            viewfail={}; renders=0
            for vp,spec in fixture.get("assertions",{}).items():
                png=gtk_renderer.render_png_bytes(fixture["model"],spec["width"],spec["height"],spec.get("inputs",{}))
                renders+=1
                failures=check_pixels(png,spec)
                if failures: viewfail[vp]=failures[:30]
                if outdir:
                    od=Path(outdir); od.mkdir(parents=True,exist_ok=True)
                    (od/f"{fixture['cell'].replace('=','__').replace(':','-')}@{vp}.png").write_bytes(png)
            ok=not viewfail
            results.append({"cell":fixture.get("cell",Path(path).stem),"ok":ok,"renders":renders,"failures":viewfail})
        except Exception as e:
            results.append({"cell":Path(path).stem,"ok":False,"error":str(e),"trace":traceback.format_exc()[-3000:]})
    passed=sum(1 for r in results if r.get("ok"))
    print(json.dumps({"ok":passed==len(results),"passed":passed,"total":len(results),"results":results},indent=2))
    return 0 if passed==len(results) else 1

def main():
    ap=argparse.ArgumentParser(); ap.add_argument("files",nargs="+"); ap.add_argument("--outdir")
    a=ap.parse_args(); return run_files(a.files,a.outdir)
if __name__=="__main__": raise SystemExit(main())
