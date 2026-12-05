#!/usr/bin/env python3
import json, sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).parent))
from cells import derive_cells, derive_acceptance, encode_cell

ADAPTER=Path(__file__).resolve().parents[1]
FIXTURES=ADAPTER/"fixtures/cells"

VIEWPORTS=[(390,844),(1440,920)]

def loc(): return {"file":"src/App.tsx","line":1,"column":1,"start":0,"end":1}
def decl(p,v,when=None):
    d={"property":p,"value":v,"from":{"syntax":"inline","text":f"{p}: fixture","location":loc()}}
    if when: d["when"]=when
    return d
def length(v,u="px"): return {"kind":"length","value":v,"unit":u}
def clamp(a,b,c): return {"kind":"clamp","min":{"value":a["value"],"unit":a["unit"]},"preferred":{"value":b["value"],"unit":b["unit"]},"max":{"value":c["value"],"unit":c["unit"]}}
def color(v): return {"kind":"color","value":v}
def kw(v): return {"kind":"keyword","value":v}
def el(id,style=None,children=None,role="container"): return {"kind":"element","id":id,"tag":"div","location":loc(),"role":role,"style":style or [],"children":children or []}
def text(id,txt): return {"kind":"text","id":id,"location":loc(),"parts":[{"kind":"literal","value":txt}]}
def model(root,tokens=None,motion=None):
    return {"schemaVersion":1,"extractor":{"name":"dui-render-gtk-cell-fixture","version":"0.2.0"},"files":[{"path":"src/App.tsx","language":"typescript","sha256":"0"*64}],"components":[{"id":"component:App","name":"App","location":loc(),"root":root}],"screens":[{"id":"screen:app","name":"App","component":"component:App","origin":"syntax","location":loc()}],"itemSchemas":[],"tokens":tokens or [],"edges":[],"diagnostics":[],"motion":motion or []}
def sample(x,y,rgb,tol=2): return {"x":round(x),"y":round(y),"rgb":rgb,"tolerance":tol}
def assertion(w,h,samples,inputs=None): return {"width":w,"height":h,"samples":samples,"inputs":inputs or {"fontScale":1.5}}
def exact_rect(x,y,w,h,inside,outside="#ffffff"):
    cx=x+w/2; cy=y+h/2
    return [sample(x-1,cy,outside),sample(x,cy,inside),sample(x+w-1,cy,inside),sample(x+w,cy,outside),sample(cx,y-1,outside),sample(cx,y,inside),sample(cx,y+h-1,inside),sample(cx,y+h,outside)]
def lp(v,vp,base,font_scale=1.5):
    v=dict(v); v.setdefault("kind","length")
    if v["kind"]=="clamp": return min(max(lp(v["preferred"],vp,base,font_scale),lp(v["min"],vp,base,font_scale)),lp(v["max"],vp,base,font_scale))
    n=v["value"]; u=v["unit"]
    if u in ("px","dp"): return n
    if u=="sp": return n*font_scale
    if u in ("rem","em"): return n*16
    if u=="pt": return n*96/72
    if u=="percent": return base*n/100
    if u in ("vw","svw","lvw","dvw"): return vp[0]*n/100
    if u in ("vh","svh","lvh","dvh"): return vp[1]*n/100
    if u=="vmin": return min(vp)*n/100
    if u=="vmax": return max(vp)*n/100
    raise ValueError(u)
def root(children,extra=None):
    return el("node:root",[decl("display",kw("flex")),decl("direction",kw("column")),decl("width",kw("fill")),decl("height",kw("fill"))]+(extra or []),children)
def units(width=True):
    return {"px":length(64),"rem":length(4,"rem"),"em":length(4,"em"),"percent":length(40 if width else 25,"percent"),"pt":length(48,"pt"),"dp":length(64,"dp"),"vw":length(40,"vw"),"vh":length(25,"vh"),"svw":length(40,"svw"),"svh":length(25,"svh"),"lvw":length(40,"lvw"),"lvh":length(25,"lvh"),"dvw":length(40,"dvw"),"dvh":length(25,"dvh"),"vmin":length(40,"vmin"),"vmax":length(25,"vmax"),"sp":length(32,"sp")}

def dimension_cases(p):
    isw=p=="width"; crossp="height" if isw else "width"; cases=[]
    vals=units(isw); vals["clamp"]=clamp(length(20),length(64),length(100))
    for kind,v in vals.items():
        cell=f"style.{p}=length:{v['unit']}" if v["kind"]=="length" else f"style.{p}=clamp"
        target=el("node:target",[decl(p,v),decl(crossp,length(40)),decl("background",color("#123456")),decl("marginStart",length(20)),decl("marginTop",length(20))])
        assertions={}
        for vp in VIEWPORTS:
            measured=lp(v,vp,vp[0] if isw else vp[1])
            if measured!=int(measured): raise ValueError((cell,vp,measured))
            samples=exact_rect(20,20,measured,40,"#123456") if isw else exact_rect(20,20,40,measured,"#123456")
            assertions[f"{vp[0]}x{vp[1]}"]=assertion(*vp,samples)
        cases.append({"cell":cell,"mapping":f"adapter resolves the length in GTK logical pixels and maps {p} in its layout engine","model":model(root([target])),"assertions":assertions})
    return cases

