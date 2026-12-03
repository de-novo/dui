#!/usr/bin/env python3
"""Compare web-renderer and GTK expanded-model bounds within a 2px gate."""
import json, sys
from pathlib import Path

def load(path):
    data=json.loads(Path(path).read_text())
    return {str(row.get("id")):row for row in data if row.get("id")}

def compare(web_path,gtk_path,threshold=2.0):
    web=load(web_path); gtk=load(gtk_path)
    ids=sorted(set(web)&set(gtk))
    rows=[]
    for id in ids:
        a=web[id]; b=gtk[id]
        deltas={axis:abs(float(a.get(axis,0))-float(b.get(axis,0))) for axis in ("x","y","width","height")}
        rows.append({"id":id,"ok":max(deltas.values())<=threshold,"deltas":deltas,"web":a,"gtk":b})
    return {
        "ok":bool(ids) and all(row["ok"] for row in rows) and set(web)==set(gtk),
        "threshold":threshold,
        "matched":sum(row["ok"] for row in rows),
        "total":len(rows),
        "webOnly":sorted(set(web)-set(gtk)),
        "gtkOnly":sorted(set(gtk)-set(web)),
        "worst":sorted(rows,key=lambda row:max(row["deltas"].values()),reverse=True)[:12],
        "rows":rows,
    }

def main():
    if len(sys.argv)<4:
        print("usage: compare_bounds.py WEB.json GTK.json OUT.json [threshold]",file=sys.stderr); return 2
    threshold=float(sys.argv[4]) if len(sys.argv)>4 else 2.0
    result=compare(sys.argv[1],sys.argv[2],threshold)
    Path(sys.argv[3]).parent.mkdir(parents=True,exist_ok=True)
    Path(sys.argv[3]).write_text(json.dumps(result,indent=2)+"\n")
    print(json.dumps({"ok":result["ok"],"matched":result["matched"],"total":result["total"],"out":sys.argv[3]}))
    return 0 if result["ok"] else 1
if __name__=="__main__": raise SystemExit(main())
