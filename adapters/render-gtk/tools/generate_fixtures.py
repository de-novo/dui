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
    return out

def main():
    FIXTURES.mkdir(parents=True,exist_ok=True)
    cs=cases(); allcells=set(derive_cells()[0]); seen=set()
    for case in cs:
        if case["cell"] not in allcells: raise RuntimeError("unknown "+case["cell"])
        if case["cell"] in seen: raise RuntimeError("duplicate "+case["cell"])
        seen.add(case["cell"])
        path=FIXTURES/encode_cell(case["cell"])
        path.write_text(json.dumps(case["model"],indent=2)+"\n")
        path.with_name(path.stem+".assert.json").write_text(json.dumps({"cell":case["cell"],"mapping":case["mapping"],"assertions":case["assertions"]},indent=2)+"\n")
    print(json.dumps({"generated":len(cs)}))
if __name__=="__main__": main()
