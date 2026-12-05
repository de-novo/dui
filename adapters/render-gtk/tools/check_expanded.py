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
from gtk_expanded import ExpandedBuilder, ExpandedEnv, compute_style, control_role

def L(v,u="px"): return {"kind":"length","value":v,"unit":u}
def K(v): return {"kind":"keyword","value":v}
def N(v): return {"kind":"number","value":v}
def C(v): return {"kind":"color","value":v}
def decl(p,v,when=None):
    d={"property":p,"value":v,"from":{"syntax":"test","text":p}}
    if when: d["when"]=when
    return d
def el(id,tag,style=None,children=None,props=None):
    out={"kind":"element","id":id,"tag":tag,"style":style or [],"children":children or []}
    if props: out["props"]=props
    return out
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


def check_secondary_alignment_contract():
    grid=el("grid","div",[decl("display",K("grid")),decl("width",L(100)),decl("height",L(40)),decl("justifyItems",K("center")),decl("alignItems",K("end"))],[
        el("grid-default","div",[decl("width",L(10)),decl("height",L(10))]),
        el("grid-self","div",[decl("width",L(10)),decl("height",L(10)),decl("justifySelf",K("end")),decl("alignSelf",K("start"))]),
    ])
    flex=el("flex","div",[decl("display",K("flex")),decl("direction",K("row")),decl("wrap",K("wrap")),decl("width",L(30)),decl("height",L(60)),decl("alignContent",K("spaceBetween"))],[
        el("flex-line-0","div",[decl("width",L(20)),decl("height",L(10))]),
        el("flex-line-1","div",[decl("width",L(20)),decl("height",L(10))]),
    ])
    root=el("root","main",[decl("display",K("flex")),decl("direction",K("column"))],[grid,flex])
    f=frame(root,160,140,document={"rootFontSize":{"value":16,"unit":"px"},"colorScheme":"light"})
    gridb=byid(f,"grid"); gd=byid(f,"grid-default"); gs=byid(f,"grid-self")
    flexb=byid(f,"flex"); first=byid(f,"flex-line-0"); second=byid(f,"flex-line-1")
    assert abs((gd["x"]-gridb["x"])-45)<=1, gd
    assert abs((gd["y"]-gridb["y"])-10)<=1, gd
    assert abs((gs["x"]-gridb["x"])-90)<=1, gs
    assert abs((gs["y"]-gridb["y"])-20)<=1, gs
    assert abs(first["y"]-flexb["y"])<=1, first
    assert abs((second["y"]-flexb["y"])-50)<=1, second

def check_svg_icon_strokes():
    svg=el("icon","svg",props={
        "viewBox":{"kind":"literal","value":"0 0 24 24"},
        "width":{"kind":"literal","value":24},"height":{"kind":"literal","value":24},
    },children=[
        el("icon-circle","circle",props={"cx":{"kind":"literal","value":12},"cy":{"kind":"literal","value":12},"r":{"kind":"literal","value":8},"fill":{"kind":"literal","value":"none"},"stroke":{"kind":"literal","value":"currentColor"},"strokeWidth":{"kind":"literal","value":2}}),
        el("icon-path","path",props={"d":{"kind":"literal","value":"m6 9 6 6 6-6"},"fill":{"kind":"literal","value":"none"},"stroke":{"kind":"literal","value":"currentColor"},"stroke-width":{"kind":"literal","value":2},"strokeLinecap":{"kind":"literal","value":"round"},"strokeLinejoin":{"kind":"literal","value":"round"}}),
    ])
    row=el("row","div",[decl("display",K("flex")),decl("direction",K("row")),decl("color",C("#000000")),decl("background",C("#ffffff"))],[svg])
    root=el("root","main",[decl("display",K("flex")),decl("direction",K("column"))],[row])
    f=frame(root,80,60,document={"rootFontSize":{"value":16,"unit":"px"},"colorScheme":"light"})
    icon=byid(f,"icon"); circle=byid(f,"icon-circle"); path=byid(f,"icon-path")
    assert abs(icon["width"]-24)<=1 and abs(icon["height"]-24)<=1, icon
    assert abs(circle["width"]-16)<=1 and abs(path["width"]-12)<=1, {"circle":circle,"path":path}
    from PIL import Image
    import io
    im=Image.open(io.BytesIO(f["png"])).convert("RGB")
    x0=int(icon["x"]); y0=int(icon["y"])
    dark=sum(1 for y in range(y0,y0+24) for x in range(x0,x0+24) if max(im.getpixel((x,y)))<100)
    assert dark>=20, {"darkPixels":dark,"icon":icon}

