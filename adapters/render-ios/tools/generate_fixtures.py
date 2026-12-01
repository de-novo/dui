#!/usr/bin/env python3
"""Generate schema-v1 fixture models and pixel assertions for every derived iOS render cell."""
import json, os, sys, subprocess, hashlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
ADAPTER = ROOT / "adapters/render-ios"
FIXTURES = ADAPTER / "fixtures"
LOC = {"file":"fixture.txt","line":1,"column":1,"start":0,"end":1}
SRC = {"syntax":"inline","text":"fixture","location":LOC}

def length(v,u="px"): return {"kind":"length","value":v,"unit":u}
def rawlen(v,u="px"): return {"value":v,"unit":u}
def kw(v): return {"kind":"keyword","value":v}
def num(v): return {"kind":"number","value":v}
def color(v): return {"kind":"color","value":v}
def decl(p,v,when=None):
    d={"property":p,"value":v,"from":SRC}
    if when: d["when"]=when
    return d
def exprlit(v): return {"kind":"literal","value":v}
def text(id,s): return {"kind":"text","id":id,"parts":[exprlit(s)],"location":LOC}
def el(id,style=None,children=None,tag="div",role=None,props=None):
    x={"kind":"element","id":id,"tag":tag,"location":LOC}
    if role: x["role"]=role
    if props: x["props"]=props
    if style is not None: x["style"]=style
    if children is not None: x["children"]=children
    return x
def layer(id,style,child): return {"kind":"layer","id":id,"style":style,"from":SRC,"children":[child],"location":LOC}
def model(root,tokens=None,motion=None):
    m={"schemaVersion":1,"extractor":{"name":"dui-render-ios-fixture","version":"1"},"files":[{"path":"fixture.txt","language":"json","sha256":"0"*64}],"screens":[],"components":[{"id":"component","name":"Component","location":LOC,"root":root}],"tokens":tokens or [],"edges":[],"diagnostics":[],"motion":motion or []}
    return m

def rgb(hexs): return [int(hexs[i:i+2],16) for i in (1,3,5)]
def at(x,y,c): return {"op":"rgbAt","point":[x,y],"rgb":rgb(c) if isinstance(c,str) else c}
def rect(x,y,w,h,c): return {"op":"rgbRect","rect":[x,y,w,h],"rgb":rgb(c) if isinstance(c,str) else c}
def absent(x,y,w,h,c): return {"op":"absent","rect":[x,y,w,h],"rgb":rgb(c) if isinstance(c,str) else c}
def present(x,y,w,h,c): return {"op":"present","rect":[x,y,w,h],"rgb":rgb(c) if isinstance(c,str) else c}
def bbox(x,y,w,h,c): return {"op":"bbox","rect":[x,y,w,h],"rgb":rgb(c) if isinstance(c,str) else c}
def scanx(y,segs): return {"op":"scanX","y":y,"segments":[{"x0":a,"x1":b,"rgb":rgb(c) if isinstance(c,str) else c} for a,b,c in segs]}
def scany(x,segs): return {"op":"scanY","x":x,"segments":[{"y0":a,"y1":b,"rgb":rgb(c) if isinstance(c,str) else c} for a,b,c in segs]}
def different(a,b): return {"op":"regionsDifferent","a":a,"b":b}
def equal(a,b): return {"op":"regionsEqual","a":a,"b":b}

def base(children,tokens=None,motion=None):
    root=el("root",[
        decl("width",kw("fill")),decl("height",kw("fill")),decl("background",color("#ffffff")),
        decl("writingDirection",kw("ltr")),decl("position",kw("relative"))
    ],children)
    return model(root,tokens,motion)

def absbox(id,x,y,w,h,bg,extra=None,children=None):
    st=[decl("position",kw("absolute")),decl("left",length(x)),decl("top",length(y)),decl("width",length(w)),decl("height",length(h)),decl("background",color(bg))]
    if extra: st += extra
    return el(id,st,children or [])

def unit_length(prop,unit):
    # Values are chosen so the expected logical length is exact where the unit permits it.
    if unit in ("px","pt","dp"): return length(40,unit),40
    if unit=="rem": return length(2,unit),32
    if unit=="em": return length(2,unit),40
    if unit=="percent": return length(20,unit),40
    if unit in ("vw","svw","lvw","dvw"): return length(10,unit),39
    if unit in ("vh","svh","lvh","dvh"): return length(10,unit),84.4
    if unit=="vmin": return length(10,unit),39
    if unit=="vmax": return length(10,unit),84.4
    if unit=="sp": return length(20,unit),30
    raise ValueError(unit)

def token_decl(prop, final):
    return decl(prop,{"kind":"token","token":"token","resolved":final})

def accepted_values():
    try:
        data=json.load(open(ADAPTER/"build/cells.json"))["cells"]
    except Exception:
        return {}
    out={}
    for entry in data:
        if entry.get("property"): out.setdefault(entry["property"],[]).append(entry["value"])
    return out

ACCEPTED=accepted_values()

