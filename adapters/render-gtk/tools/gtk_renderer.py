import math, re, html
from dataclasses import dataclass, field

import cairo
import gi
gi.require_version("Gtk", "4.0")
gi.require_version("Gsk", "4.0")
from gi.repository import Gtk, Gsk, Gdk, Graphene, Pango, PangoCairo

INHERITED = {
    "color", "fontFamily", "fontSize", "fontWeight", "fontStyle", "lineHeight",
    "letterSpacing", "textAlign", "textTransform", "whiteSpace", "writingDirection",
    "fontOpticalSize", "lineSpacing", "borderCollapse"
}
TEXT_PROPS = INHERITED | {"textDecorationLine", "verticalAlign"}

@dataclass
class Env:
    width: float
    height: float
    font_scale: float = 1.0
    scale: float = 1.0
    interaction: str | None = None
    color_scheme: str = "light"
    trigger_active: bool = True
    motion_time: float = 0.0
    motion_progress: float = 0.0
    scroll_x: float = 0.0
    scroll_y: float = 0.0
    inputs: dict = field(default_factory=dict)

@dataclass
class Frame:
    node: dict
    style: dict
    x: float
    y: float
    width: float
    height: float
    content_x: float
    content_y: float
    content_width: float
    content_height: float
    children: list = field(default_factory=list)
    text: str | None = None
    placeholder: list = field(default_factory=list)
    order: int = 0

    @property
    def right(self): return self.x + self.width
    @property
    def bottom(self): return self.y + self.height

def length(value=0.0, unit="px"): return {"kind":"length","value":value,"unit":unit}
def number(value): return {"kind":"number","value":value}
def keyword(value): return {"kind":"keyword","value":value}
def color(value): return {"kind":"color","value":value}

def parse_color(value, default=(0,0,0,1)):
    if not isinstance(value, str) or not value.startswith("#") or len(value) not in (7,9): return default
    r=int(value[1:3],16)/255; g=int(value[3:5],16)/255; b=int(value[5:7],16)/255
    a=int(value[7:9],16)/255 if len(value)==9 else 1.0
    return r,g,b,a

def mix(c, amount, target):
    return tuple(min(1,max(0,c[i]+(target-c[i])*amount)) if i<3 else c[i] for i in range(4))

def resolve_len(v, env, base=0.0, font_size=16.0, root_font=16.0):
    if v is None: return None
    if isinstance(v, (int,float)): return float(v)
    if v.get("kind") == "clamp":
        lo=resolve_len(v["min"],env,base,font_size,root_font); pref=resolve_len(v["preferred"],env,base,font_size,root_font); hi=resolve_len(v["max"],env,base,font_size,root_font)
        return min(max(pref,lo),hi)
    if v.get("kind") not in ("length",None): return None
    if "value" not in v or "unit" not in v: return None
    n=float(v.get("value",0)); unit=v.get("unit","px")
    if unit in ("px","dp"): return n
    if unit=="sp": return n*env.font_scale
    if unit=="pt": return n*96/72
    if unit=="rem": return n*root_font
    if unit=="em": return n*font_size
    if unit=="percent": return base*n/100
    if unit in ("vw","svw","lvw","dvw"): return env.width*n/100
    if unit in ("vh","svh","lvh","dvh"): return env.height*n/100
    if unit=="vmin": return min(env.width,env.height)*n/100
    if unit=="vmax": return max(env.width,env.height)*n/100
    return n

def is_final(v): return isinstance(v,dict) and v.get("kind") in ("length","clamp","color","number","keyword","tracks","transforms")

def resolve_token(v, tokens, depth=0):
    if depth > 20: return {"kind":"unresolved","text":"token cycle","reason":"token cycle"}
    if not isinstance(v,dict): return v
    if v.get("kind") != "token": return v
    if is_final(v.get("resolved")): return v["resolved"]
    target=tokens.get(v.get("token"),{}).get("value")
    if target is not None: return resolve_token(target,tokens,depth+1)
    return {"kind":"unresolved","text":v.get("token","token"),"reason":"unresolved token"}

def truthy(expr, inputs):
    if not isinstance(expr,dict): return bool(expr)
    k=expr.get("kind")
    if k=="literal": return bool(expr.get("value"))
    if k=="undefined": return False
    if k=="unary" and expr.get("operator")=="!": return not truthy(expr.get("value"),inputs)
    if k=="slot":
        key=expr.get("slot","")+("."+".".join(expr.get("path",[])) if expr.get("path") else "")
        return bool(inputs.get("slots",{}).get(key, inputs.get("slots",{}).get(expr.get("slot"))))
    if k=="binary":
        op=expr.get("operator"); a=truthy(expr.get("left"),inputs); b=truthy(expr.get("right"),inputs)
        if op=="&&": return a and b
        if op=="||": return a or b
        if op in ("==","==="): return a==b
        if op in ("!=","!=="): return a!=b
        try:
            av=float(expr.get("left",{}).get("value")); bv=float(expr.get("right",{}).get("value"))
            return {"<":av<bv,"<=":av<=bv,">":av>bv,">=":av>=bv}.get(op,False)
        except Exception: return False
    return bool(inputs.get("expressions",{}).get(expr.get("text",""), False))

def condition_applies(cond, env):
    if not cond: return True
    if "minWidth" in cond and env.width < (resolve_len(cond["minWidth"],env,env.width) or 0): return False
    if "maxWidth" in cond and env.width > (resolve_len(cond["maxWidth"],env,env.width) or 10**9): return False
    if "interaction" in cond and env.interaction != cond["interaction"]: return False
    if "colorScheme" in cond and env.color_scheme != cond["colorScheme"]: return False
    if "expr" in cond:
        value=truthy(cond["expr"],env.inputs)
        if "equals" in cond: value = value == cond["equals"]
        if not value: return False
    return True

