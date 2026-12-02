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
def frame(root,w=1440,h=920,scheme="light",labels=False,document=None):
    gtk_renderer.init_gtk()
    m=model(root)
    if document is not None: m["documentStyle"]=document
    return gtk_renderer._capture.render_expanded_frame(m,w,h,{"colorScheme":scheme,"unresolvedLabels":labels})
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
    f=frame(root,200,100,document={"rootFontSize":{"value":16,"unit":"px"}})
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
    m["documentStyle"]={"colorScheme":"dark","rootFontSize":{"value":16,"unit":"px"}}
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


def check_content_height_includes_last_child():
    row1=el("row1","div",[],[text("wrapping row "+("with many words "*20))])
    row2=el("row2","div",[decl("height",L(30))],[text("last")])
    form=el("form","form",[decl("display",K("grid")),decl("rowGap",L(5)),decl("width",L(100,"percent")),decl("maxWidth",L(200)),decl("paddingTop",L(10)),decl("paddingBottom",L(10)),decl("paddingStart",L(10)),decl("paddingEnd",L(10))],[row1,row2])
    root=el("root","main",[decl("display",K("grid")),decl("paddingStart",L(16)),decl("paddingEnd",L(16))],[form])
    f=frame(root)
    formb=byid(f,"form"); last=byid(f,"row2")
    assert last["y"]+last["height"]+10<=formb["y"]+formb["height"]+1, {"form":formb,"last":last}

def check_inherited_unresolved_color_fallback():
    unresolved={"kind":"unresolved","text":"color:var(--missing)","reason":"test unresolved"}
    child=el("child","p",[decl("color",unresolved)],[text("title")])
    root=el("root","main",[decl("color",C("#eeeef0"))],[child])
    b=ExpandedBuilder(model(root),ExpandedEnv(200,100))
    parent=compute_style(root,{},b.tokens,b.env,b.scope)
    child_style=compute_style(child,parent.values,b.tokens,b.env,b.scope)
    assert child_style.values["color"]["value"]=="#eeeef0", child_style.values
    assert len(child_style.issues)==1, child_style.issues

def check_expanded_root_font_size():
    root=el("root","main",[decl("width",L(2,"rem")),decl("height",L(1,"rem"))])
    document={"rootFontSize":{"value":13,"unit":"px"},"colorScheme":"light"}
    f=frame(root,200,100,document=document)
    bounds=byid(f,"root")
    assert abs(bounds["width"]-26)<=1 and abs(bounds["height"]-13)<=1, bounds
    bare=frame(root,200,100)
    assert any(x.get("property")=="rootFontSize" for x in bare["report"]["unresolved"]), bare["report"]

def check_badges_avoid_text_and_keep_geometry():
    try:
        from PIL import Image
        import io
    except Exception as e:
        raise AssertionError("PIL is required for badge inspection") from e
    unresolved={"kind":"unresolved","text":"color:var(--missing)","reason":"test unresolved"}
    target=el("target","div",[decl("width",L(180)),decl("height",L(36)),decl("marginStart",L(20)),decl("marginTop",L(20)),decl("color",unresolved)],[text("glyphs")])
    root=el("root","main",[decl("width",L(300)),decl("height",L(120)),decl("background",C("#ffffff"))],[target])
    document={"rootFontSize":{"value":16,"unit":"px"},"colorScheme":"light"}
    off=frame(root,300,120,labels=False,document=document)
    on=frame(root,300,120,labels=True,document=document)
    assert off["bounds"]==on["bounds"], {"off":off["bounds"],"on":on["bounds"]}
    im_off=Image.open(io.BytesIO(off["png"])).convert("RGB")
    im_on=Image.open(io.BytesIO(on["png"])).convert("RGB")
    fill=(255,247,237); pts=[]
    for y in range(im_on.height):
        for x in range(im_on.width):
            c=im_on.getpixel((x,y))
            if max(abs(c[i]-fill[i]) for i in range(3))<=2: pts.append((x,y))
    assert pts, "badge fill not found"
    x0,x1=min(x for x,_y in pts),max(x for x,_y in pts)+1
    y0,y1=min(y for _x,y in pts),max(y for _x,y in pts)+1
    dark=0
    for y in range(y0,y1):
        for x in range(x0,x1):
            c=im_off.getpixel((x,y))
            if max(c)<100: dark+=1
    assert dark==0, {"badge":[x0,y0,x1,y1],"coveredDarkPixels":dark}

def main():
    checks=[
        ("maxwidth-control",check_maxwidth_control),
        ("wrapping",check_wrapping),
        ("rtl-logical-edges",check_rtl_logical_edges),
        ("unresolved-policy",check_unresolved_policy),
        ("color-scheme-resolution",check_color_scheme_resolution),
        ("placeholder-unrenderable",check_placeholder_and_unrenderable),
        ("content-height-includes-last-child",check_content_height_includes_last_child),
        ("inherited-unresolved-color-fallback",check_inherited_unresolved_color_fallback),
        ("expanded-root-font-size",check_expanded_root_font_size),
        ("badges-avoid-text-and-keep-geometry",check_badges_avoid_text_and_keep_geometry),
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