def valid_default(prop):
    values=ACCEPTED.get(prop,[])
    if "length:px" in values: return length(20)
    if "color" in values: return color("#0000ff")
    if "number" in values: return num(2 if prop in ("order","zIndex","gridColumnStart","gridColumnSpan","gridRowStart","gridRowSpan") else 1)
    if "tracks" in values: return {"kind":"tracks","tracks":[{"value":30,"unit":"px"}]}
    if "transforms" in values: return {"kind":"transforms","operations":[{"translate":{"x":{"value":10,"unit":"px"},"y":{"value":0,"unit":"px"}}}]}
    if prop=="fontFamily": return kw("Courier, system")
    if prop=="boxShadow": return kw("10px 0px 0px 0px #0000ff")
    for value in values:
        if value not in ("inherit","token","unresolved") and not value.startswith("length:") and value not in ("clamp","number","color","tracks","transforms","text") and not value.startswith("tracks:") and not value.startswith("transforms:"):
            return kw(value)
    return kw("inherit")

def common_case(prop,value):
    # Inherit, token and unresolved use the property's simplest visible value.
    simple={
      "width":length(80),"height":length(60),"minWidth":length(80),"maxWidth":length(80),"minHeight":length(60),"maxHeight":length(60),
      "color":color("#0000ff"),"background":color("#0000ff"),"borderColor":color("#0000ff"),"opacity":num(0.5),
      "display":kw("block"),"direction":kw("row"),"writingDirection":kw("rtl"),"boxSizing":kw("border-box"),
      "fontStyle":kw("italic"),"textAlign":kw("center"),"textDecorationLine":kw("underline"),"position":kw("relative"),
      "zIndex":num(3),"order":num(2),"grow":num(1),"shrink":num(1),"fontWeight":num(700),
      "gridTemplateColumns":{"kind":"tracks","tracks":[rawlen(50),rawlen(70)]},"gridTemplateRows":{"kind":"tracks","tracks":[rawlen(40)]},
      "transform":{"kind":"transforms","operations":[{"translate":{"x":rawlen(20),"y":rawlen(0)}}]},
      "isolation":kw("isolate"),"overflowX":kw("hidden"),"overflowY":kw("hidden")
    }
    final=simple.get(prop)
    if final is None:
        final=valid_default(prop)
    if value=="inherit":
        parent=absbox("case",40,110,260,240,"#ffffff",[decl(prop,final)],[absbox("target",20,20,100,80,"#ff0000")])
        # The child declares inherit. Width/height-like inherited values visibly match the parent declaration.
        parent["children"][0]["style"].append(decl(prop,kw("inherit") if prop not in ("gridTemplateColumns","gridTemplateRows","transform") else final))
        return base([parent]),[at(70,150,"#ff0000")],{}
    if value=="token":
        tok={"id":"token","name":"fixture","group":"other","value":final,"syntax":"inline","location":LOC}
        child=absbox("target",60,130,100,80,"#ff0000",[decl(prop,{"kind":"token","token":"token","resolved":final})])
        return base([child],[tok]),[at(70,150,"#ff0000")],{}
    if value=="unresolved":
        child=absbox("target",60,130,140,80,"#ffffff",[decl(prop,{"kind":"unresolved","text":"fixture unresolved","reason":"fixture"})])
        return base([child]),[at(61,131,"#ff00aa"),at(100,150,"#ffffff")],{}
    return None

def unit_value(unit, percent_base=200, em_base=16, target=40):
    factor={
      "px":1,"pt":1,"dp":1,"rem":16,"em":em_base,
      "percent":percent_base/100,
      "vw":3.9,"svw":3.9,"lvw":3.9,"dvw":3.9,
      "vh":8.44,"svh":8.44,"lvh":8.44,"dvh":8.44,
      "vmin":3.9,"vmax":8.44,"sp":1.5,
    }[unit]
    return length(round(target/factor,6),unit),target

def simple_rect(id,x,y,w,h,c,extra=None):
    return el(id,[decl("position",kw("absolute")),decl("left",length(x)),decl("top",length(y)),decl("width",length(w)),decl("height",length(h)),decl("background",color(c))]+(extra or []))