def constraint_cases(p):
    isw=p.endswith("Width"); minimum=p.startswith("min"); base=10 if minimum else 1000; vals=units(isw); vals["clamp"]=clamp(length(20),length(64),length(100)); cases=[]
    for kind,v in vals.items():
        cell=f"style.{p}=length:{v['unit']}" if v["kind"]=="length" else f"style.{p}=clamp"
        cp="width" if isw else "height"; xp="height" if isw else "width"
        target=el("node:target",[decl(cp,length(base)),decl(xp,length(40)),decl(p,v),decl("background",color("#123456")),decl("marginStart",length(20)),decl("marginTop",length(20))])
        assertions={}
        for vp in VIEWPORTS:
            measured=lp(v,vp,vp[0] if isw else vp[1]); measured=max(10,measured) if minimum else min(1000,measured)
            if measured!=int(measured): raise ValueError((cell,vp,measured))
            samples=exact_rect(20,20,measured,40,"#123456") if isw else exact_rect(20,20,40,measured,"#123456")
            assertions[f"{vp[0]}x{vp[1]}"]=assertion(*vp,samples)
        cases.append({"cell":cell,"mapping":f"adapter resolves the length and enforces the {p} constraint in GTK layout","model":model(root([target])),"assertions":assertions})
    return cases

def spacing_values():
    return {"px":length(48),"rem":length(3,"rem"),"em":length(3,"em"),"percent":length(40,"percent"),"pt":length(36,"pt"),"dp":length(48,"dp"),"vw":length(40,"vw"),"vh":length(25,"vh"),"svw":length(40,"svw"),"svh":length(25,"svh"),"lvw":length(40,"lvw"),"lvh":length(25,"lvh"),"dvw":length(40,"dvw"),"dvh":length(25,"dvh"),"vmin":length(40,"vmin"),"vmax":length(25,"vmax"),"sp":length(32,"sp"),"clamp":clamp(length(16),length(48),length(80))}

def pad_cases(p):
    horiz=p in ("paddingStart","paddingEnd"); after=p in ("paddingEnd","paddingBottom"); cases=[]
    for kind,v in spacing_values().items():
        cell=f"style.{p}=length:{v['unit']}" if v['kind']=='length' else f"style.{p}=clamp"
        child=el("node:child",[decl("width",length(20)),decl("height",length(20)),decl("background",color("#123456"))])
        target=el("node:target",[decl("width",kw("fit")),decl("height",kw("fit")),decl(p,v),decl("background",color("#2563eb")),decl("marginStart",length(20)),decl("marginTop",length(20))],[child])
        assertions={}
        for vp in VIEWPORTS:
            pad=lp(v,vp,vp[0]); boundary=20+pad; end=20+20+pad
            if horiz and not after: ss=[sample(19,22,"#ffffff"),sample(20,22,"#2563eb"),sample(boundary-1,22,"#2563eb"),sample(boundary,22,"#123456")]
            elif not after: ss=[sample(22,19,"#ffffff"),sample(22,20,"#2563eb"),sample(22,boundary-1,"#2563eb"),sample(22,boundary,"#123456")]
            elif horiz: ss=[sample(39,22,"#123456"),sample(40,22,"#2563eb"),sample(end-1,22,"#2563eb"),sample(end,22,"#ffffff")]
            else:
                end=20+20+pad
                ss=[sample(22,39,"#123456"),sample(22,40,"#2563eb"),sample(22,end-1,"#2563eb"),sample(22,end,"#ffffff")]
            assertions[f"{vp[0]}x{vp[1]}"]=assertion(*vp,ss)
        cases.append({"cell":cell,"mapping":f"adapter resolves the padding length and applies {p} inside the GTK layout box","model":model(root([target],[decl("alignItems",kw("start"))])),"assertions":assertions})
    return cases

def margin_cases(p):
    horiz=p in ("marginStart","marginEnd"); after=p in ("marginEnd","marginBottom"); cases=[]
    for kind,v in spacing_values().items():
        cell=f"style.{p}=length:{v['unit']}" if v['kind']=='length' else f"style.{p}=clamp"
        target=el("node:target",[decl(p,v),decl("width",length(40)),decl("height",length(30)),decl("background",color("#123456"))])
        sibling=el("node:sibling",[decl("width",length(20)),decl("height",length(20)),decl("background",color("#2563eb"))])
        extra=[decl("paddingStart",length(20)),decl("paddingTop",length(20))]
        if after and horiz: extra.append(decl("direction",kw("row")))
        assertions={}
        for vp in VIEWPORTS:
            m=lp(v,vp,vp[0]-20)
            if not after and horiz: start=20+m; ss=[sample(start-1,22,"#ffffff"),sample(start,22,"#123456")]
            elif not after: start=20+m; ss=[sample(22,start-1,"#ffffff"),sample(22,start,"#123456")]
            elif horiz: start=20+40+m; ss=[sample(59,22,"#123456"),sample(60,22,"#ffffff"),sample(start-1,22,"#ffffff"),sample(start,22,"#2563eb")]
            else: start=20+30+m; ss=[sample(22,49,"#123456"),sample(22,50,"#ffffff"),sample(22,start-1,"#ffffff"),sample(22,start,"#2563eb")]
            assertions[f"{vp[0]}x{vp[1]}"]=assertion(*vp,ss)
        cases.append({"cell":cell,"mapping":f"adapter resolves the margin length and places the GTK layout box using {p}","model":model(root([target,sibling] if after else [target],extra)),"assertions":assertions})
    return cases

