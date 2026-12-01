#!/usr/bin/env python3
"""Render one target component on the booted iOS reference simulator.

When --component is supplied the model is first reduced by the shared `dui expand`
pass. The simulator host itself still reads only schema-v1 JSON; expansion is a
preprocessing artifact rather than renderer business logic.
"""
import argparse, json, os, shutil, subprocess, sys, time
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
import check

ROOT=check.ROOT
ADAPTER=check.ADAPTER

def expanded_model(args):
    model=Path(args.model).resolve()
    if not args.component: return model
    out_dir=ADAPTER/"build/expanded-models"
    out_dir.mkdir(parents=True,exist_ok=True)
    height=args.height
    out=out_dir/f"{model.stem}-{args.width}x{height}-expanded.json"
    cmd=[os.environ.get("DUI",str(ROOT/"target/debug/dui")),"expand",str(model),"--component",args.component,"--width",str(args.width),"--height",str(height),"--out",str(out)]
    if args.inputs: cmd.extend(["--inputs",str(Path(args.inputs).resolve())])
    if args.state: cmd.extend(["--state",args.state])
    subprocess.run(cmd,cwd=ROOT,check=True,stdout=subprocess.DEVNULL)
    return out

def main():
    ap=argparse.ArgumentParser()
    ap.add_argument("--model",required=True)
    ap.add_argument("--component")
    ap.add_argument("--inputs")
    ap.add_argument("--state")
    ap.add_argument("--color-scheme",default="light")
    ap.add_argument("--width",type=int,default=390)
    ap.add_argument("--height",type=int,default=844)
    ap.add_argument("--out",required=True)
    args=ap.parse_args()
    model=expanded_model(args)
    check.compile_app()
    udid,owned,_name=check.simulator()
    check.boot(udid)
    docs=check.install(udid)
    fixture_name=model.name
    shutil.copy2(model,docs/"fixtures"/fixture_name)
    nonce=int(time.time()*1000000)
    control={"cell":model.stem,"fixture":fixture_name,"nonce":nonce,"environment":{"viewportWidth":args.width,"viewportHeight":args.height,"colorScheme":args.color_scheme}}
    check.write_atomic(docs/"control.json",json.dumps(control).encode())
    deadline=time.time()+8
    while time.time()<deadline:
        try:
            ready=json.load(open(docs/"ready.json"))
            if ready.get("nonce")==nonce: break
        except Exception: pass
        time.sleep(0.025)
    else: raise RuntimeError("iOS renderer did not become ready")
    if not ready.get("ok"): raise RuntimeError(ready.get("error"))
    time.sleep(0.5)
    out=Path(args.out); out.parent.mkdir(parents=True,exist_ok=True)
    subprocess.run(["xcrun","simctl","io",udid,"screenshot",str(out)],check=True,stdout=subprocess.DEVNULL)
    print(json.dumps({"output":str(out),"width":args.width,"height":args.height,"renderer":"ios","udid":udid}))
    return 0
if __name__=="__main__": raise SystemExit(main())