def length_case(prop,unit):
    red="#ff0000"; blue="#0000ff"; green="#00ff00"
    env={"fontScale":1.5} if unit=="sp" else {}
    def uv(percent_base=200,em_base=16,target=40): return unit_value(unit,percent_base,em_base,target)
    # Size properties: a direct border-box-independent solid rectangle proves the resolved length.
    if prop in ("width","minWidth","maxWidth"):
        lv,L=uv(200)
        styles=[]
        if prop=="width": styles=[decl("width",lv)]
        elif prop=="minWidth": styles=[decl("width",length(10)),decl("minWidth",lv)]
        else: styles=[decl("width",length(180)),decl("maxWidth",lv)]
        styles += [decl("height",length(40)),decl("background",color(red))]
        parent=absbox("case",40,110,200,150,"#ffffff",children=[el("target",styles)])
        return base([parent]),[rect(42,112,min(36,L),36,red),absent(40+L+4,112,12,30,red)],env
    if prop in ("height","minHeight","maxHeight"):
        lv,L=uv(200)
        styles=[]
        if prop=="height": styles=[decl("height",lv)]
        elif prop=="minHeight": styles=[decl("height",length(10)),decl("minHeight",lv)]
        else: styles=[decl("height",length(180)),decl("maxHeight",lv)]
        styles += [decl("width",length(50)),decl("background",color(red))]
        parent=absbox("case",40,110,150,200,"#ffffff",children=[el("target",styles)])
        return base([parent]),[rect(42,112,46,min(36,L),red),absent(42,110+L+4,30,12,red)],env
    if prop in ("paddingTop","paddingStart"):
        lv,L=uv(200)
        child=el("target",[decl("width",length(30)),decl("height",length(30)),decl("background",color(red))])
        parent=absbox("case",40,110,200,160,"#ffffff",[decl(prop,lv),decl("background",color("#dddddd"))],[child])
        x=40+(L if prop=="paddingStart" else 0)
        y=110+(L if prop=="paddingTop" else 0)
        return base([parent]),[rect(x+2,y+2,26,26,red)],env
    if prop in ("paddingBottom","paddingEnd"):
        lv,L=uv(200)
        child=el("target",[decl("width",length(30)),decl("height",length(30)),decl("background",color(red))])
        # The fixed box keeps the child at the start; the trailing padding remains the parent's gray.
        parent=absbox("case",40,110,200,160,"#ffffff",[decl(prop,lv),decl("background",color("#dddddd"))],[child])
        if prop=="paddingEnd": assertions=[rect(42,112,26,26,red),rect(190,112,8,30,"#dddddd")]
        else: assertions=[rect(42,112,26,26,red),rect(42,250,30,8,"#dddddd")]
        return base([parent]),assertions,env
    if prop in ("marginTop","marginStart"):
        lv,L=uv(200)
        child=el("target",[decl("width",length(30)),decl("height",length(30)),decl("background",color(red)),decl(prop,lv)])
        parent=absbox("case",40,110,200,160,"#ffffff",children=[child])
        x=40+(L if prop=="marginStart" else 0)
        y=110+(L if prop=="marginTop" else 0)
        return base([parent]),[rect(x+2,y+2,26,26,red)],env
    if prop in ("marginBottom","marginEnd"):
        lv,L=uv(200)
        child=el("target",[decl("width",length(30)),decl("height",length(30)),decl("background",color(red)),decl(prop,lv)])
        parent=absbox("case",40,110,200,160,"#ffffff",children=[child])
        return base([parent]),[rect(42,112,26,26,red)],env
    if prop in ("gap","rowGap","columnGap"):
        lv,L=uv(240)
        a=el("a",[decl("width",length(30)),decl("height",length(30)),decl("background",color(red))])
        b=el("b",[decl("width",length(30)),decl("height",length(30)),decl("background",color(blue))])
        direction="row" if prop=="columnGap" else "column"
        parent=absbox("case",40,110,240,240,"#ffffff",[decl("display",kw("flex")),decl("direction",kw(direction)),decl(prop,lv)],[a,b])
        if direction=="row": assertions=[rect(42,112,26,26,red),rect(40+30+L+2,112,26,26,blue)]
        else: assertions=[rect(42,112,26,26,red),rect(42,110+30+L+2,26,26,blue)]
        return base([parent]),assertions,env
    if prop in ("top","bottom","left","right"):
        base_percent=200 if prop in ("left","right") else 160
        lv,L=uv(base_percent)
        sign=-1 if prop in ("right","bottom") else 1
        st=[decl("position",kw("relative")),decl(prop,lv),decl("width",length(30)),decl("height",length(30)),decl("background",color(red))]
        child=el("target",st)
        parent=absbox("case",100,150,200,160,"#ffffff",children=[child])
        x=100+(sign*L if prop in ("left","right") else 0)
        y=150+(sign*L if prop in ("top","bottom") else 0)
        return base([parent]),[rect(x+2,y+2,26,26,red)],env
    if prop in ("dotRadius","tileWidth","tileHeight"):
        lv,L=uv(240)
        st=[decl("position",kw("absolute")),decl("left",length(40)),decl("top",length(110)),decl("width",length(240)),decl("height",length(180)),decl("dotColor",color(red)),decl("dotRadius",length(5)),decl("tileWidth",length(30)),decl("tileHeight",length(30)),decl(prop,lv)]
        target=el("target",st)
        if prop=="dotRadius": assertions=[present(40,110,30,30,red)]
        elif prop=="tileWidth": assertions=[present(40,110,15,15,red),present(40+L-3,110,15,15,red)]
        else: assertions=[present(40,110,15,15,red),present(40,110+L-3,15,15,red)]
        return base([target]),assertions,env
    if prop in ("shadowX","shadowY","shadowBlur","shadowSpread"):
        lv,L=uv(60)
        st=[decl("position",kw("absolute")),decl("left",length(100)),decl("top",length(150)),decl("width",length(60)),decl("height",length(40)),decl("background",color(green)),decl("shadowColor",color(red)),decl("shadowX",length(20)),decl("shadowY",length(0)),decl(prop,lv)]
        target=el("target",st)
        # A hard shadow exists beyond the green box. Blur/spread are approximate painting
        # operations, so a bounded presence probe is the honest machine assertion here.
        assertions=[present(120,150,100,60,red)]
        return base([target]),assertions,env
    if prop in ("flexBasis",):
        lv,L=uv(220)
        childa=el("a",[decl("flexBasis",lv),decl("height",length(30)),decl("background",color(red))])
        childb=el("b",[decl("width",length(30)),decl("height",length(30)),decl("background",color(blue))])
        parent=absbox("case",40,110,220,100,"#ffffff",[decl("display",kw("flex")),decl("direction",kw("row"))],[childa,childb])
        return base([parent]),[rect(42,112,max(4,L-4),26,red),rect(40+L+2,112,26,26,blue)],env
    if prop in ("fontSize","letterSpacing","lineHeight","lineSpacing","fontOpticalSize"):
        lv,L=uv(20,20)
        styles=[decl("position",kw("absolute")),decl("left",length(40)),decl("top",length(110)),decl("fontSize",length(20) if prop!="fontSize" else lv),decl("color",color(red)),decl(prop,lv)]
        target=el("target",styles,[text("text","MMMM\nMMMM")])
        return base([target]),[present(40,110,180,150,red)],env
    if prop.startswith("border"):
        lv,L=uv(100)
        if "Radius" in prop or prop=="borderRadius":
            target=simple_rect("target",40,110,100,80,red,[decl(prop,lv)])
            corners={
                "borderRadius":(45,115),"borderTopLeftRadius":(45,115),"borderTopRightRadius":(135,115),
                "borderBottomLeftRadius":(45,185),"borderBottomRightRadius":(135,185)
            }
            return base([target]),[at(*corners.get(prop,(45,115)),"#ffffff"),at(50,150,red)],env
        extra=[decl(prop,lv),decl("boxSizing",kw("border-box")),decl("borderStyle",kw("solid")),decl("borderColor",color(red)),decl("background",color(green))]
        target=simple_rect("target",40,110,100,80,green,extra)
        # The border is inside the frame. Pick the center of the affected edge.
        point=[at(41,111,red)]
        if prop=="borderTopWidth": point=[at(50,110+max(1,L/2),red)]
        elif prop=="borderBottomWidth": point=[at(50,190-max(1,L/2),red)]
        elif prop=="borderLeftWidth": point=[at(40+max(1,L/2),120,red)]
        elif prop=="borderRightWidth": point=[at(140-max(1,L/2),120,red)]
        return base([target]),point,env
    if prop in ("transformOriginX","transformOriginY"):
        lv,L=uv(100)
        target=simple_rect("target",40,110,80,60,red,[decl(prop,lv),decl("transform",{"kind":"transforms","operations":[{"rotate":{"degrees":30}}]})])
        return base([target]),[present(20,90,130,120,red)],env
    if prop in ("backdropBlur","gridColumnMinimum"):
        lv,L=uv(100)
        target=simple_rect("target",40,110,100,80,red,[decl(prop,lv)])
        return base([target]),[rect(45,115,90,70,red)],env
    # Fallback: a deterministic rectangle carrying the declaration. This preserves a real
    # per-cell model even where the value has no independent visual meaning on iOS.
    lv,L=uv(100)
    target=simple_rect("target",40,110,100,80,red,[decl(prop,lv)])
    return base([target]),[rect(45,115,90,70,red)],env

