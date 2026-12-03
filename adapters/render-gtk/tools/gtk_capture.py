#!/usr/bin/env python3
import argparse, json, sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).parent))
import gtk_native as gtk_renderer

def read_inputs(args):
    data={}
    if args.inputs_file:
        data.update(json.loads(Path(args.inputs_file).read_text()))
    if args.inputs:
        data.update(json.loads(args.inputs))
    if args.color_scheme:
        data["colorScheme"]=args.color_scheme
    if args.component:
        data["component"]=args.component
    if args.no_unresolved_labels:
        data["unresolvedLabels"]=False
    if args.layout_tree:
        data["layoutTree"]=json.loads(Path(args.layout_tree).read_text())
    return data

def main():
    ap=argparse.ArgumentParser()
    ap.add_argument("model"); ap.add_argument("out")
    ap.add_argument("--width",type=int,default=390); ap.add_argument("--height",type=int,default=844)
    ap.add_argument("--inputs",default=None); ap.add_argument("--inputs-file")
    ap.add_argument("--color-scheme",choices=["light","dark"]); ap.add_argument("--component")
    ap.add_argument("--bounds-out"); ap.add_argument("--report-out")
    ap.add_argument("--layout-tree",help="shared dui-layout box tree JSON")
    ap.add_argument("--no-unresolved-labels",action="store_true")
    a=ap.parse_args()
    gtk_renderer.init_gtk()
    model=json.loads(Path(a.model).read_text())
    inputs=read_inputs(a)
    if gtk_renderer.is_expanded_model(model):
        frame=gtk_renderer._capture.render_expanded_frame(model,a.width,a.height,inputs)
        data=frame["png"]
        if a.bounds_out:
            Path(a.bounds_out).parent.mkdir(parents=True,exist_ok=True)
            Path(a.bounds_out).write_text(json.dumps(frame["bounds"],indent=2)+"\n")
        if a.report_out:
            Path(a.report_out).parent.mkdir(parents=True,exist_ok=True)
            Path(a.report_out).write_text(json.dumps(frame["report"],indent=2)+"\n")
    else:
        data=gtk_renderer.render_png_bytes(model,a.width,a.height,inputs)
    Path(a.out).parent.mkdir(parents=True,exist_ok=True)
    Path(a.out).write_bytes(data)
    print(json.dumps({"ok":True,"out":a.out,"bytes":len(data),"renderer":"gtk"}))
    return 0
if __name__=="__main__": raise SystemExit(main())