def gap_cases(p):
    horiz=p!="rowGap"; cases=[]
    for kind,v in spacing_values().items():
        if not horiz and v.get("unit")=="percent": v=length(25,"percent")
        cell=f"style.{p}=length:{v['unit']}" if v['kind']=='length' else f"style.{p}=clamp"
        first=el("node:first",[decl("width",length(40)),decl("height",length(30)),decl("background",color("#123456"))])
        second=el("node:second",[decl("width",length(20)),decl("height",length(20)),decl("background",color("#2563eb"))])
        extra=[decl("paddingStart",length(20)),decl("paddingTop",length(20)),decl(p,v)]
        if horiz: extra.append(decl("direction",kw("row")))
        assertions={}
        for vp in VIEWPORTS:
            g=lp(v,vp,vp[0]-20 if horiz else vp[1]-20)
            if horiz: ss=[sample(59,22,"#123456"),sample(60,22,"#ffffff"),sample(20+40+g-1,22,"#ffffff"),sample(20+40+g,22,"#2563eb")]
            else: ss=[sample(22,49,"#123456"),sample(22,50,"#ffffff"),sample(22,20+30+g-1,"#ffffff"),sample(22,20+30+g,"#2563eb")]
            assertions[f"{vp[0]}x{vp[1]}"]=assertion(*vp,ss)
        cases.append({"cell":cell,"mapping":f"adapter resolves the gap length and spaces GTK flex children with {p}","model":model(root([first,second],extra)),"assertions":assertions})
    return cases

def border_units():
    return {"px":length(12),"rem":length(.75,"rem"),"em":length(.75,"em"),"pt":length(9,"pt"),"dp":length(12,"dp"),"sp":length(8,"sp"),"clamp":clamp(length(4),length(12),length(20))}

def border_width_cases(p):
    cases=[]; edge={"borderWidth":"top","borderTopWidth":"top","borderRightWidth":"right","borderBottomWidth":"bottom","borderLeftWidth":"left"}[p]
    for kind,v in border_units().items():
        cell=f"style.{p}=length:{v['unit']}" if v['kind']=='length' else f"style.{p}=clamp"
        style=[decl("boxSizing",kw("border-box")),decl("width",length(80)),decl("height",length(60)),decl(p,v),decl("borderColor",color("#123456")),decl("borderStyle",kw("solid")),decl("marginStart",length(20)),decl("marginTop",length(20))]
        target=el("node:target",style); assertions={}
        for vp in VIEWPORTS:
            bw=lp(v,vp,vp[0])
            if bw!=int(bw) or bw<4: raise ValueError((cell,vp,bw))
            if edge=="top": ss=[sample(60,19,"#ffffff"),sample(60,20,"#123456"),sample(60,20+bw-1,"#123456"),sample(60,20+bw,"#ffffff")]
            elif edge=="bottom": ss=[sample(60,80,"#ffffff"),sample(60,79,"#123456"),sample(60,80-bw,"#123456"),sample(60,80-bw-1,"#ffffff")]
            elif edge=="right": ss=[sample(100,50,"#ffffff"),sample(99,50,"#123456"),sample(100-bw,50,"#123456"),sample(100-bw-1,50,"#ffffff")]
            else: ss=[sample(19,50,"#ffffff"),sample(20,50,"#123456"),sample(20+bw-1,50,"#123456"),sample(20+bw,50,"#ffffff")]
            assertions[f"{vp[0]}x{vp[1]}"]=assertion(*vp,ss)
        cases.append({"cell":cell,"mapping":f"adapter resolves the border width length and paints {p} inside the GTK element border box","model":model(root([target])),"assertions":assertions})
    return cases

def border_color_cases():
    out=[]
    for p in ("borderColor","borderTopColor","borderRightColor","borderBottomColor","borderLeftColor"):
        style=[decl("boxSizing",kw("border-box")),decl("width",length(80)),decl("height",length(60)),decl("borderWidth",length(8)),decl("borderStyle",kw("solid")),decl(p,color("#123456")),decl("marginStart",length(20)),decl("marginTop",length(20))]
        xy=(60,23) if p!="borderLeftColor" else (23,50)
        if p=="borderRightColor": xy=(97,50)
        if p=="borderBottomColor": xy=(60,77)
        target=el("node:target",style)
        out.append({"cell":f"style.{p}=color","mapping":f"adapter parses the sRGB value and paints the GTK {p} border edge","model":model(root([target])),"assertions":{f"{w}x{h}":assertion(w,h,[sample(*xy,"#123456")]) for w,h in VIEWPORTS}})
    return out

def radius_cases(p):
    cases=[]; corner={"borderRadius":"tl","borderTopLeftRadius":"tl","borderTopRightRadius":"tr","borderBottomRightRadius":"br","borderBottomLeftRadius":"bl"}[p]
    for kind,v in border_units().items():
        cell=f"style.{p}=length:{v['unit']}" if v['kind']=='length' else f"style.{p}=clamp"
        target=el("node:target",[decl("width",length(120)),decl("height",length(90)),decl("background",color("#123456")),decl(p,v),decl("marginStart",length(20)),decl("marginTop",length(20))])
        assertions={}
        for vp in VIEWPORTS:
            r=lp(v,vp,vp[0])
            if r<10: raise ValueError((cell,vp,r))
            x,y,w,h=20,20,120,90
            if corner=="tl": ss=[sample(x+2,y+2,"#ffffff"),sample(x+r,y+r,"#123456"),sample(x+2,y+r,"#123456"),sample(x+r,y+2,"#123456")]
            elif corner=="tr": ss=[sample(x+w-3,y+2,"#ffffff"),sample(x+w-r,y+r,"#123456"),sample(x+w-3,y+r,"#123456"),sample(x+w-r,y+2,"#123456")]
            elif corner=="br": ss=[sample(x+w-3,y+h-3,"#ffffff"),sample(x+w-r,y+h-r,"#123456"),sample(x+w-3,y+h-r,"#123456"),sample(x+w-r,y+h-3,"#123456")]
            else: ss=[sample(x+2,y+h-3,"#ffffff"),sample(x+r,y+h-r,"#123456"),sample(x+2,y+h-r,"#123456"),sample(x+r,y+h-3,"#123456")]
            assertions[f"{vp[0]}x{vp[1]}"]=assertion(*vp,ss)
        cases.append({"cell":cell,"mapping":f"adapter resolves the radius length and clips/fills the GTK rounded rectangle corner","model":model(root([target])),"assertions":assertions})
    return cases