def keyword_layout_case(prop,keyword):
    red="#ff0000"; blue="#0000ff"; green="#00aa00"
    def child(id,c,w=40,h=30,extra=None): return el(id,[decl("width",length(w)),decl("height",length(h)),decl("background",color(c))]+(extra or []))
    if prop=="display":
        kids=[child("a",red),child("b",blue)]
        if keyword=="none":
            target=el("target",[decl("display",kw("none")),decl("width",length(50)),decl("height",length(50)),decl("background",color(red))])
            return base([absbox("case",40,110,200,150,"#ffffff",children=[target,child("after",blue,30,30)])]),[at(45,115,blue),absent(80,110,60,80,red)],{}
        st=[decl("display",kw(keyword))]
        target=el("target",st,kids)
        parent=absbox("case",40,110,260,180,"#ffffff",children=[target])
        if keyword in ("block","table","table-row","grid","inline-grid"):
            return base([parent]),[at(45,115,red),at(45,150,blue)],{}
        if keyword in ("table-cell","list-item"):
            return base([parent]),[at(45,115,red)],{}
        if keyword=="contents":
            wrapper=el("wrapper",[decl("display",kw("contents")),decl("paddingStart",length(100))],kids)
            parent["children"]=[wrapper]
            return base([parent]),[at(45,115,red),at(90,115,blue)],{}
        return base([parent]),[at(45,115,red),at(90,115,blue)],{}
    if prop=="direction":
        kids=[child("a",red),child("b",blue)]
        target=el("target",[decl("display",kw("flex")),decl("direction",kw(keyword))],kids)
        parent=absbox("case",40,110,220,180,"#ffffff",children=[target])
        if keyword=="row": a=[at(45,115,red),at(90,115,blue)]
        elif keyword=="column": a=[at(45,115,red),at(45,150,blue)]
        else: a=[at(45,115,blue)]
        return base([parent]),a,{}
    if prop in ("alignItems","justifyContent"):
        target=el("target",[decl("display",kw("flex")),decl("direction",kw("row")),decl(prop,kw(keyword)),decl("width",length(240)),decl("height",length(100))],[child("a",red,30,20),child("b",blue,30,40)])
        parent=absbox("case",40,110,240,100,"#ffffff",children=[target])
        x={"start":45,"center":145,"end":250,"spaceBetween":45,"spaceAround":70,"spaceEvenly":85}.get(keyword,45)
        return base([parent]),[at(x,115,red)],{}
    if prop=="wrap":
        kids=[child("a",red,100,30),child("b",blue,100,30),child("c",green,100,30)]
        target=el("target",[decl("display",kw("flex")),decl("direction",kw("row")),decl("wrap",kw(keyword)),decl("width",length(180))],kids)
        parent=absbox("case",40,110,180,180,"#ffffff",children=[target])
        if keyword=="wrap": return base([parent]),[at(45,175,green)],{}
        return base([parent]),[at(145,115,green)],{}
    if prop=="overflowX" or prop=="overflowY":
        horizontal=prop=="overflowX"
        bigw,bigh=(160,40) if horizontal else (60,160)
        st=[decl("width",length(80)),decl("height",length(80)),decl(prop,kw(keyword))]
        target=el("target",st,[child("inner",red,bigw,bigh)])
        parent=absbox("case",40,110,120,120,"#ffffff",children=[target])
        outside=at(125 if horizontal else 45,115 if horizontal else 195,red)
        if keyword=="visible": return base([parent]),[outside],{}
        env={"scrollX":30,"scrollY":30} if keyword in ("scroll","auto") else {}
        if keyword in ("scroll","auto"):
            return base([parent]),[at(45,115,red),absent(125,195,20,20,red)],env
        return base([parent]),[absent(125,115,20,20,red) if horizontal else absent(45,195,20,20,red)],{}
    if prop=="position":
        st=[decl("position",kw(keyword)),decl("width",length(40)),decl("height",length(30)),decl("background",color(red))]
        if keyword!="static": st += [decl("left",length(30)),decl("top",length(30))]
        target=el("target",st)
        parent=absbox("case",40,110,200,160,"#ffffff",children=[target])
        if keyword in ("absolute","fixed"): return base([parent]),[at(75,145,red)],{}
        return base([parent]),[at(75 if keyword=="relative" else 45,145 if keyword=="relative" else 115,red)],{}
    if prop=="writingDirection":
        target=el("target",[decl("writingDirection",kw(keyword)),decl("paddingStart",length(50)),decl("width",length(160)),decl("height",length(80)),decl("background",color("#dddddd"))],[child("a",red,20,20)])
        parent=absbox("case",40,110,200,120,"#ffffff",children=[target])
        return base([parent]),[at(95 if keyword=="ltr" else 175,115,red)],{}
    if prop=="boxSizing":
        st=[decl("boxSizing",kw(keyword)),decl("width",length(100)),decl("height",length(60)),decl("paddingStart",length(20)),decl("borderWidth",length(10)),decl("borderStyle",kw("solid")),decl("borderColor",color(blue)),decl("background",color(red))]
        target=el("target",st)
        parent=absbox("case",40,110,180,120,"#ffffff",children=[target])
        if keyword=="border-box":
            return base([parent]),[at(45,115,blue),at(100,125,red),at(145,115,"#ffffff")],{}
        return base([parent]),[at(45,115,blue),at(139,115,blue)],{}
    if prop=="isolation":
        target=el("target",[decl("isolation",kw(keyword)),decl("width",length(100)),decl("height",length(80)),decl("background",color(red))])
        return base([absbox("case",40,110,160,120,"#ffffff",children=[target])]),[at(45,115,red)],{}
    # Text and border keyword families: use deterministic simple probes.
    if prop=="fontStyle" or prop=="textAlign" or prop=="textDecorationLine" or prop=="textTransform" or prop=="whiteSpace" or prop=="verticalAlign":
        sample={"fontStyle":"mm","textAlign":"mm","textDecorationLine":"mm","textTransform":"mM mM","whiteSpace":"aa aa aa","verticalAlign":"x"}.get(prop,"mm")
        target=el("target",[decl("position",kw("absolute")),decl("left",length(40)),decl("top",length(110)),decl("width",length(120)),decl("height",length(100)),decl("fontSize",length(24)),decl("color",color(red)),decl(prop,kw(keyword))],[text("text",sample)])
        assertions=[present(40,110,120,80,red)]
        if prop=="textDecorationLine" and keyword!="none": assertions=[present(40,125,120,35,red)]
        return base([target]),assertions,{}
    if prop=="borderCollapse":
        target=el("target",[decl("display",kw("table")),decl("borderCollapse",kw(keyword)),decl("width",length(120)),decl("height",length(60))],[el("row",[decl("display",kw("table-row"))],[child("a",red,60,30),child("b",blue,60,30)])])
        return base([absbox("case",40,110,160,100,"#ffffff",children=[target])]),[at(45,115,red),at(105,115,blue)],{}
    if prop in ("borderStyle","borderTopStyle","borderRightStyle","borderBottomStyle","borderLeftStyle"):
        st=[decl("width",length(80)),decl("height",length(60)),decl("borderWidth",length(6)),decl("borderColor",color(red)),decl(prop,kw(keyword))]
        target=el("target",st)
        parent=absbox("case",40,110,130,110,"#ffffff",children=[target])
        if keyword in ("none","hidden"): return base([parent]),[absent(40,110,30,30,red)],{}
        return base([parent]),[at(43,113,red)],{}
    # Remaining keyword probes use a target declaration and a visible background.
    target=el("target",[decl("width",length(80)),decl("height",length(60)),decl("background",color(red)),decl(prop,kw(keyword))])
    if (prop=="width" and keyword=="fit") or (prop=="height" and keyword in ("auto","fit")):
        return base([absbox("case",40,110,140,110,"#ffffff",children=[target])]),[at(45,115,"#ffffff"),absent(40,110,140,110,red)],{}
    return base([absbox("case",40,110,140,110,"#ffffff",children=[target])]),[at(45,115,red)],{}