def parse_style_value(v,tokens):
    return resolve_token(v,tokens)

def text_parts(node):
    out=[]
    for part in node.get("parts",[]):
        if part.get("kind")=="literal": out.append(str(part.get("value","")))
        else: out.append("[unresolved]")
    return "".join(out)

def collect_nodes(node):
    if node.get("kind")=="element" or node.get("kind")=="layer": return [node]+[x for c in node.get("children",[]) for x in collect_nodes(c)]
    return [node]

def parse_model(model):
    tokens={t.get("id"):t for t in model.get("tokens",[])}
    root=None
    if model.get("components"): root=model["components"][0].get("root")
    return root or model.get("root") or {}, tokens, model.get("motion",[])

def easing_progress(easing,x):
    x=max(0,min(1,x)); kind=easing.get("kind","linear") if isinstance(easing,dict) else "linear"
    pts={"linear":(0,0,1,1),"ease":(.25,.1,.25,1),"ease-in":(.42,0,1,1),"ease-out":(0,0,.58,1),"ease-in-out":(.42,0,.58,1)}.get(kind)
    if kind=="cubicBezier": pts=easing.get("points",[0,0,1,1])
    if not pts: return x
    def bez(t,i): return 3*(1-t)**2*t*pts[i+0 if i%2==0 else i]+0
    def bx(t): return 3*(1-t)**2*t*pts[0]+3*(1-t)*t*t*pts[2]+t**3
    def by(t): return 3*(1-t)**2*t*pts[1]+3*(1-t)*t*t*pts[3]+t**3
    lo,hi,t=0,1,x
    for _ in range(25):
        t=(lo+hi)/2
        if bx(t)<x: lo=t
        else: hi=t
    return max(0,min(1,by(t)))

def interp(a,b,p):
    if not isinstance(a,dict) or not isinstance(b,dict) or a.get("kind")!=b.get("kind"): return b if p>=1 else a
    k=a["kind"]
    if k=="number": return number(a["value"]+(b["value"]-a["value"])*p)
    if k=="color":
        ca=[int(a["value"][i:i+2],16) for i in (1,3,5)]; cb=[int(b["value"][i:i+2],16) for i in (1,3,5)]
        return color("#"+"".join(f"{round(x+(y-x)*p):02x}" for x,y in zip(ca,cb)))
    if k=="length":
        # numeric interpolation in the start unit is exact for same-unit endpoints; mixed units are resolved later.
        if a.get("unit")==b.get("unit"): return length(a["value"]+(b["value"]-a["value"])*p,a["unit"])
    return b if p>=1 else a

def motion_styles(model_motion, tokens, env):
    result={}
    for m in model_motion:
        trig=m.get("trigger",{}); kind=trig.get("kind")
        active=env.trigger_active
        if kind in ("gesture","scroll"): raw=env.motion_progress
        else: raw=(env.motion_time-(m.get("delayMs") or 0))/max(1e-9,m.get("durationMs",1)) if active else 0
        raw=max(0,min(1,raw))
        p=easing_progress(m.get("easing",{"kind":"linear"}),raw)
        value=interp(parse_style_value(m.get("from"),tokens),parse_style_value(m.get("to"),tokens),p)
        result.setdefault(m.get("target"),{})[m.get("property")]=value
    return result

