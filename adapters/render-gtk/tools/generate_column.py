#!/usr/bin/env python3
import json,subprocess,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).parent))
from cells import derive_cells

ADAPTER=Path(__file__).resolve().parents[1]; REPO=ADAPTER.parents[1]

def fixture_for(cell): return ADAPTER/"fixtures/cells"/(cell.replace("=","__").replace(":","-").replace("/","_")+".json")
def main():
    cells,_roles,_acc=derive_cells()
    head=subprocess.check_output(["git","rev-parse","HEAD"],cwd=REPO,text=True).strip()
    entries=[]
    for cell in cells:
        fixture=fixture_for(cell)
        if fixture.exists():
            meta=fixture.with_name(fixture.stem+".assert.json")
            mapping="GTK 4 adapter maps the source-model value in its deterministic layout/paint engine and rasterizes through Cairo/GSK"
            if meta.exists():
                mapping=json.loads(meta.read_text()).get("mapping",mapping)
            entries.append({"cell":cell,"status":"supported","mapping":mapping,"fixture":str(fixture.relative_to(REPO)),"check":f"python3 adapters/render-gtk/tools/check.py --cell '{cell}'"})
        else:
            entries.append({"cell":cell,"status":"unsupported","reason":"not-implemented"})
    data={"schemaVersion":1,"platform":"gtk","renderer":{"name":"GTK 4 native widget layout / GSK CairoRenderer","version":"GTK 4.18.6+ds-2, Pango 1.56.3, Cairo 1.18.4","environment":"Debian trixie-slim Linux aarch64 Docker container on macOS arm64, Xvfb display, scale factor 1, fixture font scale 1.5; Gtk.Widget, Gtk.Box, Gtk.Grid, Gtk.Overlay, Gtk.CssProvider and GTK margins/alignment perform layout, with documented custom Gtk.LayoutManager exceptions only for max-width/max-height"},"sourceModelCommit":head,"cells":entries}
    out=REPO/"rules/render/gtk.json"; out.write_text(json.dumps(data,indent=2)+"\n")
    print(json.dumps({"cells":len(entries),"supported":sum(1 for e in entries if e["status"]=="supported")}))
if __name__=="__main__": main()