def color_cases():
    target=el("node:target",[decl("width",length(80)),decl("height",length(60)),decl("background",color("#123456")),decl("marginStart",length(20)),decl("marginTop",length(20))])
    return [{"cell":"style.background=color","mapping":"adapter parses the sRGB color and fills the GTK element background through Cairo/GSK","model":model(root([target])),"assertions":{f"{w}x{h}":assertion(w,h,exact_rect(20,20,80,60,"#123456")) for w,h in VIEWPORTS}}]

def assertion_ex(w,h,samples,present=None,inputs=None):
    out=assertion(w,h,samples,inputs)
    if present: out["present"]=present
    return out

def simple_case(cell,mapping,rootnode,assertions):
    return {"cell":cell,"mapping":mapping,"model":model(rootnode),"assertions":assertions}

def two_children(c1="#123456",c2="#2563eb"):
    return [el("node:first",[decl("width",length(20)),decl("height",length(20)),decl("background",color(c1))]),el("node:second",[decl("width",length(20)),decl("height",length(20)),decl("background",color(c2))])]

def container(style,children):
    return el("node:target",[decl("width",length(160)),decl("height",length(100)),decl("marginStart",length(20)),decl("marginTop",length(20))]+style,children)

def pts(*items):
    return [sample(x,y,c) for x,y,c in items]

def display_cases():
    out=[]
    def add(value,style,expect,extra_model_style=None):
        target=container([decl("display",kw(value))]+style,two_children())
        assertions={f"{w}x{h}":assertion(w,h,pts(*expect)) for w,h in VIEWPORTS}
        out.append(simple_case(f"style.display={value}",f"adapter lays out children with GTK display {value} semantics",root([target]),assertions))
    add("flex",[decl("direction",kw("row"))],[(30,30,"#123456"),(50,30,"#2563eb"),(30,50,"#ffffff")])
    add("block",[],[(30,30,"#123456"),(30,50,"#2563eb"),(50,30,"#ffffff")])
    # grid uses explicit tracks so the two-dimensional placement is observable.
    gridstyle=[decl("gridTemplateColumns",{"kind":"tracks","tracks":[{"value":40,"unit":"px"},{"value":40,"unit":"px"}]})]
    gridkids=two_children(); gridkids[0]["style"][0]["value"]["value"]=40
    target=container([decl("display",kw("grid"))]+gridstyle,gridkids)
    assertions={f"{w}x{h}":assertion(w,h,pts((30,30,"#123456"),(70,30,"#2563eb"),(30,50,"#ffffff"))) for w,h in VIEWPORTS}
    out.append(simple_case("style.display=grid","Gtk.Grid lays out children in native rows and columns",root([target]),assertions))
    # none removes the target box and its children from paint.
    target=container([decl("display",kw("none")),decl("background",color("#123456"))],two_children())
    assertions={f"{w}x{h}":assertion(w,h,pts((30,30,"#ffffff"),(50,30,"#ffffff"),(30,50,"#ffffff"))) for w,h in VIEWPORTS}
    out.append(simple_case("style.display=none","adapter suppresses layout and paint for GTK display none",root([target]),assertions))
    return out

def direction_cases():
    out=[]
    for value,expect in [("row",[(30,30,"#123456"),(50,30,"#2563eb"),(30,50,"#ffffff")]),("column",[(30,30,"#123456"),(30,50,"#2563eb"),(50,30,"#ffffff")])]:
        target=container([decl("display",kw("flex")),decl("direction",kw(value))],two_children())
        assertions={f"{w}x{h}":assertion(w,h,pts(*expect)) for w,h in VIEWPORTS}
        out.append(simple_case(f"style.direction={value}",f"adapter uses the GTK flex {value} main axis",root([target]),assertions))
    # overlay paints both children at the same origin; the larger first box remains visible around the second.
    first=el("node:first",[decl("width",length(40)),decl("height",length(40)),decl("background",color("#123456"))])
    second=el("node:second",[decl("width",length(20)),decl("height",length(20)),decl("background",color("#2563eb"))])
    target=container([decl("direction",kw("overlay"))],[first,second])
    assertions={f"{w}x{h}":assertion(w,h,pts((25,25,"#2563eb"),(55,25,"#123456"),(65,65,"#ffffff"))) for w,h in VIEWPORTS}
    out.append(simple_case("style.direction=overlay","adapter stacks GTK children on the overlay axis in source order",root([target]),assertions))
    return out

