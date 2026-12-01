#!/usr/bin/env python3
"""Render one expanded target component on the Android emulator.

The Compose host remains model-only. With --component this harness first invokes
the shared `dui expand` CLI and pushes that schema-v1 artifact to the device.
"""
import argparse, json, os, shutil, subprocess, sys, time
from pathlib import Path

ROOT=Path(__file__).resolve().parents[3]
ADAPTER=ROOT/"adapters/render-android"

def adb_path():
    return shutil.which("adb") or str(Path.home()/"Library/Android/sdk/platform-tools/adb")

def adb(serial,*args,binary=False):
    result=subprocess.run([adb_path(),"-s",serial,*args],stdout=subprocess.PIPE,stderr=subprocess.PIPE,check=False)
    return result if binary else result

def adb_text(serial,*args):
    r=adb(serial,"shell",*args)
    return r.stdout.decode(errors="replace").strip() if r.returncode==0 else ""

def expanded_model(args):
    model=Path(args.model).resolve()
    if not args.component: return model, ""
    out_dir=ADAPTER/"build/expanded-models"
    out_dir.mkdir(parents=True,exist_ok=True)
    out=out_dir/f"{model.stem}-{args.width}x{args.height}-expanded.json"
    cmd=[os.environ.get("DUI",str(ROOT/"target/debug/dui")),"expand",str(model),"--component",args.component,"--width",str(args.width),"--height",str(args.height),"--out",str(out)]
    if args.inputs: cmd.extend(["--inputs",str(Path(args.inputs).resolve())])
    if args.state: cmd.extend(["--state",args.state])
    subprocess.run(cmd,cwd=ROOT,check=True,stdout=subprocess.DEVNULL)
    return out,args.component

def main():
    ap=argparse.ArgumentParser()
    ap.add_argument("--model",required=True)
    ap.add_argument("--component")
    ap.add_argument("--inputs")
    ap.add_argument("--state")
    ap.add_argument("--color-scheme",default="light")
    ap.add_argument("--serial",default="emulator-5554")
    ap.add_argument("--width",type=int,default=390)
    ap.add_argument("--height",type=int,default=844)
    ap.add_argument("--out",required=True)
    args=ap.parse_args()
    model,component=expanded_model(args)
    if not component:
        try:
            parsed=json.load(open(model))
            component=parsed["components"][0]["id"]
        except Exception: component=""
    serial=args.serial
    state=adb_text(serial,"shell","getprop","sys.boot_completed")
    if not state: state=adb_text(serial,"getprop","sys.boot_completed")
    if "1" not in state: raise RuntimeError(f"Android emulator {serial} is not booted")
    remote=f"/data/local/tmp/{model.name}"
    push=subprocess.run([adb_path(),"-s",serial,"push",str(model),remote],stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    if push.returncode!=0: raise RuntimeError(push.stderr.decode(errors="replace"))
    adb(serial,"shell","wm","size",f"{args.width}x{args.height}")
    adb(serial,"shell","wm","density","160")
    for scope,key in [("secure","immersive_mode_confirmations"),("global","window_animation_scale"),("global","transition_animation_scale"),("global","animator_duration_scale")]:
        adb(serial,"shell","settings","put",scope,key,"0" if key!="immersive_mode_confirmations" else "confirmed")
    adb(serial,"shell","settings","put","system","font_scale","1.0")
    adb(serial,"shell","am","force-stop","sh.dui.render")
    launch=["am","start","-W","-n","sh.dui.render/.MainActivity","--es","model",remote,"--es","component",component,"--es","colorScheme",args.color_scheme,"--ez","triggerActive","true","--ef","motionTimeMs","200","--ef","motionProgress","0.5"]
    started=adb(serial,"shell",*launch)
    if started.returncode!=0: raise RuntimeError(started.stderr.decode(errors="replace"))
    ready=False
    for _ in range(80):
        if adb_text(serial,"run-as","sh.dui.render","cat","files/render-ready")==component:
            ready=True; break
        time.sleep(0.03)
    if not ready: raise RuntimeError("compose render readiness marker was not written")
    time.sleep(0.25)
    shot=subprocess.run([adb_path(),"-s",serial,"exec-out","screencap","-p"],stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    if shot.returncode!=0 or not shot.stdout: raise RuntimeError(shot.stderr.decode(errors="replace") or "empty screencap")
    out=Path(args.out); out.parent.mkdir(parents=True,exist_ok=True); out.write_bytes(shot.stdout)
    print(json.dumps({"output":str(out),"width":args.width,"height":args.height,"renderer":"android","serial":serial,"component":component}))
    return 0
if __name__=="__main__": raise SystemExit(main())
