#!/usr/bin/env python3
"""Focused regression checks for expanded-model rendering.

These are renderer-contract checks, not pixel-diff golden images. They exercise
the cases that the first native implementations missed: wrapping, content-box
max-width, visible controls, unresolved fallback, UA link defaults and logical
RTL edges.
"""
import json, sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).parent))
import gtk_native as gtk_renderer
from gtk_expanded import ExpandedBuilder, ExpandedEnv, compute_style

def L(v,u="px"): return {"kind":"length","value":v,"unit":u}
def K(v): return {"kind":"keyword","value":v}
def N(v): return {"kind":"number","value":v}
def C(v): return {"kind":"color","value":v}
def decl(p,v,when=None):
    d={"property":p,"value":v,"from":{"syntax":"test","text":p}}
    if when: d["when"]=when
    return d
def el(id,tag,style=None,children=None):
    return {"kind":"element","id":id,"tag":tag,"style":style or [],"children":children or []}
def text(s): return {"kind":"text","parts":[{"kind":"literal","value":s}]}
def model(root):
    return {"schemaVersion":1,"extractor":{"name":"test","version":"0"},"components":[{"id":"test#Component","root":root}],"documentStyle":{},"tokens":[]}
def frame(root,w=1440,h=920,scheme="light"):
    gtk_renderer.init_gtk()
    return gtk_renderer._capture.render_expanded_frame(model(root),w,h,{"colorScheme":scheme,"unresolvedLabels":False})
def byid(frame,id):
    for b in frame["bounds"]:
        if b["id"]==id: return b
    raise AssertionError("missing bounds for "+id)

def check_maxwidth_control():
    inp=el("input","input",[decl("height",L(2.25,"rem")),decl("paddingStart",L(.75,"rem")),decl("paddingEnd",L(.75,"rem")),decl("background",C("#111111")),decl("borderWidth",L(1)),decl("borderColor",C("#333333")),decl("borderStyle",K("solid"))])
    form=el("form","form",[decl("display",K("grid")),decl("width",L(100,"percent")),decl("maxWidth",L(24,"rem")),decl("paddingStart",L(2,"rem")),decl("paddingEnd",L(2,"rem"))],[inp])
    root=el("root","main",[decl("display",K("grid")),decl("paddingStart",L(1,"rem")),decl("paddingEnd",L(1,"rem"))],[form])
    f=frame(root)
    fb=byid(f,"form"); ib=byid(f,"input")
    assert abs(fb["x"]-16)<=1 and abs(fb["width"]-448)<=1, fb
    assert abs(ib["x"]-48)<=1 and abs(ib["width"]-384)<=1 and abs(ib["height"]-38)<=1, ib

def check_wrapping():
    shortroot=el("root","div",[decl("width",L(120))],[text("short")])
    longroot=el("root","div",[decl("width",L(120))],[text("long text " * 40)])
    sf=frame(shortroot,390,844); lf=frame(longroot,390,844)
    sh=byid(sf,"root")["height"]; lh=byid(lf,"root")["height"]
    assert lh>sh*1.8, {"short":sh,"long":lh}

def check_rtl_logical_edges():
    child=el("child","div",[decl("width",L(50)),decl("height",L(10)),decl("marginStart",L(10)),decl("marginEnd",L(20)),decl("background",C("#ff0000"))])
    ltr=el("root","div",[decl("width",L(200)),decl("writingDirection",K("ltr"))],[dict(child)])
    rtl=el("root","div",[decl("width",L(200)),decl("writingDirection",K("rtl"))],[dict(child)])
    lf=frame(ltr,300,100); rf=frame(rtl,300,100)
    # Compare inside the parent rather than in viewport coordinates: GTK also
    # uses direction when aligning a fixed-width start-aligned root box.
    lx=byid(lf,"child")["x"]-byid(lf,"root")["x"]
    rx=byid(rf,"child")["x"]-byid(rf,"root")["x"]
    assert abs(lx-10)<=1, lx
    assert abs(rx-140)<=1, {"rtl":rx,"ltr":lx}

def check_unresolved_policy():
    unresolved={"kind":"unresolved","text":"color:var(--missing)","reason":"test unresolved"}
    a=el("link","a",[decl("color",unresolved)],[text("link")])
    root=el("root","div",[],[a])
    f=frame(root,200,100)
    assert len(f["report"]["unresolved"])==1, f["report"]
    # Compute the same cascade directly for the exact fallback facts. The
    # unresolved declaration is absent, so the encoded link UA default applies.
    b=ExpandedBuilder(model(root),ExpandedEnv(200,100))
    c=compute_style(a,{},b.tokens,b.env,b.scope)
    from gtk_expanded import apply_ua_defaults
    apply_ua_defaults(a,c)
    assert c.values["color"]["value"]=="#0000ee", c.values
    assert c.values["textDecorationLine"]["value"]=="underline", c.values

def check_color_scheme_resolution():
    root=el("root","main",[
        decl("background",C("#ffffff")),
        decl("background",C("#000000"),{"colorScheme":"dark"}),
    ])
    m=model(root)
    m["documentStyle"]={"colorScheme":"dark"}
    gtk_renderer.init_gtk()
    f=gtk_renderer._capture.render_expanded_frame(m,200,100,{"unresolvedLabels":False})
    assert f["report"]["unresolved"]==[], f["report"]
    b=ExpandedBuilder(m,ExpandedEnv(200,100,color_scheme="dark"))
    c=compute_style(root,{},b.tokens,b.env,b.scope)
    assert c.values["background"]["value"]=="#000000", c.values
    bare=gtk_renderer._capture.render_expanded_frame(model(root),200,100,{"unresolvedLabels":False})
    assert any(x.get("property")=="colorScheme" for x in bare["report"]["unresolved"]), bare["report"]

def check_placeholder_and_unrenderable():
    root=el("root","div",[],[{"kind":"placeholder","reason":"external value is not proven"},el("svg","svg",[decl("width",L(20)),decl("height",L(20))])])
    f=frame(root,200,100)
    assert f["png"] and len(f["png"])>100
    # SVG geometry is kept, while non-native visual serialization features are
    # explicitly reportable rather than silently dropped.
    assert byid(f,"svg")["width"]>=20

def main():
    checks=[
        ("maxwidth-control",check_maxwidth_control),
        ("wrapping",check_wrapping),
        ("rtl-logical-edges",check_rtl_logical_edges),
        ("unresolved-policy",check_unresolved_policy),
        ("color-scheme-resolution",check_color_scheme_resolution),
        ("placeholder-unrenderable",check_placeholder_and_unrenderable),
    ]
    results=[]
    for name,fn in checks:
        try:
            fn(); results.append({"name":name,"ok":True})
        except Exception as e:
            results.append({"name":name,"ok":False,"error":str(e)})
    out={"ok":all(r["ok"] for r in results),"passed":sum(r["ok"] for r in results),"total":len(results),"results":results}
    print(json.dumps(out,indent=2))
    return 0 if out["ok"] else 1
if __name__=="__main__": raise SystemExit(main())