def align_cases():
    out=[]
    positions={"start":(30,30),"center":(30,70),"end":(30,110)}
    for value,pos in positions.items():
        child=el("node:child",[decl("width",length(20)),decl("height",length(20)),decl("background",color("#123456"))])
        target=container([decl("display",kw("flex")),decl("direction",kw("row")),decl("alignItems",kw(value))],[child])
        ss=[sample(*pos,"#123456")]
        assertions={f"{w}x{h}":assertion(w,h,ss) for w,h in VIEWPORTS}
        out.append(simple_case(f"style.alignItems={value}",f"adapter aligns the GTK flex child at {value} on the cross axis",root([target]),assertions))
    child=el("node:child",[decl("width",length(20)),decl("background",color("#123456"))])
    target=container([decl("display",kw("flex")),decl("direction",kw("row")),decl("alignItems",kw("stretch"))],[child])
    assertions={f"{w}x{h}":assertion(w,h,pts((30,25,"#123456"),(30,115,"#123456"))) for w,h in VIEWPORTS}
    out.append(simple_case("style.alignItems=stretch","adapter stretches the GTK flex child across the container cross axis",root([target]),assertions))
    return out

def justify_cases():
    expected={
        "start":[(30,30,"#123456"),(50,30,"#2563eb")],
        "center":[(90,30,"#123456"),(110,30,"#2563eb")],
        "end":[(150,30,"#123456"),(170,30,"#2563eb")],
        "spaceBetween":[(30,30,"#123456"),(170,30,"#2563eb")],
        "spaceAround":[(60,30,"#123456"),(140,30,"#2563eb")],
        "spaceEvenly":[(70,30,"#123456"),(130,30,"#2563eb")],
    }
    out=[]
    for value,ss in expected.items():
        target=container([decl("display",kw("flex")),decl("direction",kw("row")),decl("justifyContent",kw(value))],two_children())
        assertions={f"{w}x{h}":assertion(w,h,pts(*ss)) for w,h in VIEWPORTS}
        out.append(simple_case(f"style.justifyContent={value}",f"adapter distributes GTK flex main-axis free space with {value}",root([target]),assertions))
    return out

def flex_behavior_cases():
    out=[]
    # wrap versus nowrap
    wide=lambda n,c: el(n,[decl("width",length(40)),decl("height",length(20)),decl("background",color(c))])
    value,expect="nowrap",[(25,25,"#123456"),(65,25,"#2563eb")]
    target=container([decl("display",kw("flex")),decl("direction",kw("row")),decl("wrap",kw(value)),decl("width",length(60))],[wide("node:first","#123456"),wide("node:second","#2563eb")])
    assertions={f"{w}x{h}":assertion(w,h,pts(*expect)) for w,h in VIEWPORTS}
    out.append(simple_case(f"style.wrap={value}",f"adapter applies GTK flex line wrapping mode {value}",root([target]),assertions))
    # order integer
    first=el("node:first",[decl("width",length(20)),decl("height",length(20)),decl("background",color("#123456")),decl("order",{"kind":"number","value":1})])
    second=el("node:second",[decl("width",length(20)),decl("height",length(20)),decl("background",color("#2563eb"))])
    target=container([decl("display",kw("flex")),decl("direction",kw("row"))],[first,second])
    assertions={f"{w}x{h}":assertion(w,h,pts((30,30,"#2563eb"),(50,30,"#123456"))) for w,h in VIEWPORTS}
    out.append(simple_case("style.order=number","adapter sorts GTK flex children by the integer order value",root([target]),assertions))
    # grow
    first=el("node:first",[decl("width",length(20)),decl("height",length(20)),decl("grow",{"kind":"number","value":1}),decl("background",color("#123456"))])
    second=el("node:second",[decl("width",length(20)),decl("height",length(20)),decl("background",color("#2563eb"))])
    target=container([decl("display",kw("flex")),decl("direction",kw("row")),decl("width",length(120))],[first,second])
    assertions={f"{w}x{h}":assertion(w,h,pts((110,30,"#123456"),(130,30,"#2563eb"))) for w,h in VIEWPORTS}
    out.append(simple_case("style.grow=number","adapter distributes positive GTK flex free space by the grow factor",root([target]),assertions))
    return out

def flex_basis_cases():
    out=[]
    vals={"px":length(64),"rem":length(4,"rem"),"em":length(4,"em"),"percent":length(40,"percent"),"pt":length(48,"pt"),"dp":length(64,"dp"),"vw":length(10,"vw"),"vh":length(25,"vh"),"svw":length(10,"svw"),"svh":length(25,"svh"),"lvw":length(10,"lvw"),"lvh":length(25,"lvh"),"dvw":length(10,"dvw"),"dvh":length(25,"dvh"),"vmin":length(10,"vmin"),"vmax":length(25,"vmax"),"sp":length(32,"sp"),"clamp":clamp(length(20),length(64),length(100))}
    for kind,v in vals.items():
        cell=f"style.flexBasis=length:{v['unit']}" if v["kind"]=="length" else "style.flexBasis=clamp"
        child=el("node:child",[decl("flexBasis",v),decl("height",length(20)),decl("background",color("#123456"))])
        target=container([decl("display",kw("flex")),decl("direction",kw("row")),decl("width",length(370))],[child])
        assertions={}
        for vp in VIEWPORTS:
            bw=lp(v,vp,370)
            if bw!=int(bw): raise ValueError((cell,vp,bw))
            assertions[f"{vp[0]}x{vp[1]}"]=assertion(*vp,exact_rect(20,20,bw,20,"#123456"))
        out.append(simple_case(cell,"adapter resolves flexBasis as the initial GTK flex main size",root([target]),assertions))
    # auto follows the declared width; content/fit keywords use the intrinsic content width.
    for value,expected,extra in [("auto",50,[decl("width",length(50))]),("content",32,[]),("min-content",32,[]),("max-content",32,[]),("fit-content",32,[])]:
        inner=el("node:inner",[decl("width",length(32)),decl("height",length(20)),decl("background",color("#2563eb"))])
        child=el("node:child",[decl("flexBasis",kw(value)),decl("height",length(20))]+extra,[] if value=="auto" else [inner])
        if value=="auto": child["style"].append(decl("background",color("#123456")))
        target=container([decl("display",kw("flex")),decl("direction",kw("row"))],[child])
        c="#123456" if value=="auto" else "#2563eb"
        assertions={f"{w}x{h}":assertion(w,h,exact_rect(20,20,expected,20,c)) for w,h in VIEWPORTS}
        out.append(simple_case(f"style.flexBasis={value}",f"adapter implements GTK flexBasis {value}",root([target]),assertions))
    return out