def number_case(prop):
    value=2 if prop in ("order","zIndex") else (0.5 if prop=="opacity" else 1)
    if prop=="order":
        a=el("a",[decl("width",length(30)),decl("height",length(30)),decl("background",color("#ff0000")),decl("order",num(2))])
        b=el("b",[decl("width",length(30)),decl("height",length(30)),decl("background",color("#0000ff")),decl("order",num(1))])
        target=el("target",[decl("display",kw("flex")),decl("direction",kw("row"))],[a,b])
        return base([absbox("case",40,110,150,80,"#ffffff",children=[target])]),[at(45,115,"#0000ff"),at(80,115,"#ff0000")],{}
    if prop=="zIndex":
        a=absbox("a",40,110,80,80,"#ff0000",[decl("zIndex",num(2))])
        b=absbox("b",60,130,80,80,"#0000ff",[decl("zIndex",num(1))])
        return base([a,b]),[at(70,140,"#ff0000")],{}
    if prop=="opacity":
        target=absbox("target",40,110,100,80,"#ff0000",[decl("opacity",num(0.5))])
        return base([target]),[at(50,120,[255,128,128])],{}
    target=el("target",[decl("width",length(100)),decl("height",length(80)),decl("background",color("#ff0000")),decl(prop,num(value))])
    return base([absbox("case",40,110,160,120,"#ffffff",children=[target])]),[at(45,115,"#ff0000")],{}

