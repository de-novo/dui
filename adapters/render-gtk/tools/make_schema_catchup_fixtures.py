#!/usr/bin/env python3
"""Generate synthetic expanded-model fixtures for the GTK schema-v1 catch-up gate."""
import json
from pathlib import Path

OUT=Path(__file__).resolve().parents[1]/"fixtures"/"schema-catchup"

def L(v,u="px"): return {"kind":"length","value":v,"unit":u}
def K(v): return {"kind":"keyword","value":v}
def N(v): return {"kind":"number","value":v}
def C(v): return {"kind":"color","value":v}
def lit(v): return {"kind":"literal","value":v}
def decl(p,v,when=None):
    d={"property":p,"value":v,"from":{"syntax":"fixture","text":p}}
    if when: d["when"]=when
    return d
def el(id,tag,style=None,children=None,props=None):
    out={"kind":"element","id":"dui-expand/"+id,"tag":tag,"style":style or [],"children":children or []}
    if props is not None: out["props"]=props
    return out
def text(id,value): return {"kind":"text","id":"dui-expand/"+id,"parts":[lit(value)]}
def ph(id,reason,subject): return {"kind":"placeholder","id":"dui-expand/"+id,"reason":reason,"subject":subject}
def model(root):
    return {"schemaVersion":1,"extractor":{"name":"gtk-schema-catchup-fixture","version":"1"},"components":[{"id":"fixture#Component","root":root}],"documentStyle":{"rootFontSize":{"value":16,"unit":"px"},"colorScheme":"light"},"tokens":[]}
def write(name,root,scheme="light"):
    data=model(root)
    data["documentStyle"]["colorScheme"]=scheme
    OUT.mkdir(parents=True,exist_ok=True)
    (OUT/(name+".json")).write_text(json.dumps(data,indent=2)+"\n")

font=[decl("fontFamily",K("monospace")),decl("fontSize",L(13)),decl("lineHeight",L(16))]

write("long-text-wrap",el("root","main",[decl("display",K("flex")),decl("direction",K("column")),decl("width",L(120)),*font],[text("copy","long text "*40)]))

input_box=el("input","input",[decl("boxSizing",K("border-box")),decl("width",L(100,"percent")),decl("height",L(36)),decl("paddingStart",L(12)),decl("paddingEnd",L(12)),decl("borderWidth",L(1)),decl("borderColor",C("#333333")),decl("borderStyle",K("solid")),decl("background",C("#ffffff"))])
select_box=el("select","select",[decl("boxSizing",K("border-box")),decl("width",L(100,"percent")),decl("height",L(36)),decl("marginTop",L(8)),decl("borderWidth",L(1)),decl("borderColor",C("#333333")),decl("borderStyle",K("solid"))],[el("option","option",[],[text("option-text","English")])])
form=el("form","form",[decl("display",K("grid")),decl("width",L(100,"percent")),decl("maxWidth",L(384)),decl("paddingStart",L(32)),decl("paddingEnd",L(32))],[input_box,select_box])
write("maxwidth-form-controls",el("root","main",[decl("display",K("grid")),decl("paddingStart",L(16)),decl("paddingEnd",L(16))],[form]))

unresolved={"kind":"unresolved","text":"color:var(--missing)","reason":"fixture unresolved cascade"}
link=el("link","a",[decl("color",unresolved)],[text("link-text","link")])
target=el("target","div",[decl("width",L(120)),decl("height",L(30)),decl("color",unresolved)],[text("target-text","visible text")])
write("unresolved-cascade-marker",el("root","main",[decl("display",K("flex")),decl("direction",K("column")),*font],[link,target]))

svg=el("icon","svg",props={"viewBox":lit("0 0 24 24"),"width":lit(24),"height":lit(24)},children=[
    el("icon-circle","circle",props={"cx":lit(12),"cy":lit(12),"r":lit(8),"fill":lit("none"),"stroke":lit("currentColor"),"strokeWidth":lit(2)}),
    el("icon-path","path",props={"d":lit("m6 9 6 6 6-6"),"fill":lit("none"),"stroke":lit("currentColor"),"stroke-width":lit(2),"strokeLinecap":lit("round"),"strokeLinejoin":lit("round")}),
    el("icon-line","line",props={"x1":lit(4),"y1":lit(20),"x2":lit(20),"y2":lit(20),"stroke":lit("currentColor"),"stroke-width":lit(1.5)}),
])
write("svg-elements",el("root","main",[decl("display",K("flex")),decl("direction",K("row")),decl("alignItems",K("start")),decl("color",C("#111111")),decl("background",C("#ffffff")),decl("width",L(80)),decl("height",L(40))],[svg]))

grid=el("grid","div",[decl("display",K("grid")),decl("width",L(100)),decl("height",L(40)),decl("justifyItems",K("center")),decl("alignItems",K("end"))],[
    el("grid-default","div",[decl("width",L(10)),decl("height",L(10))]),
    el("grid-self","div",[decl("width",L(10)),decl("height",L(10)),decl("justifySelf",K("end")),decl("alignSelf",K("start"))]),
])
flex=el("flex","div",[decl("display",K("flex")),decl("direction",K("row")),decl("wrap",K("wrap")),decl("width",L(30)),decl("height",L(60)),decl("alignContent",K("spaceBetween"))],[
    el("flex-line-0","div",[decl("width",L(20)),decl("height",L(10))]),
    el("flex-line-1","div",[decl("width",L(20)),decl("height",L(10))]),
])
write("secondary-alignment",el("root","main",[decl("display",K("flex")),decl("direction",K("column"))],[grid,flex]))

fill={"kind":"fillLayers","layers":[
    {"paint":{"kind":"solid","color":"#ff0000"}},
    {"paint":{"kind":"linearGradient","angle":90,"stops":[{"color":"#0000ff80"},{"color":"#0000ff00"}]},"size":{"kind":"explicit","width":L(60),"height":L(80)},"position":{"x":{"alignment":0},"y":{"alignment":0}},"repeat":{"x":"noRepeat","y":"noRepeat"}},
    {"paint":{"kind":"radialGradient","shape":"circle","extent":"farthestSide","center":{"x":{"alignment":0.5},"y":{"alignment":0.5}},"stops":[{"color":"#00ff0080"},{"color":"#00ff0000"}]},"size":{"kind":"explicit","width":L(40),"height":L(40)},"position":{"x":{"alignment":1},"y":{"alignment":1}},"repeat":{"x":"noRepeat","y":"noRepeat"}},
    {"paint":{"kind":"image","reference":{"kind":"external","url":"https://raw.githubusercontent.com/github/explore/main/topics/python/python.png"}},"size":{"kind":"explicit","width":L(16),"height":L(16)},"position":{"x":{"alignment":0.5},"y":{"alignment":0.5}},"repeat":{"x":"noRepeat","y":"noRepeat"}},
]}
write("layered-fills",el("root","main",[decl("width",L(120)),decl("height",L(80)),decl("fillLayers",fill)]))

reason="a long diagnostic reason that stays in the tooltip rather than becoming visible content"
for scheme in ("light","dark"):
    bg=C("#ffffff" if scheme=="light" else "#000000")
    write("placeholder-"+scheme,el("root","main",[decl("display",K("flex")),decl("direction",K("column")),decl("width",L(260)),decl("background",bg)],[ph("placeholder",reason,"package export"),el("after","div",[decl("width",L(20)),decl("height",L(10))])]),scheme)

print(json.dumps({"out":str(OUT),"fixtures":sorted(p.name for p in OUT.glob('*.json'))},indent=2))