def opacity_color_cases():
    out=[]
    target=el("node:target",[decl("width",length(40)),decl("height",length(40)),decl("background",color("#ff0000")),decl("opacity",{"kind":"number","value":0.5}),decl("marginStart",length(20)),decl("marginTop",length(20))])
    assertions={f"{w}x{h}":assertion(w,h,[sample(40,40,"#ff8080",2)]) for w,h in VIEWPORTS}
    out.append(simple_case("style.opacity=number","adapter composites the whole GTK element at the numeric opacity over the white page",root([target]),assertions))
    txt=text("node:text","█")
    target=el("node:target",[decl("fontSize",length(40)),decl("color",color("#123456")),decl("width",length(80)),decl("height",length(60)),decl("marginStart",length(20)),decl("marginTop",length(20))],[txt])
    assertions={f"{w}x{h}":assertion_ex(w,h,[],[{"x":20,"y":20,"width":70,"height":55,"rgb":"#123456","tolerance":2}]) for w,h in VIEWPORTS}
    out.append(simple_case("style.color=color","adapter paints GTK/Pango text with the sRGB foreground color",root([target]),assertions))
    return out

def text_box(id,txt,style,mt):
    return el(id,[decl("width",length(160)),decl("height",length(50)),decl("marginStart",length(20)),decl("marginTop",length(mt))]+style,[text(id+"/text",txt)])

def region(x,y,w=140,h=65): return {"x":x,"y":y,"width":w,"height":h}
def text_eq_asserts(extra=None):
    out={}
    for w,h in VIEWPORTS:
        d=assertion(w,h,[])
        d["inkEqual"]=[{"target":region(20,20),"reference":region(20,170),"tolerance":2}]
        if extra: d.update(extra if isinstance(extra,dict) else {})
        out[f"{w}x{h}"]=d
    return out

def font_size_cases():
    vals=[("px",length(32),32),("rem",length(2,"rem"),32),("em",length(2,"em"),32),("percent",length(200,"percent"),32),("pt",length(24,"pt"),32),("dp",length(32,"dp"),32),("sp",length(16,"sp"),24)]
    out=[]
    for unit,v,expected in vals:
        target=text_box("node:target","Ag", [decl("fontSize",v)],20)
        control=text_box("node:control","Ag", [decl("fontSize",length(expected))],80)
        cell=f"style.fontSize=length:{unit}"
        out.append(simple_case(cell,"adapter resolves the font size length and passes the resulting point size to Pango",root([target,control]),text_eq_asserts()))
    v=clamp(length(16),length(32),length(48))
    target=text_box("node:target","Ag",[decl("fontSize",v)],20); control=text_box("node:control","Ag",[decl("fontSize",length(32))],80)
    out.append(simple_case("style.fontSize=clamp","adapter evaluates the font size clamp before creating the Pango font description",root([target,control]),text_eq_asserts()))
    return out

def text_transform_cases():
    out=[]
    for value,source,expected in [("uppercase","ab cd","AB CD"),("lowercase","AB CD","ab cd"),("capitalize","hello world","Hello World"),("none","MiXeD","MiXeD")]:
        target=text_box("node:target",source,[decl("fontSize",length(24)),decl("textTransform",kw(value))],20)
        control=text_box("node:control",expected,[decl("fontSize",length(24))],80)
        out.append(simple_case(f"style.textTransform={value}",f"adapter applies GTK/Pango text case transform {value} before shaping",root([target,control]),text_eq_asserts()))
    return out

def font_family_case():
    target=text_box("node:target","Ag",[decl("fontSize",length(24)),decl("fontFamily",kw("DefinitelyMissingFixtureFont, serif"))],20)
    control=text_box("node:control","Ag",[decl("fontSize",length(24)),decl("fontFamily",kw("serif"))],80)
    return [simple_case("style.fontFamily=text","adapter walks the font family fallback text and uses the first available GTK/Pango family",root([target,control]),text_eq_asserts())]