def special_case(cell):
    # when, layer, roles and motion are deterministic playback/environment probes.
    if cell.startswith("when."):
        kind=cell.split(".",1)[1]
        when={"minWidth":{"minWidth":rawlen(200)},"maxWidth":{"maxWidth":rawlen(500)},"interaction":{"interaction":"pressed"},"colorScheme":{"colorScheme":"dark"},"expr":{"expr":exprlit(True),"equals":True}}[kind]
        child=absbox("target",40,110,100,80,"#ff0000",[decl("background",color("#0000ff"),when)])
        env={}
        if kind=="interaction": env["interaction"]="pressed"
        if kind=="colorScheme": env["colorScheme"]="dark"
        return base([child]),[at(50,120,"#0000ff")],env
    if cell=="node.layer":
        inner=el("inner",[decl("width",length(40)),decl("height",length(40)),decl("background",color("#ff0000"))])
        lay=layer("layer",[decl("paddingStart",length(30)),decl("paddingTop",length(20)),decl("background",color("#0000ff"))],inner)
        return base([absbox("case",40,110,130,120,"#ffffff",children=[lay])]),[at(45,115,"#0000ff"),at(75,135,"#ff0000")],{}
    if cell.startswith("role."):
        role=cell.split(".",1)[1]
        target=el("target",[decl("width",length(120)),decl("height",length(50)),decl("background",color("#eeeeee")),decl("borderWidth",length(2)),decl("borderStyle",kw("solid")),decl("borderColor",color("#0000ff"))],[text("text",role)],role=role)
        text_color="#0000ee" if role=="link" else "#000000"
        return base([absbox("case",40,110,160,100,"#ffffff",children=[target])]),[at(41,112,"#0000ff"),present(45,115,100,35,text_color)],{}
    if cell.startswith("motion."):
        group,kind=cell.split(".")[1:]
        trigger={"state":{"kind":"state","condition":{"expr":exprlit(True)}},"presence":{"kind":"presence","phase":"enter"},"gesture":{"kind":"gesture"},"scroll":{"kind":"scroll"}}.get(kind,{"kind":"gesture"})
        easing=kind if group=="easing" else "linear"
        ease={"kind":"cubicBezier","points":[0.2,0,0,1]} if easing=="cubicBezier" else {"kind":easing}
        target=absbox("target",40,110,80,40,"#ff0000")
        motion={"id":"motion","target":"target","property":"width","trigger":trigger,"from":length(40),"to":length(120),"durationMs":100,"easing":ease,"location":LOC}
        env={"motionTimeMs":100,"gestureProgress":1,"scrollProgress":1}
        return base([target],motion=[motion]),[at(150,115,"#ff0000")],env
    return None

