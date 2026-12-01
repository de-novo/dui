#!/usr/bin/env python3
import argparse, json, sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).parent))
import gtk_native as gtk_renderer

def main():
    ap=argparse.ArgumentParser()
    ap.add_argument("model"); ap.add_argument("out")
    ap.add_argument("--width",type=int,default=390); ap.add_argument("--height",type=int,default=844)
    ap.add_argument("--inputs",default="{}")
    a=ap.parse_args()
    gtk_renderer.init_gtk()
    model=json.loads(Path(a.model).read_text())
    data=gtk_renderer.render_png_bytes(model,a.width,a.height,json.loads(a.inputs))
    Path(a.out).write_bytes(data)
    print(json.dumps({"ok":True,"out":a.out,"bytes":len(data)}))
    return 0
if __name__=="__main__": raise SystemExit(main())