def letter_spacing_cases():
    vals=[("px",length(8),8),("rem",length(.5,"rem"),8),("em",length(.5,"em"),12),("pt",length(6,"pt"),8),("dp",length(8,"dp"),8),("sp",length(16/3,"sp"),8)]
    out=[]
    for unit,v,expected in vals:
        target=text_box("node:target","AA",[decl("fontSize",length(24)),decl("letterSpacing",v)],20)
        control=text_box("node:control","AA",[decl("fontSize",length(24))],80)
        assertions={}
        for w,h in VIEWPORTS:
            d=assertion(w,h,[])
            d["inkWidthDiff"]=[{"target":region(20,20),"reference":region(20,170),"expected":expected,"tolerance":2}]
            assertions[f"{w}x{h}"]=d
        out.append(simple_case(f"style.letterSpacing=length:{unit}","adapter resolves letter spacing and passes it to Pango letter-spacing attributes",root([target,control]),assertions))
    v=clamp(length(2),length(8),length(12))
    target=text_box("node:target","AA",[decl("fontSize",length(24)),decl("letterSpacing",v)],20); control=text_box("node:control","AA",[decl("fontSize",length(24))],80)
    assertions={}
    for w,h in VIEWPORTS:
        d=assertion(w,h,[]); d["inkWidthDiff"]=[{"target":region(20,20),"reference":region(20,170),"expected":8,"tolerance":2}]; assertions[f"{w}x{h}"]=d
    out.append(simple_case("style.letterSpacing=clamp","adapter evaluates the letter-spacing clamp before shaping text",root([target,control]),assertions))
    return out

def text_alignment_cases():
    out=[]
    common=[decl("fontSize",length(24)),decl("writingDirection",kw("rtl"))]
    specs=[("start",{"maxX":178}),("end",{"minX":22}),("left",{"minX":22}),("right",{"maxX":178})]
    for value,stat in specs:
        target=text_box("node:target","Ag",common+[decl("textAlign",kw(value))],20)
        assertions={}
        for w,h in VIEWPORTS:
            d=assertion(w,h,[]); d["ink"]=[dict(region=region(20,20,160,65),tolerance=4,**stat)]; assertions[f"{w}x{h}"]=d
        out.append(simple_case(f"style.textAlign={value}",f"adapter maps textAlign {value} to the correct physical Pango alignment in the RTL fixture",root([target]),assertions))
    target=text_box("node:target","Ag",[decl("fontSize",length(24)),decl("textAlign",kw("center"))],20)
    assertions={}
    for w,h in VIEWPORTS:
        d=assertion(w,h,[]); d["ink"]=[{"region":region(20,20,160,65),"tolerance":5,"minX":55,"maxX":125}]; assertions[f"{w}x{h}"]=d
    out.append(simple_case("style.textAlign=center","adapter centers the GTK/Pango line inside the element inline box",root([target]),assertions))
    return out

def font_weight_style_cases():
    out=[]
    target=text_box("node:target","Ag",[decl("fontSize",length(24)),decl("fontWeight",{"kind":"number","value":700})],20)
    control=text_box("node:control","Ag",[decl("fontSize",length(24)),decl("fontWeight",{"kind":"number","value":400})],80)
    assertions={}
    for w,h in VIEWPORTS:
        d=assertion(w,h,[]); d["inkCountRatio"]=[{"target":region(20,20),"reference":region(20,170),"min":1.05}]; d["regionsDiffer"]=[{"target":region(20,20),"reference":region(20,170),"tolerance":2,"minDiffPixels":10}]; assertions[f"{w}x{h}"]=d
    out.append(simple_case("style.fontWeight=number","adapter maps the numeric weight into the Pango font description and produces heavier ink",root([target,control]),assertions))
    target=text_box("node:target","Ag",[decl("fontSize",length(24)),decl("fontStyle",kw("italic"))],20)
    control=text_box("node:control","Ag",[decl("fontSize",length(24)),decl("fontStyle",kw("normal"))],80)
    assertions={}
    for w,h in VIEWPORTS:
        d=assertion(w,h,[]); d["regionsDiffer"]=[{"target":region(20,20),"reference":region(20,170),"tolerance":2,"minDiffPixels":10}]; assertions[f"{w}x{h}"]=d
    out.append(simple_case("style.fontStyle=italic","adapter selects the italic Pango style instead of the upright face",root([target,control]),assertions))
    return out

def cases():
    out=[]
    for p in ("width","height"): out+=dimension_cases(p)
    for p in ("minWidth","maxWidth","minHeight","maxHeight"): out+=constraint_cases(p)
    for p in ("paddingTop","paddingBottom","paddingStart","paddingEnd"): out+=pad_cases(p)
    for p in ("marginTop","marginBottom","marginStart","marginEnd"): out+=margin_cases(p)
    for p in ("gap","rowGap","columnGap"): out+=gap_cases(p)
    for p in ("borderWidth","borderTopWidth","borderRightWidth","borderBottomWidth","borderLeftWidth"): out+=border_width_cases(p)
    for p in ("borderRadius","borderTopLeftRadius","borderTopRightRadius","borderBottomRightRadius","borderBottomLeftRadius"): out+=radius_cases(p)
    out+=border_color_cases()
    out+=color_cases()
    out+=display_cases()
    out+=direction_cases()
    out+=align_cases()
    out+=justify_cases()
    out+=flex_behavior_cases()
    out+=flex_basis_cases()
    out+=opacity_color_cases()
    return out