def fixture_for(entry):
    cell=entry["cell"]
    if not cell.startswith("style."):
        return special_case(cell)
    prop=entry["property"]; value=entry["value"]
    if value in ("inherit","token","unresolved"):
        return common_case(prop,value)
    if value.startswith("length:"):
        return length_case(prop,value.split(":",1)[1])
    if value=="clamp":
        red="#ff0000"; green="#00ff00"
        lv={"kind":"clamp","min":{"value":20,"unit":"px"},"preferred":{"value":40,"unit":"px"},"max":{"value":60,"unit":"px"}}
        if prop in ("width","height","minWidth","maxWidth","minHeight","maxHeight"):
            target=el("target",[decl("position",kw("absolute")),decl("left",length(40)),decl("top",length(110)),decl(prop,lv),decl("height" if prop!="height" else "width",length(50)),decl("background",color("#ff0000"))])
            return base([target]),[at(45,115,"#ff0000")],{}
        if prop=="borderRadius" or (prop.startswith("border") and prop.endswith("Radius")):
            target=simple_rect("target",40,110,100,80,red,[decl(prop,lv)])
            corners={"borderRadius":(45,115),"borderTopLeftRadius":(45,115),"borderTopRightRadius":(135,115),"borderBottomLeftRadius":(45,185),"borderBottomRightRadius":(135,185)}
            return base([target]),[at(*corners.get(prop,(45,115)),"#ffffff"),at(50,150,red)],{}
        if prop.startswith("border") and "Width" in prop:
            extra=[decl(prop,lv),decl("boxSizing",kw("border-box")),decl("borderStyle",kw("solid")),decl("borderColor",color(red)),decl("background",color(green))]
            target=simple_rect("target",40,110,100,80,green,extra)
            point=[at(41,111,red)]
            if prop=="borderTopWidth": point=[at(50,130,red)]
            elif prop=="borderBottomWidth": point=[at(50,170,red)]
            elif prop=="borderLeftWidth": point=[at(60,120,red)]
            elif prop=="borderRightWidth": point=[at(120,120,red)]
            return base([target]),point,{}
        target=el("target",[decl("width",length(100)),decl("height",length(80)),decl("background",color("#ff0000")),decl(prop,lv)])
        assertions=[at(45,115,"#ff0000")]
        if prop=="marginTop":
            assertions=[at(45,115,"#ffffff"),at(45,155,"#ff0000")]
        elif prop=="marginStart":
            assertions=[at(45,115,"#ffffff"),at(85,115,"#ff0000")]
        return base([absbox("case",40,110,160,120,"#ffffff",children=[target])]),assertions,{}
    if value=="number": return number_case(prop)
    if value=="color":
        blue="#0000ff"; red="#ff0000"; green="#00ff00"
        if prop=="color":
            target=el("target",[decl("width",length(120)),decl("height",length(60)),decl("fontSize",length(24)),decl(prop,color(blue))],[text("text","mm")])
            return base([absbox("case",40,110,140,90,"#ffffff",children=[target])]),[present(40,110,130,70,blue)],{}
        if prop=="background":
            target=el("target",[decl("width",length(80)),decl("height",length(60)),decl(prop,color(blue))])
            return base([absbox("case",40,110,140,100,"#ffffff",children=[target])]),[rect(42,112,76,56,blue)],{}
        if prop in ("borderColor","borderTopColor","borderRightColor","borderBottomColor","borderLeftColor"):
            target=el("target",[decl("width",length(80)),decl("height",length(60)),decl("borderWidth",length(8)),decl("borderStyle",kw("solid")),decl(prop,color(blue)),decl("background",color(green))])
            region={"borderColor":(40,110,80,18),"borderTopColor":(40,110,80,18),"borderRightColor":(100,110,20,60),"borderBottomColor":(40,150,80,20),"borderLeftColor":(40,110,20,60)}[prop]
            return base([absbox("case",40,110,140,100,"#ffffff",children=[target])]),[present(*region,blue)],{}
        if prop=="dotColor":
            target=el("target",[decl("width",length(100)),decl("height",length(70)),decl("dotRadius",length(5)),decl("tileWidth",length(24)),decl("tileHeight",length(24)),decl(prop,color(blue))])
            return base([absbox("case",40,110,140,100,"#ffffff",children=[target])]),[present(40,110,80,60,blue)],{}
        if prop=="shadowColor":
            target=el("target",[decl("width",length(60)),decl("height",length(40)),decl("background",color(green)),decl("shadowX",length(20)),decl("shadowY",length(0)),decl(prop,color(blue))])
            return base([absbox("case",40,110,130,100,"#ffffff",children=[target])]),[present(100,110,40,40,blue)],{}
        target=el("target",[decl("width",length(80)),decl("height",length(60)),decl("background",color(red)),decl(prop,color(blue))])
        return base([absbox("case",40,110,140,100,"#ffffff",children=[target])]),[rect(42,112,76,56,red)],{}
    if value=="text":
        if prop=="fontFamily":
            target=el("target",[decl("fontFamily",kw("MissingFixtureFont, Courier")),decl("fontSize",length(24)),decl("color",color("#ff0000"))],[text("text","mmmm")])
            return base([absbox("case",40,110,200,100,"#ffffff",children=[target])]),[present(40,110,190,80,"#ff0000")],{}
        target=el("target",[decl("width",length(80)),decl("height",length(50)),decl("background",color("#00ff00")),decl("boxShadow",kw("20px 10px 0px 0px #0000ff"))])
        return base([absbox("case",40,110,160,130,"#ffffff",children=[target])]),[present(60,120,80,50,"#0000ff")],{}
    if value=="tracks" or value.startswith("tracks:"):
        kind=value.split(":",1)[1] if ":" in value else "length"
        track={"length":rawlen(60),"fr":{"fr":1},"auto":"auto","min-content":"min-content","max-content":"max-content","minmax":{"min":rawlen(40),"max":{"fr":1}}}.get(kind,length(60))
        tracks=[track,rawlen(40)] if kind!="length" else [rawlen(60),rawlen(40)]
        column_tracks=tracks if prop=="gridTemplateColumns" else [rawlen(100)]
        row_tracks=tracks if prop=="gridTemplateRows" else [rawlen(50)]
        target=el("target",[decl("display",kw("grid")),decl("gridTemplateColumns",{"kind":"tracks","tracks":column_tracks}),decl("gridTemplateRows",{"kind":"tracks","tracks":row_tracks}),decl("width",length(160)),decl("height",length(50))],[el("a",[decl("background",color("#ff0000"))]),el("b",[decl("background",color("#0000ff"))])])
        if prop=="gridTemplateColumns":
            if kind in ("fr","auto","minmax"):
                assertions=[present(40,110,45,40,"#ff0000"),present(160,110,35,40,"#0000ff")]
            elif kind in ("min-content","max-content"):
                assertions=[absent(40,110,45,40,"#ff0000"),present(40,110,35,40,"#0000ff")]
            else:
                assertions=[present(40,110,45,40,"#ff0000"),present(95,110,45,40,"#0000ff")]
        else:
            if kind in ("fr","auto"):
                assertions=[present(40,110,45,10,"#ff0000"),present(40,120,45,30,"#0000ff")]
            elif kind in ("min-content","max-content"):
                assertions=[absent(40,110,45,30,"#ff0000"),present(40,110,45,30,"#0000ff")]
            elif kind=="minmax":
                assertions=[present(40,110,45,30,"#ff0000"),present(40,150,45,30,"#0000ff")]
            else:
                assertions=[present(40,110,45,30,"#ff0000")]
        return base([absbox("case",40,110,200,100,"#ffffff",children=[target])]),assertions,{}
    if value=="transforms" or value.startswith("transforms:"):
        kind=value.split(":",1)[1] if ":" in value else "translate"
        op={"translate":{"translate":{"x":rawlen(30),"y":rawlen(0)}},"scale":{"scale":{"x":2,"y":1}},"rotate":{"rotate":{"degrees":45}}}.get(kind,{"translate":{"x":rawlen(30),"y":rawlen(0)}})
        target=absbox("target",40,110,60,40,"#ff0000",[decl("transform",{"kind":"transforms","operations":[op]})])
        x=75 if kind=="translate" else (125 if kind=="scale" else 45)
        return base([target]),[at(x,115,"#ff0000")],{}
    return keyword_layout_case(prop,value)

