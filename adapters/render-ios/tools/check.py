#!/usr/bin/env python3
"""Build the SwiftUI adapter, render fixture cells on a booted iOS Simulator, capture every
cell with simctl, and run the manifest's pixel assertions."""
import argparse, json, os, plistlib, shutil, subprocess, sys, time, uuid
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
import png

ROOT = Path(__file__).resolve().parents[3]
ADAPTER = ROOT / "adapters/render-ios"
BUILD = ADAPTER / "build"
APP = BUILD / "DuiRenderIOS.app"
BINARY = APP / "DuiRenderIOS"
BUNDLE = "dev.dui.render-ios"
TOLERANCE = 2

def run(args, **kw): return subprocess.run(args, check=True, text=True, **kw)
def out(args): return subprocess.check_output(args, text=True).strip()

def compile_app():
    sources = sorted((ADAPTER / "app").glob("*.swift"))
    shared_sources = [
        ROOT / "adapters/render-macos/Sources/DuiMacModel/CoreTextMeasure.swift",
        ROOT / "adapters/render-macos/Sources/DuiMacModel/SharedLayoutTypes.swift",
    ]
    sources.extend(shared_sources)
    newest = max(p.stat().st_mtime for p in sources)
    if BINARY.exists() and BINARY.stat().st_mtime >= newest: return
    BUILD.mkdir(parents=True, exist_ok=True)
    APP.mkdir(parents=True, exist_ok=True)
    plist = {
        "CFBundleExecutable":"DuiRenderIOS","CFBundleIdentifier":BUNDLE,"CFBundleName":"DuiRenderIOS",
        "CFBundlePackageType":"APPL","CFBundleShortVersionString":"1","CFBundleVersion":"1",
        "MinimumOSVersion":"17.0","UIDeviceFamily":[1],"UILaunchScreen":{},
    }
    (APP/"Info.plist").write_bytes(plistlib.dumps(plist))
    sdk = out(["xcrun","--sdk","iphonesimulator","--show-sdk-path"])
    cmd = ["xcrun","--sdk","iphonesimulator","swiftc","-target","arm64-apple-ios17.0-simulator","-parse-as-library","-swift-version","5","-O","-o",str(BINARY)] + [str(p) for p in sources]
    subprocess.run(cmd, check=True, env={**os.environ,"SDKROOT":sdk})

EXACT_DEVICE_TYPE = "com.apple.CoreSimulator.SimDeviceType.iPhone-14"
EXACT_DEVICE_NAME = "dui-render-ios-390x844"

def simulator():
    # iPhone 14 is 390x844 logical points at 3x (1170x2532 capture pixels). Reuse only
    # the dedicated exact-size device; otherwise create a temporary exact-size device.
    env_udid = os.environ.get("DUI_RENDER_IOS_UDID")
    if env_udid: return env_udid, False, "environment device"
    devices = json.loads(out(["xcrun","simctl","list","devices","available","-j"]))["devices"]
    for runtime, rows in devices.items():
        if ".iOS-" not in runtime: continue
        for row in rows:
            if row["name"] == EXACT_DEVICE_NAME and row.get("deviceTypeIdentifier") == EXACT_DEVICE_TYPE:
                return row["udid"], False, row["name"]
    runtime = next(r for r in json.loads(out(["xcrun","simctl","list","runtimes","-j"]))["runtimes"] if r.get("isAvailable") and ".iOS-" in r["identifier"])
    name = "dui-render-ios-" + uuid.uuid4().hex[:8]
    udid = out(["xcrun","simctl","create",name,EXACT_DEVICE_TYPE,runtime["identifier"]])
    return udid, True, name