def check_fill_layers_painter_order_and_fallback():
    fill={"kind":"fillLayers","layers":[
        {"paint":{"kind":"solid","color":"#ff0000"}},
        {"paint":{"kind":"solid","color":"#0000ff80"},"size":{"kind":"explicit","width":L(40),"height":L(60)},"position":{"x":{"alignment":0},"y":{"alignment":0}},"repeat":{"x":"noRepeat","y":"noRepeat"}},
    ]}
    root=el("root","main",[decl("width",L(80)),decl("height",L(60)),decl("fillLayers",fill)])
    f=frame(root,100,80,document={"rootFontSize":{"value":16,"unit":"px"},"colorScheme":"light"})
    assert f["report"]["unrenderable"]==[], f["report"]
    from PIL import Image
    import io
    im=Image.open(io.BytesIO(f["png"])).convert("RGB")
    left=im.getpixel((20,30)); right=im.getpixel((60,30))
    assert abs(left[0]-127)<=4 and left[1]<=4 and abs(left[2]-128)<=4, left
    assert abs(right[0]-255)<=4 and right[1]<=4 and right[2]<=4, right
    unsupported_image={"kind":"fillLayers","layers":[{"paint":{"kind":"image","reference":{"kind":"project","path":"images/missing.png"}}}]}
    bad=el("root","main",[decl("width",L(20)),decl("height",L(20)),decl("fillLayers",unsupported_image)])
    bf=frame(bad,40,40,document={"rootFontSize":{"value":16,"unit":"px"},"colorScheme":"light"})
    assert any(x.get("property")=="fillLayers" for x in bf["report"]["unrenderable"]), bf["report"]

def check_placeholder_subject_scheme_and_geometry():
    reason="a very long diagnostic reason that must not be visible as ordinary placeholder content"
    short={"kind":"placeholder","id":"dui-expand/placeholder-short","reason":reason,"subject":"file"}
    long={"kind":"placeholder","id":"dui-expand/placeholder-long","reason":reason,"subject":"this is a much longer visible subject label"}
    light=el("root","main",[decl("background",C("#ffffff"))],[short])
    document={"rootFontSize":{"value":16,"unit":"px"},"colorScheme":"light"}
    fs=frame(light,260,80,document=document)
    rootlong=el("root","main",[decl("background",C("#ffffff"))],[long])
    fl=frame(rootlong,260,80,document=document)
    from PIL import Image
    import io
    def dark_count(data):
        im=Image.open(io.BytesIO(data)).convert("RGB")
        return sum(1 for y in range(0,35) for x in range(0,180) if max(im.getpixel((x,y)))<120)
    assert dark_count(fs["png"])<dark_count(fl["png"]), {"short":dark_count(fs["png"]),"long":dark_count(fl["png"])}
    dark_model=el("root","main",[decl("background",C("#000000"))],[dict(short)])
    fdark=frame(dark_model,260,80,scheme="dark",document={"rootFontSize":{"value":16,"unit":"px"},"colorScheme":"dark"})
    imlight=Image.open(io.BytesIO(fs["png"])).convert("RGB")
    imdark=Image.open(io.BytesIO(fdark["png"])).convert("RGB")
    # The placeholder fill follows the proven scheme: light is near-white, dark is a low-contrast dark fill.
    def near_count(im,target,tolerance=8):
        return sum(
            1 for y in range(2,32) for x in range(2,180)
            if max(abs(im.getpixel((x,y))[channel]-target[channel]) for channel in range(3))<=tolerance
        )
    assert near_count(imlight,(245,245,245))>100, near_count(imlight,(245,245,245))
    assert near_count(imdark,(38,38,38))>100, near_count(imdark,(38,38,38))