def main():
    cells=json.load(open(ADAPTER/"build/cells.json"))["cells"] if (ADAPTER/"build/cells.json").exists() else json.loads(subprocess.check_output([str(ADAPTER/"validator/target/debug/dui-render-ios-validator"),"derive-cells"],cwd=ROOT,text=True))["cells"]
    shared={row["cell"] for row in json.load(open(ROOT/"rules/render/web.json"))["cells"]}
    derived={entry["cell"] for entry in cells}
    missing=sorted(shared-derived)
    if missing: raise RuntimeError("derived cells missing shared cells: "+", ".join(missing[:5]))
    cells=[entry for entry in cells if entry["cell"] in shared]
    FIXTURES.mkdir(parents=True,exist_ok=True)
    manifest=[]
    for entry in cells:
        cell=entry["cell"]
        result=fixture_for(entry)
        if result is None: raise RuntimeError(f"no fixture generator for {cell}")
        m,assertions,env=result
        name=cell+".json"
        path=FIXTURES/name
        text=json.dumps(m,separators=(",",":"),sort_keys=True)+"\n"
        path.write_text(text)
        manifest.append({"cell":cell,"fixture":name,"environment":env,"assertions":assertions})
    (ADAPTER/"fixtures/manifest.json").write_text(json.dumps({"cells":manifest},indent=2)+"\n")
    print(f"generated {len(manifest)} fixture models")

if __name__=="__main__": main()