def native_mapping(cell, original):
    prop=cell.split("=",1)[0]
    unit_note="The adapter resolves source-model units to GTK logical pixels; GTK widget layout produces geometry."
    if prop in ("style.maxWidth","style.maxHeight"):
        what="max-width constraint" if prop=="style.maxWidth" else "max-height constraint"
        missing="max-width" if prop=="style.maxWidth" else "max-height"
        return f"custom adapter layout: {what}, because GTK 4 has no native API for {missing}; a documented custom Gtk.LayoutManager caps only that axis while Gtk.Widget and Gtk.Box perform the remaining layout. {unit_note}"
    if prop in ("style.width","style.height"):
        name="width-request" if prop=="style.width" else "height-request"
        return f"GTK 4 native layout: Gtk.Widget.{name} receives the resolved size and Gtk.Box allocates the widget. {unit_note} GTK CSS paints the fixture background."
    if prop in ("style.minWidth","style.minHeight"):
        name="min-width" if prop=="style.minWidth" else "min-height"
        return f"GTK 4 native layout: Gtk.CssProvider applies the GTK CSS {name} property and Gtk.Box allocates the widget. {unit_note} GTK CSS paints the fixture background."
    if prop.startswith("style.padding"):
        return f"GTK 4 native layout: Gtk.CssProvider applies GTK CSS padding and Gtk.Box positions the child inside the padding. {unit_note}"
    if prop.startswith("style.margin"):
        side={"style.marginTop":"margin-top","style.marginBottom":"margin-bottom","style.marginStart":"margin-start","style.marginEnd":"margin-end"}.get(prop,"margins")
        return f"GTK 4 native layout: Gtk.Widget.{side} is set numerically and Gtk.Box allocates the widget with that margin. {unit_note}"
    if prop in ("style.gap","style.rowGap","style.columnGap"):
        return f"GTK 4 native layout: Gtk.Box.spacing receives the resolved numeric gap and Gtk.Box performs child spacing. {unit_note}"
    if prop.startswith("style.border"):
        return f"GTK 4 native painting/layout: Gtk.CssProvider applies GTK CSS border width, color, style, and border-radius; Gtk.Widget size requests and Gtk.Box produce the frame. {unit_note}"
    if prop=="style.background":
        return "GTK 4 native painting: Gtk.CssProvider applies the GTK CSS background-color; Gtk.Widget size requests and Gtk.Box produce the frame."
    if prop=="style.color":
        return "GTK 4 native text painting: Gtk.CssProvider applies GTK CSS color and Gtk.Label/Pango shapes and paints the text; Gtk.Box produces the containing geometry."
    if prop=="style.opacity":
        return "GTK 4 native rendering: Gtk.Widget.opacity is set numerically and GTK/GSK composites the widget; Gtk.Box produces the geometry."
    if prop=="style.display":
        value=cell.split("=",1)[1]
        if value=="grid": return "GTK 4 native layout: Gtk.Grid.attach lays out children in rows and columns; Gtk.Widget size requests provide child sizes."
        if value=="none": return "GTK 4 native layout: Gtk.Widget.visible=false removes the element from layout and painting inside a Gtk.Box parent."
        return "GTK 4 native layout: the display value is represented by a vertical or horizontal Gtk.Box and native child allocation."
    if prop=="style.direction":
        value=cell.split("=",1)[1]
        if value=="overlay": return "GTK 4 native layout: Gtk.Overlay.set_child and Gtk.Overlay.add_overlay stack children in source order."
        orient="Gtk.Orientation.HORIZONTAL" if value=="row" else "Gtk.Orientation.VERTICAL"
        return f"GTK 4 native layout: Gtk.Box orientation is {orient} and Gtk.Box allocates children in that axis."
    if prop=="style.alignItems":
        return "GTK 4 native layout: Gtk.Widget.halign/valign maps the cross-axis alignment and Gtk.Box allocates the child."
    if prop=="style.justifyContent":
        return "GTK 4 native layout: zero-size expanding Gtk.Box spacer widgets distribute free space inside Gtk.Box; GTK performs all measurement and allocation."
    if prop=="style.wrap":
        return "GTK 4 native layout: Gtk.Box keeps children on one line for nowrap and allocates them in source order."
    if prop=="style.order":
        return "GTK 4 native layout: child insertion order in Gtk.Box follows the numeric order value; Gtk.Box performs all geometry."
    if prop=="style.grow":
        return "GTK 4 native layout: Gtk.Widget.hexpand/vexpand and Align.FILL let Gtk.Box distribute positive free space in the main axis."
    if prop=="style.flexBasis":
        value=cell.split("=",1)[1]
        if value in ("auto","content","min-content","max-content","fit-content"):
            return "GTK 4 native layout: GTK natural content measurement or Gtk.Widget width-request represents the static flex basis in this no-grow/no-shrink proof; Gtk.Box performs allocation."
        return f"GTK 4 native layout: the resolved static flex basis is fed to Gtk.Widget.width-request and Gtk.Box allocates it. {unit_note}"
    return "GTK 4 native layout: Gtk widget properties, Gtk.Box/Grid/Overlay layout, and GTK CSS produce geometry and painting. "+unit_note

def main():
    FIXTURES.mkdir(parents=True,exist_ok=True)
    cs=cases(); allcells=set(derive_cells()[0]); seen=set()
    for case in cs:
        if case["cell"] not in allcells: raise RuntimeError("unknown "+case["cell"])
        if case["cell"] in seen: raise RuntimeError("duplicate "+case["cell"])
        seen.add(case["cell"])
        case["mapping"]=native_mapping(case["cell"],case["mapping"])
        path=FIXTURES/encode_cell(case["cell"])
        path.write_text(json.dumps(case["model"],indent=2)+"\n")
        path.with_name(path.stem+".assert.json").write_text(json.dumps({"cell":case["cell"],"mapping":case["mapping"],"assertions":case["assertions"]},indent=2)+"\n")
    print(json.dumps({"generated":len(cs)}))
if __name__=="__main__": main()