def check_control_appearance_and_text_box_policy():
    def sdecl(prop,value,syntax):
        out=decl(prop,value); out["from"]["syntax"]=syntax; return out
    native_button=el("native-button","button",[
        sdecl("appearance",K("auto"),"userAgent"),
        sdecl("background",C("#eeeeee"),"userAgent"),
        sdecl("borderWidth",L(1),"userAgent"),
    ],[text("native")])
    styled_text=text("styled"); styled_text["id"]="styled-text"
    styled_button=el("styled-button","button",[
        sdecl("appearance",K("auto"),"userAgent"),
        sdecl("background",C("#00000000"),"stylesheet"),
        sdecl("borderWidth",L(1),"stylesheet"),
        sdecl("borderColor",C("#333333"),"stylesheet"),
        sdecl("borderStyle",K("solid"),"stylesheet"),
        sdecl("borderRadius",L(999),"stylesheet"),
        sdecl("paddingStart",L(12),"stylesheet"),
    ],[el("styled-mark","span",[],[text("G")]),styled_text])
    styled_input=el("styled-input","input",[
        sdecl("appearance",K("auto"),"userAgent"),
        sdecl("borderWidth",L(1),"stylesheet"),
        sdecl("borderColor",C("#333333"),"stylesheet"),
        sdecl("borderStyle",K("solid"),"stylesheet"),
    ],props={"value":{"kind":"literal","value":"value"},"aria-label":{"kind":"literal","value":"field"}})
    none_button=el("none-button","button",[sdecl("appearance",K("none"),"stylesheet")],[text("none")])
    styled_select=el("styled-select","select",[
        sdecl("appearance",K("auto"),"userAgent"),sdecl("borderRadius",L(8),"stylesheet"),
    ],[el("styled-option","option",[],[text("one")])])
    root=el("root","main",[decl("width",L(240))],[native_button,styled_button,styled_input,none_button,styled_select])
    gtk_renderer.init_gtk()
    m=model(root); m["documentStyle"]={"rootFontSize":{"value":16,"unit":"px"},"colorScheme":"light"}
    builder=ExpandedBuilder(m,ExpandedEnv(240,200,color_scheme="light"))
    builder.build_canvas()
    from gi.repository import Gtk
    records={r["id"]:r for r in builder.records}
    assert isinstance(records["native-button"]["widget"],Gtk.Button), type(records["native-button"]["widget"])
    assert not isinstance(records["styled-button"]["widget"],Gtk.Button), type(records["styled-button"]["widget"])
    assert not isinstance(records["none-button"]["widget"],Gtk.Button), type(records["none-button"]["widget"])
    assert not isinstance(records["styled-input"]["widget"],Gtk.Entry), type(records["styled-input"]["widget"])
    assert not isinstance(records["styled-select"]["widget"],Gtk.ComboBoxText), type(records["styled-select"]["widget"])
    assert control_role("button",styled_button,builder.scope)==Gtk.AccessibleRole.BUTTON
    assert control_role("input",styled_input,builder.scope)==Gtk.AccessibleRole.TEXT_BOX
    assert control_role("select",styled_select,builder.scope)==Gtk.AccessibleRole.COMBO_BOX
    assert records["styled-button"]["widget"].get_accessible_role()==Gtk.AccessibleRole.BUTTON
    assert records["styled-input"]["widget"].get_accessible_role()==Gtk.AccessibleRole.TEXT_BOX
    assert records["styled-select"]["widget"].get_accessible_role()==Gtk.AccessibleRole.COMBO_BOX
    assert records["styled-button"]["widget"].get_focusable()
    labels=[]
    pending=[records["styled-button"]["widget"]]
    while pending:
        item=pending.pop(0)
        if isinstance(item,Gtk.Label): labels.append(item)
        child=item.get_first_child()
        while child is not None:
            pending.append(child); child=child.get_next_sibling()
    text_widget=next(label for label in labels if label.get_text()=="styled")
    classes=text_widget.get_css_classes()
    rules="\n".join(rule for rule in builder.css if any("."+cls in rule for cls in classes))
    assert "background" not in rules and "border-" not in rules and "padding-" not in rules, rules
    report=builder.report()
    assert not any(x.get("property")=="appearance" for x in report["unrenderable"]+report["unresolved"]), report


def check_css_font_fallback_semantics():
    from pango_measurer import css_font_family_list
    assert css_font_family_list('-apple-system, BlinkMacSystemFont, "Inter", "Segoe UI", system-ui, sans-serif')==[
        "-apple-system","BlinkMacSystemFont","Inter","Segoe UI","sans-serif",
    ]
    assert css_font_family_list('ui-monospace, "SF Mono", "JetBrains Mono", Menlo, Consolas, monospace')==[
        "monospace","SF Mono","JetBrains Mono","Menlo","Consolas",
    ]
    assert css_font_family_list("Arial, sans-serif")==["Arial","sans-serif"]


def check_cjk_emoji_glyph_fallback_measurer_and_painter():
    from pango_measurer import measuring_layout
    from gtk_expanded import paint_text_fragments
    import cairo
    text="한국어 中文 😀"
    style={
        "font":{
            "family":"Dui Missing Family 31e6f42d, system-ui, sans-serif",
            "size":14.0,
            "weight":500.0,
            "italic":False,
            "letterSpacing":0.0,
        },
        "lineHeight":20.0,
        "whiteSpace":"normal",
    }
    measured=measuring_layout(text,style,None)
    measured_count=measured.get_unknown_glyphs_count()
    assert measured_count==0, {"measurerUnknownGlyphs":measured_count}
    surface=cairo.ImageSurface(cairo.FORMAT_ARGB32,240,40)
    cr=cairo.Context(surface)
    fragment={"text":text,"x":0.0,"baseline":24.0,"style":style}
    painted_count=paint_text_fragments(cr,[fragment])
    assert painted_count==0, {"painterUnknownGlyphs":painted_count}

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
        ("secondary-alignment-contract",check_secondary_alignment_contract),
        ("svg-icon-strokes",check_svg_icon_strokes),
        ("fill-layers-painter-order-and-fallback",check_fill_layers_painter_order_and_fallback),
        ("placeholder-subject-scheme-and-geometry",check_placeholder_subject_scheme_and_geometry),
        ("control-appearance-and-text-box-policy",check_control_appearance_and_text_box_policy),
        ("css-font-fallback-semantics",check_css_font_fallback_semantics),
        ("cjk-emoji-glyph-fallback-measurer-and-painter",check_cjk_emoji_glyph_fallback_measurer_and_painter),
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