def boot(udid):
    subprocess.run(["xcrun","simctl","boot",udid], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    run(["xcrun","simctl","bootstatus",udid,"-b"], stdout=subprocess.DEVNULL)

def container(udid):
    return Path(out(["xcrun","simctl","get_app_container",udid,BUNDLE,"data"]))

def install(udid):
    subprocess.run(["xcrun","simctl","uninstall",udid,BUNDLE], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    run(["xcrun","simctl","install",udid,str(APP)], stdout=subprocess.DEVNULL)
    data = container(udid)
    docs = data/"Documents"
    fixtures = docs/"fixtures"
    if fixtures.exists(): shutil.rmtree(fixtures)
    fixtures.mkdir(parents=True)
    for path in (ADAPTER/"fixtures").glob("*.json"):
        if path.name != "manifest.json": shutil.copy2(path, fixtures/path.name)
    subprocess.run(["xcrun","simctl","terminate",udid,BUNDLE], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    run(["xcrun","simctl","launch",udid,BUNDLE], stdout=subprocess.DEVNULL)
    return docs

def write_atomic(path, data):
    tmp = path.with_suffix(path.suffix + ".hosttmp")
    tmp.write_bytes(data)
    os.replace(tmp,path)

def color_close(actual, expected):
    return all(abs(int(a)-int(e)) <= TOLERANCE for a,e in zip(actual,expected))

def px(rows,channels,x,y):
    return png.pixel(rows,channels,int(round(x*3)),int(round(y*3)))

def evaluate(rows,channels,assertions,frames=None):
    errors=[]
    def point(pt): return pt[0],pt[1]
    for i,a in enumerate(assertions):
        op=a["op"]
        try:
            if op=="rgbAt":
                x,y=point(a["point"]); actual=px(rows,channels,x,y)
                if not color_close(actual,a["rgb"]): errors.append(f"{i}: rgbAt {x},{y}: got {actual}, want {a['rgb']}")
            elif op=="rgbRect":
                x,y,w,h=a["rect"]; bad=None
                for yy in range(int(y*3),int((y+h)*3)):
                    for xx in range(int(x*3),int((x+w)*3)):
                        actual=png.pixel(rows,channels,xx,yy)
                        if not color_close(actual,a["rgb"]): bad=(xx,yy,actual); break
                    if bad: break
                if bad: errors.append(f"{i}: rgbRect bad at {bad[0]},{bad[1]} got {bad[2]}, want {a['rgb']}")
            elif op=="absent":
                x,y,w,h=a["rect"]; found=None
                for yy in range(int(y*3),int((y+h)*3)):
                    for xx in range(int(x*3),int((x+w)*3)):
                        actual=png.pixel(rows,channels,xx,yy)
                        if color_close(actual,a["rgb"]): found=(xx,yy,actual); break
                    if found: break
                if found: errors.append(f"{i}: color {a['rgb']} present at {found[0]},{found[1]}")
            elif op=="present":
                x,y,w,h=a["rect"]; found=None
                for yy in range(int(y*3),int((y+h)*3)):
                    for xx in range(int(x*3),int((x+w)*3)):
                        actual=png.pixel(rows,channels,xx,yy)
                        if color_close(actual,a["rgb"]): found=(xx,yy,actual); break
                    if found: break
                if not found: errors.append(f"{i}: color {a['rgb']} absent from {[x,y,w,h]}")
            elif op=="scanX":
                y=a["y"]
                for s in a["segments"]:
                    mid=(s["x0"]+s["x1"])/2; actual=px(rows,channels,mid,y)
                    if not color_close(actual,s["rgb"]): errors.append(f"{i}: scanX {mid},{y}: got {actual}, want {s['rgb']}")
            elif op=="scanY":
                x=a["x"]
                for s in a["segments"]:
                    mid=(s["y0"]+s["y1"])/2; actual=px(rows,channels,x,mid)
                    if not color_close(actual,s["rgb"]): errors.append(f"{i}: scanY {x},{mid}: got {actual}, want {s['rgb']}")
            elif op=="bbox":
                x,y,w,h=a["rect"]
                # Strong interior rectangle check; exact edges are asserted by scan/rgbAt cases.
                inset=1/3
                sub={"op":"rgbRect","rect":[x+inset,y+inset,max(0,w-2*inset),max(0,h-2*inset)],"rgb":a["rgb"]}
                errors.extend(evaluate(rows,channels,[sub],frames))
            elif op=="frame":
                box=(frames or {}).get(a["id"])
                if box is None:
                    errors.append(f"{i}: frame {a['id']} missing")
                else:
                    expected=a["rect"]; tolerance=a.get("tolerance",2)
                    keys=("x","y","width","height")
                    deltas=[abs(float(box[k])-float(expected[index])) for index,k in enumerate(keys)]
                    if max(deltas)>tolerance: errors.append(f"{i}: frame {a['id']} got {(box['x'],box['y'],box['width'],box['height'])}, want {expected}±{tolerance}")
            elif op in ("regionsDifferent","regionsEqual"):
                def crop(r):
                    x,y,w,h=r
                    data=[]
                    for yy in range(int(y*3),int((y+h)*3)):
                        for xx in range(int(x*3),int((x+w)*3)):
                            data.extend(rows[yy][xx*channels:xx*channels+3])
                    return bytes(data)
                same = crop(a["a"]) == crop(a["b"])
                if op=="regionsDifferent" and same: errors.append(f"{i}: regions unexpectedly equal")
                if op=="regionsEqual" and not same: errors.append(f"{i}: regions unexpectedly different")
        except Exception as e: errors.append(f"{i}: {op}: {e}")
    return errors

def render_cells(cells, output_dir):
    manifest=json.load(open(ADAPTER/"fixtures/manifest.json"))["cells"]
    bycell={row["cell"]:row for row in manifest}
    missing=[c for c in cells if c not in bycell]
    if missing: raise SystemExit("unknown cells: "+", ".join(missing[:5]))
    compile_app()
    udid,delete,name=simulator()
    try:
        boot(udid)
        docs=install(udid)
        control=docs/"control.json"; ready=docs/"ready.json"
        output_dir.mkdir(parents=True,exist_ok=True)
        results=[]
        for nonce,cell in enumerate(cells,1):
            row=bycell[cell]
            payload={"cell":cell,"fixture":row["fixture"],"nonce":nonce,"environment":row.get("environment") or {},"unresolvedLabels":False,"frameExport":True}
            if ready.exists(): ready.unlink()
            if (docs/"frames.json").exists(): (docs/"frames.json").unlink()
            write_atomic(control,json.dumps(payload).encode())
            deadline=time.time()+4
            ok=False
            ready_error=None
            while time.time()<deadline:
                if ready.exists():
                    try:
                        answer=json.load(open(ready))
                        ok=answer.get("nonce")==nonce and answer.get("ok") is True
                        if answer.get("nonce")==nonce:
                            ready_error=answer.get("error")
                            break
                    except Exception: pass
                time.sleep(0.025)
            # Give Core Animation one extra frame after the ready handshake; simctl captures
            # the screen, not the view's render tree, so a too-early capture can be blank.
            time.sleep(0.08)
            frames={}
            frames_path=docs/"frames.json"
            if frames_path.exists():
                try: frames={row["id"]:row for row in json.loads(frames_path.read_text())}
                except Exception: frames={}
            capture=output_dir.resolve()/(cell+".png")
            run(["xcrun","simctl","io",udid,"screenshot",str(capture)],stdout=subprocess.DEVNULL)
            w,h,channels,rows=png.read_png(capture)
            errors=[]
            if not ok: errors.append("renderer did not become ready"+((": "+str(ready_error)) if ready_error else ""))
            if (w,h) != (1170,2532):
                errors.append(f"unexpected capture size {w}x{h}")
            else:
                errors.extend(evaluate(rows,channels,row["assertions"],frames))
            results.append({"cell":cell,"ok":not errors,"errors":errors,"capture":(str(capture.relative_to(ROOT)) if str(capture).startswith(str(ROOT)) else str(capture))})
            print(("PASS" if not errors else "FAIL")+" "+cell+("" if not errors else " :: "+errors[0]),flush=True)
            if not ok:
                # A semantically hostile fixture may crash the host. Restart it so one bad cell
                # does not poison the evidence for following cells.
                subprocess.run(["xcrun","simctl","terminate",udid,BUNDLE], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                subprocess.run(["xcrun","simctl","launch",udid,BUNDLE], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        (output_dir/"results.json").write_text(json.dumps({"simulator":{"udid":udid,"name":name},"results":results},indent=2)+"\n")
        return results
    finally:
        subprocess.run(["xcrun","simctl","terminate",udid,BUNDLE],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        subprocess.run(["xcrun","simctl","shutdown",udid],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        if delete:
            subprocess.run(["xcrun","simctl","delete",udid],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)

def main():
    ap=argparse.ArgumentParser()
    ap.add_argument("--cell",action="append")
    ap.add_argument("--output",type=Path,default=ADAPTER/"captures")
    args=ap.parse_args()
    if args.cell: cells=args.cell
    else: cells=[row["cell"] for row in json.load(open(ADAPTER/"fixtures/manifest.json"))["cells"]]
    results=render_cells(cells,args.output)
    failed=[r for r in results if not r["ok"]]
    print(f"render-ios: {len(results)-len(failed)} passed, {len(failed)} failed")
    return 1 if failed else 0

if __name__=="__main__": sys.exit(main())
