#!/usr/bin/env python3
import argparse,json,os,subprocess,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).parent))
from cells import derive_cells

ADAPTER=Path(__file__).resolve().parents[1]; REPO=ADAPTER.parents[1]
VALIDATOR=ADAPTER/"tools/model-validator/target/debug/dui-render-gtk-model-validator"
IMAGE="dui-render-gtk:latest"

def run(cmd,**kw):
    print("+"," ".join(str(x) for x in cmd),file=sys.stderr)
    return subprocess.run([str(x) for x in cmd],cwd=kw.pop("cwd",REPO),**kw)

def ensure_validator():
    if not VALIDATOR.exists():
        r=run(["cargo","build","--locked"],cwd=ADAPTER/"tools/model-validator")
        if r.returncode: raise SystemExit(r.returncode)

def ensure_image():
    q=subprocess.run(["docker","image","inspect",IMAGE],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    if q.returncode:
        r=run(["docker","build","-t",IMAGE,"-f",ADAPTER/"Dockerfile",ADAPTER])
        if r.returncode: raise SystemExit(r.returncode)

def fixture_for(cell): return ADAPTER/"fixtures/cells"/(cell.replace("=","__").replace(":","-").replace("/","_")+".json")

def validate_column():
    column=REPO/"rules/render/gtk.json"
    if not column.exists(): return []
    data=json.loads(column.read_text()); errors=[]
    cells,_roles,_acc=derive_cells(); expected=set(cells); seen=[]
    for entry in data.get("cells",[]):
        seen.append(entry.get("cell"))
        if entry.get("status")=="supported":
            for k in ("mapping","fixture","check"):
                if k not in entry: errors.append(f"{entry.get('cell')}: supported missing {k}")
            if "reason" in entry: errors.append(f"{entry.get('cell')}: supported has reason")
        elif "reason" not in entry: errors.append(f"{entry.get('cell')}: unsupported missing reason")
    if len(seen)!=len(set(seen)): errors.append("duplicate cells in column")
    if set(seen)!=expected: errors.append(f"column inventory mismatch: missing {len(expected-set(seen))}, extra {len(set(seen)-expected)}")
    if errors:
        for e in errors: print("column error:",e,file=sys.stderr)
    return errors

def main():
    ap=argparse.ArgumentParser(); ap.add_argument("--cell"); ap.add_argument("--no-render",action="store_true"); ap.add_argument("--outdir"); ap.add_argument("--native",action="store_true")
    a=ap.parse_args(); ensure_validator()
    cells,_roles,_acc=derive_cells()
    selected=[a.cell] if a.cell else [c for c in cells if fixture_for(c).exists()]
    fixtures=[]
    for c in selected:
        f=fixture_for(c)
        if not f.exists():
            print(f"no implemented fixture for {c}",file=sys.stderr); return 2
        fixtures.append(f)
    validation=run([str(VALIDATOR),"validate"]+fixtures,stdout=subprocess.PIPE,text=True)
    print(validation.stdout.strip())
    if validation.returncode: return validation.returncode
    column_errors=validate_column()
    if column_errors: return 2
    if a.no_render: return 0
    outdir=a.outdir or str(ADAPTER/".rendered")
    Path(outdir).mkdir(parents=True,exist_ok=True)
    if a.native:
        env=dict(os.environ); env.setdefault("GDK_BACKEND","x11"); env.setdefault("NO_AT_BRIDGE","1"); env.setdefault("GTK_A11Y","none")
        cmd=["xvfb-run","-a","python3",str(ADAPTER/"tools/gtk_batch.py")]
        cmd += [str(f) for f in fixtures]
        cmd += ["--outdir",str(Path(outdir).resolve())]
        r=run(cmd,stdout=subprocess.PIPE,text=True,env=env)
    else:
        ensure_image()
        cmd=["docker","run","--rm","-v",f"{REPO}:/work","-v",f"{Path(outdir).resolve()}:/out","-w","/work",IMAGE,"/work/adapters/render-gtk/tools/run-xvfb.sh"]
        cmd += ["/work/"+str(f.relative_to(REPO)) for f in fixtures]
        cmd += ["--outdir","/out"]
        r=run(cmd,stdout=subprocess.PIPE,text=True)
    print(r.stdout)
    if r.stdout:
        try:
            (ADAPTER/".rendered/last-results.json").write_text(r.stdout)
        except Exception: pass
    return r.returncode
if __name__=="__main__": raise SystemExit(main())