class Renderer:
    def __init__(self, model, env):
        self.model=model; self.env=env
        self.root_model,self.tokens,self.motion=parse_model(model)
        self.motion_values=motion_styles(self.motion,self.tokens,env)
        self.measure_cr=cairo.Context(cairo.ImageSurface(cairo.FORMAT_ARGB32,1,1))
        self.pango_context=PangoCairo.create_context(self.measure_cr)

    def computed(self,node,parent=None):
        parent=parent or {}
        out={k:v for k,v in parent.items() if k in INHERITED}
        if node.get("kind")=="text": out=dict(parent)
        own={}
        for d in node.get("style",[]):
            if not condition_applies(d.get("when"),self.env): continue
            v=parse_style_value(d.get("value"),self.tokens)
            if v.get("kind")=="keyword" and v.get("value")=="inherit":
                if d["property"] in parent: own[d["property"]]=parent[d["property"]]
            elif v.get("kind")=="unresolved": own[d["property"]]=v
            else: own[d["property"]]=v
        mv=self.motion_values.get(node.get("id"),{})
        own.update({k:parse_style_value(v,self.tokens) for k,v in mv.items()})
        out.update(own)
        return out

    def kw(self,style,p,default=None):
        v=style.get(p); return v.get("value") if isinstance(v,dict) and v.get("kind")=="keyword" else default
    def num(self,style,p,default=None):
        v=style.get(p); return float(v.get("value")) if isinstance(v,dict) and v.get("kind")=="number" else default
    def col(self,style,p,default=None):
        v=style.get(p); return v.get("value") if isinstance(v,dict) and v.get("kind")=="color" else default
    def dim(self,style,p,base,font=16,default=None):
        return resolve_len(style.get(p),self.env,base,font,16) if isinstance(style.get(p),dict) else default

    def font_size(self,style,base=0):
        parent=16.0
        return self.dim(style,"fontSize",16,parent,parent) or parent

    def metrics(self,style,base_w=0,base_h=0):
        fs=self.font_size(style,base_w); rtl=self.kw(style,"writingDirection","ltr")=="rtl"
        def d(p,base): return self.dim(style,p,base,fs,0) or 0
        ps,pe,pt,pb=[d(x,base_w) for x in ("paddingStart","paddingEnd","paddingTop","paddingBottom")]
        ms,me,mt,mb=[d(x,base_w) for x in ("marginStart","marginEnd","marginTop","marginBottom")]
        bw=self.dim(style,"borderWidth",base_w,fs,0) or 0
        bl=self.dim(style,"borderLeftWidth",base_w,fs,bw) or 0; br=self.dim(style,"borderRightWidth",base_w,fs,bw) or 0
        bt=self.dim(style,"borderTopWidth",base_w,fs,bw) or 0; bb=self.dim(style,"borderBottomWidth",base_w,fs,bw) or 0
        pl,pr=(pe,ps) if rtl else (ps,pe); ml,mr=(me,ms) if rtl else (ms,me)
        return dict(fs=fs,rtl=rtl,pl=pl,pr=pr,pt=pt,pb=pb,ml=ml,mr=mr,mt=mt,mb=mb,bl=bl,br=br,bt=bt,bb=bb,
                    hextras=pl+pr+bl+br,vextras=pt+pb+bt+bb)

    def text_layout(self,text,style,width=None):
        original=text
        transform=self.kw(style,"textTransform","none")
        if transform=="uppercase": text=text.upper()
        elif transform=="lowercase": text=text.lower()
        elif transform=="capitalize": text=text.title()
        ws=self.kw(style,"whiteSpace","normal")
        if ws in ("normal","nowrap","pre-line"):
            text=re.sub(r"[\t\n\r ]+"," ",text).strip(" ") if ws!="pre-line" else re.sub(r"[\t\r ]+"," ",text)
        layout=Pango.Layout(self.pango_context)
        fd=Pango.FontDescription()
        families=self.kw(style,"fontFamily","serif")
        first=(families.split(",")[-1].strip() if families.split(",")[0].strip().lower() not in ("serif","sans-serif","monospace","sans") else families.split(",")[0].strip())
        if first.lower() in ("sans","sans-serif"): first="sans-serif"
        fd.set_family(first)
        fs=self.font_size(style)
        fd.set_size(max(1,int(fs*Pango.SCALE)))
        fd.set_weight(Pango.Weight(int(max(1,min(1000,self.num(style,"fontWeight",400))))))
        if self.kw(style,"fontStyle","normal")=="italic": fd.set_style(Pango.Style.ITALIC)
        optical=style.get("fontOpticalSize")
        opsz=None
        if isinstance(optical,dict):
            if optical.get("kind")=="keyword" and optical.get("value")=="auto": opsz=fs
            else: opsz=resolve_len(optical,self.env,0,fs,16)
        if opsz: fd.set_variations(f"opsz={opsz}")
        layout.set_font_description(fd)
        deco=self.kw(style,"textDecorationLine","none")
        attrs=[]
        # Pango markup gives introspection access to letter spacing and decorations.
        esc=html.escape(text)
        span=[]
        ls=self.dim(style,"letterSpacing",0,fs,0)
        if ls: span.append(f'letter_spacing="{int(ls*Pango.SCALE)}"')
        if deco=="underline": span.append('underline="single"')
        if deco=="overline": span.append('overline="single"')
        if deco=="line-through": span.append('strikethrough="true"')
        if span:
            layout.set_markup(f"<span {' '.join(span)}>{esc}</span>",-1)
        else: layout.set_text(text,-1)
        if width is not None and ws not in ("nowrap","pre"):
            layout.set_width(max(1,int(width*Pango.SCALE))); layout.set_wrap(Pango.WrapMode.WORD_CHAR)
        else: layout.set_width(-1)
        align=self.kw(style,"textAlign","start")
        rtl=self.kw(style,"writingDirection","ltr")=="rtl"
        amap={"center":Pango.Alignment.CENTER,"end":Pango.Alignment.RIGHT,"right":Pango.Alignment.RIGHT,"left":Pango.Alignment.LEFT,"start":Pango.Alignment.RIGHT if rtl else Pango.Alignment.LEFT}
        layout.set_alignment(amap.get(align,Pango.Alignment.LEFT))
        if align=="justify": layout.set_justify(True)
        spacing=self.dim(style,"lineSpacing",0,fs,0) or 0
        lh=style.get("lineHeight")
        line_height=None
        if isinstance(lh,dict):
            line_height=fs*lh.get("value",1) if lh.get("kind")=="number" else resolve_len(lh,self.env,0,fs,16)
        if line_height is not None and layout.get_line_count()>0:
            logical=layout.get_line_readonly(0).get_extents()[1]
            natural=logical.height/Pango.SCALE if hasattr(logical,"height") else fs*1.2
            spacing += max(0,line_height-natural)
        if spacing: layout.set_spacing(int(spacing*Pango.SCALE))
        return layout

    def text_size(self,text,style,width=None):
        layout=self.text_layout(text,style,width)
        return layout.get_pixel_size()

    def intrinsic(self,node,parent_style,axis="width"):
        if node.get("kind")=="text":
            return self.text_size(text_parts(node),parent_style,None)[0 if axis=="width" else 1]
        st=self.computed(node,parent_style)
        prop="width" if axis=="width" else "height"
        base=100
        explicit=resolve_len(st.get(prop),self.env,base,16,16) if isinstance(st.get(prop),dict) else None
        if explicit is not None: return explicit
        vals=[]
        for c in node.get("children",[]): vals.append(self.intrinsic(c,st,axis))
        if not vals: return 24 if axis=="width" else 18
        return max(vals) if axis=="width" or self.kw(st,"direction","column")=="column" else sum(vals)

    def layout(self,stage):
        x,y,w,h=stage
        frame=self.layout_node(self.root_model,x,y,w,h,{},x,y,0)
        return frame

    def layout_node(self,node,x,y,aw,ah,parent_style,cx,cy,order=0):
        kind=node.get("kind")
        if kind not in ("element","layer","text","fragment"): return None
        style=self.computed(node,parent_style)
        if self.kw(style,"display")=="none": return None
        m=self.metrics(style,aw,ah)
        if kind=="text":
            text=text_parts(node); tw,th=self.text_size(text,style,aw)
            w=self.dim(style,"width",aw,m["fs"],tw) or tw; h=self.dim(style,"height",ah,m["fs"],th) or th
            return Frame(node,style,x,y,w,h,x,y,w,h,[],text=text,order=order)
        widthv=style.get("width"); heightv=style.get("height")
        borderbox=self.kw(style,"boxSizing","content-box")=="border-box"
        wd=resolve_len(widthv,self.env,aw,m["fs"],16) if isinstance(widthv,dict) else None
        hd=resolve_len(heightv,self.env,ah,m["fs"],16) if isinstance(heightv,dict) else None
        wkw=self.kw(style,"width"); hkw=self.kw(style,"height")
        if wd is not None: outerw=wd if borderbox else wd+m["hextras"]
        elif wkw=="fit": outerw=self.intrinsic(node,style,"width")+m["hextras"]
        else: outerw=aw-m["ml"]-m["mr"]
        minw=resolve_len(style.get("minWidth"),self.env,aw,m["fs"],16) if isinstance(style.get("minWidth"),dict) else None
        maxw=resolve_len(style.get("maxWidth"),self.env,aw,m["fs"],16) if isinstance(style.get("maxWidth"),dict) else None
        if minw is not None: outerw=max(outerw,minw if borderbox else minw+m["hextras"])
        if maxw is not None: outerw=min(outerw,maxw if borderbox else maxw+m["hextras"])
        contentw=max(0,outerw-m["hextras"])
        fx=x+m["ml"]; fy=y+m["mt"]
        contentx=fx+m["bl"]+m["pl"]; contenty=fy+m["bt"]+m["pt"]
        if hd is not None: outerh=hd if borderbox else hd+m["vextras"]
        elif hkw=="fit": outerh=self.intrinsic(node,style,"height")+m["vextras"]
        else: outerh=0
        frame=Frame(node,style,fx,fy,outerw,outerh,contentx,contenty,contentw,max(0,(hd or ah)-m["vextras"]),order=order)
        self.layout_children(frame,node,style)
        if hd is None and hkw not in ("fill",):
            bottom=max([contenty]+[c.bottom for c in frame.children if self.kw(c.style,"position","static") not in ("absolute","fixed")])
            frame.height=(bottom-contenty)+m["pt"]+m["pb"]+m["bt"]+m["bb"]
        elif hkw=="fill": frame.height=ah-m["mt"]-m["mb"]
        minh=resolve_len(style.get("minHeight"),self.env,ah,m["fs"],16) if isinstance(style.get("minHeight"),dict) else None
        maxh=resolve_len(style.get("maxHeight"),self.env,ah,m["fs"],16) if isinstance(style.get("maxHeight"),dict) else None
        if minh is not None: frame.height=max(frame.height,minh if borderbox else minh+m["vextras"])
        if maxh is not None: frame.height=min(frame.height,maxh if borderbox else maxh+m["vextras"])
        frame.content_height=max(0,frame.height-m["vextras"])
        pos=self.kw(style,"position","static")
        def off(p,base): return self.dim(style,p,base,m["fs"],None)
        if pos in ("relative","sticky"):
            frame.x += (off("left",aw) or 0)-(off("right",aw) or 0); frame.y += (off("top",ah) or 0)-(off("bottom",ah) or 0)
            if pos=="sticky": frame.y+=self.env.scroll_y
        elif pos in ("absolute","fixed"):
            bx,by=(0,0) if pos=="fixed" else (cx,cy)
            if off("left",aw) is not None: frame.x=bx+off("left",aw)
            if off("right",aw) is not None: frame.x=bx+aw-frame.width-off("right",aw)
            if off("top",ah) is not None: frame.y=by+off("top",ah)
            if off("bottom",ah) is not None: frame.y=by+ah-frame.height-off("bottom",ah)
        dx=frame.x-fx; dy=frame.y-fy
        if dx or dy:
            def shift(f):
                f.x+=dx; f.y+=dy; f.content_x+=dx; f.content_y+=dy
                for c in f.children: shift(c)
            for c in frame.children: shift(c)
        return frame

    def layout_children(self,frame,node,style):
        children=[]
        absolute=[]
        for i,c in enumerate(node.get("children",[])):
            cs=self.computed(c,style)
            if self.kw(cs,"position","static") in ("absolute","fixed"):
                cf=self.layout_node(c,frame.content_x,frame.content_y,frame.content_width,frame.content_height,style,frame.x,frame.y,i)
                if cf: absolute.append(cf)
            else: children.append((i,c))
        display=self.kw(style,"display","block") or "block"
        direction=self.kw(style,"direction","column") or "column"
        if direction=="overlay": self.layout_overlay(frame,children,style)
        elif display in ("grid","inline-grid"): self.layout_grid(frame,children,style)
        elif display in ("flex","inline-flex") or direction in ("row","column") and display not in ("table","table-row"):
            self.layout_flex(frame,children,style,"row" if direction=="row" else "column")
        elif display in ("table","table-row"): self.layout_table(frame,children,style)
        else: self.layout_block(frame,children,style)
        frame.children.extend(absolute)

    def layout_block(self,frame,items,style):
        gap=self.dim(style,"rowGap",frame.content_width,frame.fs if hasattr(frame,'fs') else 16,None) or self.dim(style,"gap",frame.content_width,16,0) or 0
        cy=frame.content_y
        for i,c in items:
            cf=self.layout_node(c,frame.content_x,cy,frame.content_width,frame.content_height,frame.style,frame.x,frame.y,i)
            if cf:
                frame.children.append(cf)
                if self.kw(cf.style,"position","static") not in ("absolute","fixed"): cy=cf.bottom+gap

    def layout_overlay(self,frame,items,style):
        for i,c in items:
            cf=self.layout_node(c,frame.content_x,frame.content_y,frame.content_width,frame.content_height,frame.style,frame.x,frame.y,i)
            if cf: frame.children.append(cf)

    def flex_outer_size(self,f,row,frame):
        mm=self.metrics(f.style,frame.content_width,frame.content_height)
        return (f.width+mm["ml"]+mm["mr"]) if row else (f.height+mm["mt"]+mm["mb"])

    def flex_cross_size(self,f,row,frame):
        mm=self.metrics(f.style,frame.content_width,frame.content_height)
        return (f.height+mm["mt"]+mm["mb"]) if row else (f.width+mm["ml"]+mm["mr"])

    def layout_flex(self,frame,items,style,axis):
        row=axis=="row"; wrap=self.kw(style,"wrap","nowrap")=="wrap"
        gapbase=frame.content_width if row else frame.content_height
        gap=(self.dim(style,"columnGap" if row else "rowGap",gapbase,16,None) or self.dim(style,"gap",gapbase,16,0) or 0)
        entries=[]
        for i,c in items:
            cf=self.layout_node(c,frame.content_x,frame.content_y,frame.content_width,frame.content_height,frame.style,frame.x,frame.y,i)
            if cf:
                fb=cf.style.get("flexBasis")
                main_avail=frame.content_width if row else frame.content_height
                if isinstance(fb,dict):
                    if fb.get("kind") in ("length","clamp"):
                        basis_value=resolve_len(fb,self.env,main_avail,16,16) or 0
                    elif fb.get("kind")=="keyword" and fb.get("value")=="auto":
                        basis_value=None
                    else:
                        basis_value=self.intrinsic(c,cf.style,"width" if row else "height")
                    if basis_value is not None:
                        if row: cf.width=basis_value
                        else: cf.height=basis_value
                entries.append(cf)
        entries.sort(key=lambda f:(self.num(f.style,"order",0),f.order))
        if not entries: return
        main_avail=frame.content_width if row else frame.content_height
        cross_avail=frame.content_height if row else frame.content_width
        basis=[]
        for f in entries:
            mm=self.metrics(f.style,frame.content_width,frame.content_height); basis.append((f.width+mm["ml"]+mm["mr"]) if row else (f.height+mm["mt"]+mm["mb"]))
        lines=[[]]
        if wrap:
            cur=0
            for f in entries:
                sz=self.flex_outer_size(f,row,frame)
                if lines[-1] and cur+sz>main_avail: lines.append([]); cur=0
                lines[-1].append(f); cur+=sz+gap
        else: lines=[entries]
        justify=self.kw(style,"justifyContent","start"); align=self.kw(style,"alignItems","start")
        yline=frame.content_y if row else frame.content_x
        for line in lines:
            total=sum(self.flex_outer_size(f,row,frame) for f in line)+gap*max(0,len(line)-1)
            free=max(0,main_avail-total)
            grows=sum(max(0,self.num(f.style,"grow",0)) for f in line)
            if grows:
                for f in line:
                    add=free*max(0,self.num(f.style,"grow",0))/grows
                    if row: f.width+=add
                    else: f.height+=add
                total=sum(self.flex_outer_size(f,row,frame) for f in line)+gap*max(0,len(line)-1)
            # shrink proportionally when necessary
            overflow=total-main_avail
            if overflow>0:
                weights=sum(max(0,self.num(f.style,"shrink",1)) for f in line)
                if weights:
                    for f in line:
                        cut=overflow*max(0,self.num(f.style,"shrink",1))/weights
                        if row: f.width=max(0,f.width-cut)
                        else: f.height=max(0,f.height-cut)
                    total=sum(self.flex_outer_size(f,row,frame) for f in line)+gap*max(0,len(line)-1)
            remaining=max(0,main_avail-total)
            if justify=="center": cursor=remaining/2
            elif justify=="end": cursor=remaining
            else: cursor=0
            gaps=[]
            for idx,f in enumerate(line):
                if idx==0: gaps.append(0)
                elif justify=="spaceBetween" and len(line)>1: gaps.append(remaining/(len(line)-1))
                elif justify=="spaceAround": gaps.append(remaining/len(line))
                elif justify=="spaceEvenly": gaps.append(remaining/(len(line)+1))
                else: gaps.append(gap)
            if justify=="spaceAround": cursor+=remaining/(2*len(line))
            elif justify=="spaceEvenly": cursor+=remaining/(len(line)+1)
            line_cross=0
            for idx,f in enumerate(line):
                if idx: cursor+=gaps[idx]
                msz=self.flex_outer_size(f,row,frame); mm=self.metrics(f.style,frame.content_width,frame.content_height); csz=self.flex_cross_size(f,row,frame)
                if align=="stretch":
                    if row: f.height=cross_avail; csz=f.height
                    else: f.width=cross_avail; csz=f.width
                cross=0 if align in ("start","stretch","baseline") else (cross_avail-csz)/(2 if align=="center" else 1)
                if row:
                    self.move_frame(f,frame.content_x+cursor+mm["ml"],yline+cross+mm["mt"])
                else:
                    self.move_frame(f,yline+cross+mm["ml"],frame.content_y+cursor+mm["mt"])
                cursor+=msz
                line_cross=max(line_cross,csz)
            if row: yline+=line_cross+gap
            else: yline+=line_cross+gap
            frame.children.extend(line)

    def move_frame(self,f,x,y):
        dx=x-f.x; dy=y-f.y
        def rec(q):
            q.x+=dx; q.y+=dy; q.content_x+=dx; q.content_y+=dy
            for z in q.children: rec(z)
        rec(f)

    def track_size(self,t,avail,content=32):
        if isinstance(t,str): return {"auto":content,"min-content":max(12,content*.5),"max-content":content}.get(t,content)
        if "fr" in t: return None
        if "min" in t: return max(self.track_size(t["min"],avail,content) or 0,self.track_size(t["max"],avail,content) or 0)
        return resolve_len(t,self.env,avail,16,16) or 0

    def layout_grid(self,frame,items,style):
        cols=(style.get("gridTemplateColumns") or {}).get("tracks") or []
        rows=(style.get("gridTemplateRows") or {}).get("tracks") or []
        if not cols: cols=[{"fr":1}]
        nc=len(cols)
        csizes=[self.track_size(t,frame.content_width) for t in cols]
        fixed=sum(x or 0 for x in csizes); totalfr=sum((t.get("fr") if isinstance(t,dict) else 0) or 0 for t in cols)
        rem=max(0,frame.content_width-fixed)
        csizes=[rem*((t.get("fr") or 1)/totalfr) if x is None and totalfr else (x or 0) for x,t in zip(csizes,cols)]
        rsizes=[self.track_size(t,frame.content_height,24) or 32 for t in rows]
        cgap=self.dim(style,"columnGap",frame.content_width,16,None) or self.dim(style,"gap",frame.content_width,16,0) or 0
        rgap=self.dim(style,"rowGap",frame.content_width,16,None) or self.dim(style,"gap",frame.content_width,16,0) or 0
        for idx,(order,c) in enumerate(items):
            cf=self.layout_node(c,frame.content_x,frame.content_y,frame.content_width,frame.content_height,style,frame.x,frame.y,order)
            if not cf: continue
            cs=int(self.num(cf.style,"gridColumnStart",(idx%nc)+1) or (idx%nc)+1); rs=int(self.num(cf.style,"gridRowStart",idx//nc+1) or idx//nc+1)
            csp=int(self.num(cf.style,"gridColumnSpan",1) or 1); rsp=int(self.num(cf.style,"gridRowSpan",1) or 1)
            while len(rsizes)<rs+rsp-1: rsizes.append(32)
            xx=frame.content_x+sum(csizes[:cs-1])+cgap*(cs-1); yy=frame.content_y+sum(rsizes[:rs-1])+rgap*(rs-1)
            ww=sum(csizes[cs-1:min(len(csizes),cs-1+csp)])+cgap*(csp-1); hh=sum(rsizes[rs-1:rs-1+rsp])+rgap*(rsp-1)
            if cf.width<=0: cf.width=ww
            if cf.height<=0: cf.height=hh
            self.move_frame(cf,xx,yy); frame.children.append(cf)

    def layout_table(self,frame,items,style):
        rows=[]; direct=[]
        for i,c in items:
            cs=self.computed(c,frame.style)
            if self.kw(cs,"display")=="table-row": rows.append((i,c))
            else: direct.append((i,c))
        if not rows: rows=[(0,{"kind":"element","id":frame.node.get("id","node")+"/anonymous-row","tag":"div","children":[c for _,c in items],"style":[],"location":frame.node.get("location",{})})]
        ncol=max(1,max((len(r[1].get("children",[])) for r in rows),default=1))
        cw=frame.content_width/ncol; yy=frame.content_y
        for _,row in rows:
            rh=0; cells=[]
            for col,cell in enumerate(row.get("children",[])):
                cf=self.layout_node(cell,frame.content_x+col*cw,yy,cw,frame.content_height,frame.style,frame.x,frame.y,col)
                if cf: cells.append(cf); rh=max(rh,cf.height)
            for cf in cells:
                cf.height=max(cf.height,rh); frame.children.append(cf)
            yy+=rh

    def paint(self,cr,frame):
        cr.set_source_rgb(1,1,1); cr.paint()
        if frame: self.paint_frame(cr,frame,1.0)

    def paint_frame(self,cr,f,alpha=1.0):
        opacity=self.num(f.style,"opacity",1)
        op=max(0,min(1,1 if opacity is None else opacity))*alpha
        cr.save()
        self.apply_transform(cr,f)
        self.apply_clip(cr,f)
        self.paint_shadow(cr,f,op)
        self.paint_background(cr,f,op)
        self.paint_contents(cr,f,op)
        self.paint_border(cr,f,op)
        self.paint_placeholder(cr,f,op)
        cr.restore()

    def apply_transform(self,cr,f):
        tv=f.style.get("transform")
        if not isinstance(tv,dict) or tv.get("kind")!="transforms": return
        ox=self.dim(f.style,"transformOriginX",f.width,16,None)
        oy=self.dim(f.style,"transformOriginY",f.height,16,None)
        ox=f.width/2 if ox is None else ox; oy=f.height/2 if oy is None else oy
        cx=f.x+ox; cy=f.y+oy
        cr.translate(cx,cy)
        for op in reversed(tv.get("operations",[])):
            if "translate" in op:
                cr.translate(resolve_len(op["translate"]["x"],self.env,f.width,16,16) or 0,resolve_len(op["translate"]["y"],self.env,f.height,16,16) or 0)
            elif "scale" in op: cr.scale(op["scale"].get("x",1),op["scale"].get("y",1))
            elif "rotate" in op: cr.rotate(math.radians(op["rotate"].get("degrees",0)))
        cr.translate(-cx,-cy)

    def apply_clip(self,cr,f):
        ox=self.kw(f.style,"overflowX","visible"); oy=self.kw(f.style,"overflowY","visible")
        if ox!="visible" or oy!="visible": cr.rectangle(f.x,f.y,f.width,f.height); cr.clip()

    def rgba(self,value,alpha=1.0):
        r,g,b,a=parse_color(value); return r,g,b,a*alpha

    def fill_rect(self,cr,x,y,w,h,c,alpha=1.0):
        cr.set_source_rgba(*self.rgba(c,alpha)); cr.rectangle(x,y,w,h); cr.fill()

    def radiuses(self,f):
        base=resolve_len(f.style.get("borderRadius"),self.env,min(f.width,f.height),16,16) if isinstance(f.style.get("borderRadius"),dict) else 0
        def one(p): return resolve_len(f.style.get(p),self.env,min(f.width,f.height),16,16) if isinstance(f.style.get(p),dict) else (base or 0)
        return one("borderTopLeftRadius"),one("borderTopRightRadius"),one("borderBottomRightRadius"),one("borderBottomLeftRadius")

    def rounded_path(self,cr,x,y,w,h,radii):
        tl,tr,br,bl=[max(0,min(v or 0,w/2,h/2)) for v in radii]
        cr.new_path(); cr.move_to(x+tl,y); cr.line_to(x+w-tr,y)
        if tr: cr.arc(x+w-tr,y+tr,tr,-math.pi/2,0)
        cr.line_to(x+w,y+h-br)
        if br: cr.arc(x+w-br,y+h-br,br,0,math.pi/2)
        cr.line_to(x+bl,y+h)
        if bl: cr.arc(x+bl,y+h-bl,bl,math.pi/2,math.pi)
        cr.line_to(x,y+tl)
        if tl: cr.arc(x+tl,y+tl,tl,math.pi,3*math.pi/2)
        cr.close_path()

    def parse_shadow_layer(self,text):
        color_found=None; nums=[]; inset=False
        for part in text.strip().split():
            if part=="inset": inset=True
            elif part.startswith("#"): color_found=part
            else:
                m=re.match(r"^(-?[0-9.]+)(px)?$",part)
                if m: nums.append(float(m.group(1)))
        if not nums: return None
        nums += [0]*(4-len(nums))
        return nums[0],nums[1],nums[2],nums[3],color_found or "#000000",inset

    def blurred_rect(self,cr,x,y,w,h,c,blur=0,alpha=1.0):
        if blur<=0: self.fill_rect(cr,x,y,w,h,c,alpha); return
        r,g,b,a=self.rgba(c,alpha)
        passes=max(2,min(12,int(blur)))
        for i in range(passes,0,-1):
            spread=blur*i/passes/2
            cr.set_source_rgba(r,g,b,a/(passes*1.7))
            cr.rectangle(x-spread,y-spread,w+2*spread,h+2*spread); cr.fill()
        cr.set_source_rgba(r,g,b,a*.45); cr.rectangle(x,y,w,h); cr.fill()

    def paint_shadow(self,cr,f,op):
        layers=[]
        text=self.kw(f.style,"boxShadow")
        if text and text!="none":
            for layer in text.split(","):
                parsed=self.parse_shadow_layer(layer)
                if parsed: layers.append(parsed)
        elif any(k in f.style for k in ("shadowX","shadowY","shadowBlur","shadowSpread","shadowColor")):
            layers.append((self.dim(f.style,"shadowX",f.width,16,0) or 0,self.dim(f.style,"shadowY",f.width,16,0) or 0,self.dim(f.style,"shadowBlur",f.width,16,0) or 0,self.dim(f.style,"shadowSpread",f.width,16,0) or 0,self.col(f.style,"shadowColor","#000000"),False))
        for dx,dy,blur,spread,c,inset in layers:
            if not inset: self.blurred_rect(cr,f.x+dx-spread,f.y+dy-spread,f.width+2*spread,f.height+2*spread,c,blur,op)

    def paint_background(self,cr,f,op):
        bg=self.col(f.style,"background")
        if bg:
            cr.set_source_rgba(*self.rgba(bg,op)); self.rounded_path(cr,f.x,f.y,f.width,f.height,self.radiuses(f)); cr.fill()
        dot=self.col(f.style,"dotColor")
        if dot:
            radius=self.dim(f.style,"dotRadius",f.width,16,1) or 1
            tw=max(1,self.dim(f.style,"tileWidth",f.width,16,8) or 8); th=max(1,self.dim(f.style,"tileHeight",f.width,16,8) or 8)
            cr.save(); self.rounded_path(cr,f.x,f.y,f.width,f.height,self.radiuses(f)); cr.clip()
            cr.set_source_rgba(*self.rgba(dot,op)); yy=f.y
            while yy<f.bottom+th:
                xx=f.x
                while xx<f.right+tw:
                    cr.arc(xx,yy,radius,0,2*math.pi); cr.fill(); xx+=tw
                yy+=th
            cr.restore()
        blur=self.dim(f.style,"backdropBlur",f.width,16,0) or 0
        if blur:
            cr.set_source_rgba(1,1,1,min(.55,blur/20)*op); cr.rectangle(f.x,f.y,f.width,f.height); cr.fill()

    def paint_contents(self,cr,f,op):
        sx=self.env.scroll_x if self.kw(f.style,"overflowX","visible") in ("auto","scroll","hidden") else 0
        sy=self.env.scroll_y if self.kw(f.style,"overflowY","visible") in ("auto","scroll","hidden") else 0
        cr.save(); cr.translate(-sx,-sy)
        children=sorted(f.children,key=lambda c:self.num(c.style,"zIndex",0) or 0)
        for child in children: self.paint_frame(cr,child,op)
        cr.restore()
        if f.text:
            layout=self.text_layout(f.text,f.style,max(1,f.content_width))
            cr.save(); cr.translate(f.content_x,f.content_y)
            cr.set_source_rgba(*self.rgba(self.col(f.style,"color","#000000"),op))
            PangoCairo.show_layout(cr,layout)
            cr.restore()
        ox=self.kw(f.style,"overflowX","visible"); oy=self.kw(f.style,"overflowY","visible")
        if ox=="scroll" or oy=="scroll":
            cr.set_source_rgba(0,0,0,.28*op)
            if oy=="scroll": cr.rectangle(f.right-5,f.y+2,3,max(8,f.height/3)); cr.fill()
            if ox=="scroll": cr.rectangle(f.x+2,f.bottom-5,max(8,f.width/3),3); cr.fill()

    def border_edge_values(self,f,edge):
        cap=edge.capitalize(); common=self.dim(f.style,"borderWidth",f.width,16,0) or 0
        w=self.dim(f.style,f"border{cap}Width",f.width,16,common)
        if w is None: w=common
        c=self.col(f.style,f"border{cap}Color") or self.col(f.style,"borderColor","#000000")
        st=self.kw(f.style,f"border{cap}Style") or self.kw(f.style,"borderStyle","solid")
        return w or 0,c,st

    def stroke_line(self,cr,x1,y1,x2,y2,width,c,style,alpha):
        if width<=0 or style in ("none","hidden"): return
        r,g,b,a=self.rgba(c,alpha); cr.save(); cr.set_source_rgba(r,g,b,a)
        if style=="dotted": cr.set_dash([max(.1,width),width],0); cr.set_line_cap(cairo.LINE_CAP_ROUND); cr.set_line_width(max(1,width))
        elif style=="dashed": cr.set_dash([width*3,width*2],0); cr.set_line_width(width)
        else: cr.set_dash([],0); cr.set_line_width(width)
        if style=="double" and width>=3:
            cr.set_line_width(max(1,width/3))
            cr.move_to(x1-width/3,y1-width/3); cr.line_to(x2-width/3,y2-width/3); cr.stroke()
            cr.move_to(x1+width/3,y1+width/3); cr.line_to(x2+width/3,y2+width/3); cr.stroke()
        elif style in ("groove","ridge","inset","outset") and width>=2:
            dark=mix((r,g,b,a),.45,0); light=mix((r,g,b,a),.45,1)
            first,second=(light,dark) if style in ("ridge","outset") else (dark,light)
            for cc,scale in ((first,.55),(second,.45)):
                cr.set_source_rgba(*cc); cr.set_line_width(max(1,width*scale)); cr.move_to(x1,y1); cr.line_to(x2,y2); cr.stroke()
        else:
            cr.move_to(x1,y1); cr.line_to(x2,y2); cr.stroke()
        cr.restore()

    def paint_border(self,cr,f,op):
        vals={e:self.border_edge_values(f,e) for e in ("top","right","bottom","left")}
        if not any(v[0]>0 and v[2] not in ("none","hidden") for v in vals.values()): return
        x,y,w,h=f.x,f.y,f.width,f.height
        wt,ct,st=vals["top"]; wr,crr,sr=vals["right"]; wb,cb,sb=vals["bottom"]; wl,cl,sl=vals["left"]
        self.stroke_line(cr,x,y+wt/2,x+w,y+wt/2,wt,ct,st,op)
        self.stroke_line(cr,x+w-wr/2,y,x+w-wr/2,y+h,wr,crr,sr,op)
        self.stroke_line(cr,x,y+h-wb/2,x+w,y+h-wb/2,wb,cb,sb,op)
        self.stroke_line(cr,x+wl/2,y,x+wl/2,y+h,wl,cl,sl,op)

    def paint_placeholder(self,cr,f,op):
        unresolved=[]
        for d in f.node.get("style",[]):
            v=d.get("value",{})
            if isinstance(v,dict) and v.get("kind")=="unresolved": unresolved.append(d.get("property","style"))
        if not unresolved: return
        cr.save(); cr.set_source_rgba(.85,.05,.45,.9*op); cr.set_line_width(2); cr.set_dash([4,2],0)
        cr.rectangle(f.x+1,f.y+1,max(1,f.width-2),max(1,min(f.height-2,18))); cr.stroke()
        layout=Pango.Layout(self.pango_context); fd=Pango.FontDescription(); fd.set_family("sans-serif"); fd.set_size(9*Pango.SCALE); layout.set_font_description(fd); layout.set_text("unresolved: "+unresolved[0],-1)
        cr.translate(f.x+3,f.y+3); PangoCairo.show_layout(cr,layout); cr.restore()

def build_snapshot(renderer,width,height,stage=None):
    surface=cairo.ImageSurface(cairo.FORMAT_ARGB32,int(width),int(height))
    cr=cairo.Context(surface)
    frame=renderer.layout(stage or (0,0,width,height))
    renderer.paint(cr,frame)
    snap=Gtk.Snapshot.new()
    rect=Graphene.Rect(); rect.init(0,0,width,height)
    cctx=snap.append_cairo(rect)
    cctx.set_source_surface(surface,0,0); cctx.paint()
    return snap.to_node()

def render_png_bytes(model,width=390,height=844,inputs=None,stage=None):
    inputs=inputs or {}
    env=Env(width,height,inputs.get("fontScale",1.0),1.0,inputs.get("interaction"),inputs.get("colorScheme","light"),inputs.get("triggerActive",True),inputs.get("motionTime",0),inputs.get("motionProgress",0),inputs.get("scrollX",0),inputs.get("scrollY",0),inputs)
    renderer=Renderer(model,env)
    node=build_snapshot(renderer,width,height,stage)
    display=Gdk.Display.get_default()
    gr=Gsk.CairoRenderer(); gr.realize_for_display(display)
    tex=gr.render_texture(node,None)
    blob=tex.save_to_png_bytes()
    data=bytes(blob.unref_to_array()) if hasattr(blob,"unref_to_array") else bytes(blob)
    gr.unrealize()
    return data

def init_gtk():
    Gtk.init()
