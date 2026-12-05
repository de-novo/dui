#!/usr/bin/env python3
import argparse,json,sys,traceback
from pathlib import Path
sys.path.insert(0,str(Path(__file__).parent))
import gtk_native as gtk_renderer
try:
    from PIL import Image
except Exception:
    Image=None
import io


def region_pixels(im,region):
    x,y,w,h=[int(round(region[k])) for k in ("x","y","width","height")]
    return x,y,w,h,[im.getpixel((xx,yy)) for yy in range(y,min(im.height,y+h)) for xx in range(x,min(im.width,x+w))]

def ink_bbox(im,region):
    x,y,w,h,_=region_pixels(im,region); pts=[]
    for yy in range(y,min(im.height,y+h)):
        for xx in range(x,min(im.width,x+w)):
            r,g,b=im.getpixel((xx,yy))
            if min(r,g,b)<245: pts.append((xx,yy))
    if not pts: return None
    xs=[p[0] for p in pts]; ys=[p[1] for p in pts]
    return {"minX":min(xs),"maxX":max(xs),"minY":min(ys),"maxY":max(ys),"width":max(xs)-min(xs)+1,"height":max(ys)-min(ys)+1,"count":len(pts)}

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
    for cmp in spec.get("regionsEqual",[]):
        tx,ty,tw,th,tp=region_pixels(im,cmp["target"]); rx,ry,rw,rh,rp=region_pixels(im,cmp["reference"])
        if (tw,th)!=(rw,rh) or len(tp)!=len(rp): failures.append({"error":"region size mismatch","comparison":cmp}); continue
        tol=cmp.get("tolerance",2); worst=0; diffs=0
        for a,b in zip(tp,rp):
            d=max(abs(x-y) for x,y in zip(a,b)); worst=max(worst,d); diffs+=d>tol
        if diffs: failures.append({"error":"regions differ","diffPixels":diffs,"worst":worst,"comparison":cmp})
    for cmp in spec.get("inkEqual",[]):
        a=ink_bbox(im,cmp["target"]); b=ink_bbox(im,cmp["reference"])
        if not a or not b: failures.append({"error":"missing ink for equality","assertion":cmp}); continue
        if (a["width"],a["height"])!=(b["width"],b["height"]):
            failures.append({"error":"ink bounds differ","target":a,"reference":b}); continue
        tol=cmp.get("tolerance",2); diffs=0; worst=0
        for yy in range(a["height"]):
            for xx in range(a["width"]):
                pa=im.getpixel((a["minX"]+xx,a["minY"]+yy)); pb=im.getpixel((b["minX"]+xx,b["minY"]+yy))
                d=max(abs(u-v) for u,v in zip(pa,pb)); worst=max(worst,d); diffs+=d>tol
        if diffs: failures.append({"error":"ink pixels differ","diffPixels":diffs,"worst":worst,"target":a,"reference":b})
    for cmp in spec.get("regionsDiffer",[]):
        tx,ty,tw,th,tp=region_pixels(im,cmp["target"]); rx,ry,rw,rh,rp=region_pixels(im,cmp["reference"])
        tol=cmp.get("tolerance",2); diffs=sum(1 for a,b in zip(tp,rp) if max(abs(x-y) for x,y in zip(a,b))>tol)
        if diffs<cmp.get("minDiffPixels",1): failures.append({"error":"regions unexpectedly equal","diffPixels":diffs,"comparison":cmp})
    for stat in spec.get("ink",[]):
        bbox=ink_bbox(im,stat["region"])
        if bbox is None: failures.append({"error":"no ink in region","assertion":stat}); continue
        tol=stat.get("tolerance",2)
        for key in ("minX","maxX","minY","maxY","width","height","count"):
            if key in stat and abs(bbox[key]-stat[key])>tol:
                failures.append({"error":"ink measurement mismatch","measurement":key,"expected":stat[key],"actual":bbox[key],"region":stat["region"]})
    for ratio in spec.get("inkWidthRatio",[]):
        a=ink_bbox(im,ratio["target"]); b=ink_bbox(im,ratio["reference"])
        if not a or not b: failures.append({"error":"missing ink for ratio","assertion":ratio}); continue
        got=a["width"]/max(1,b["width"])
        if abs(got-ratio["expected"])>ratio.get("tolerance",0.08): failures.append({"error":"ink width ratio mismatch","expected":ratio["expected"],"actual":got,"target":a,"reference":b})
    for diff in spec.get("inkWidthDiff",[]):
        a=ink_bbox(im,diff["target"]); b=ink_bbox(im,diff["reference"])
        if not a or not b: failures.append({"error":"missing ink for width diff","assertion":diff}); continue
        got=a["width"]-b["width"]
        if abs(got-diff["expected"])>diff.get("tolerance",2): failures.append({"error":"ink width difference mismatch","expected":diff["expected"],"actual":got,"target":a,"reference":b})
    for ratio in spec.get("inkCountRatio",[]):
        a=ink_bbox(im,ratio["target"]); b=ink_bbox(im,ratio["reference"])
        if not a or not b: failures.append({"error":"missing ink for count ratio","assertion":ratio}); continue
        got=a["count"]/max(1,b["count"])
        if got < ratio.get("min",0): failures.append({"error":"ink count ratio too small","minimum":ratio.get("min"),"actual":got,"target":a,"reference":b})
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
