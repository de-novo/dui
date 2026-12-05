"""Intrinsic SVG drawing for the GTK expanded-model renderer.

The drawing implementation uses Gtk.DrawingArea's documented cairo callback. It
implements the bounded SVG geometry present in schema-v1 models; unsupported
vector features are reported by the caller instead of being approximated.
"""
from __future__ import annotations

import math, re
from typing import Any

import cairo
import gi
gi.require_version("Gdk", "4.0")
from gi.repository import Gdk

SVG_CONTAINER_TAGS = {"svg", "g"}
SVG_SHAPE_TAGS = {"path", "circle", "ellipse", "line", "polygon", "polyline", "rect"}
SVG_KNOWN_INERT_TAGS = {"defs"}
SVG_SUPPORTED_TAGS = SVG_CONTAINER_TAGS | SVG_SHAPE_TAGS | SVG_KNOWN_INERT_TAGS

CAMEL = {
    "viewBox": "viewBox",
    "preserveAspectRatio": "preserveAspectRatio",
    "strokeWidth": "stroke-width",
    "strokeLinecap": "stroke-linecap",
    "strokeLinejoin": "stroke-linejoin",
    "strokeMiterlimit": "stroke-miterlimit",
    "strokeDasharray": "stroke-dasharray",
    "strokeDashoffset": "stroke-dashoffset",
    "fillOpacity": "fill-opacity",
    "fillRule": "fill-rule",
    "strokeOpacity": "stroke-opacity",
    "clipRule": "clip-rule",
}
HYPHEN_TO_CAMEL = {v: k for k, v in CAMEL.items() if k != v}

PRESENTATION = {
    "fill", "fill-opacity", "fill-rule", "stroke", "stroke-opacity", "stroke-width",
    "stroke-linecap", "stroke-linejoin", "stroke-miterlimit", "stroke-dasharray",
    "stroke-dashoffset", "opacity", "color",
}

IDENTITY = (1.0, 0.0, 0.0, 1.0, 0.0, 0.0)

def mat_mul(m, n):
    a,b,c,d,e,f=m; g,h,i,j,k,l=n
    return (a*g+c*h, b*g+d*h, a*i+c*j, b*i+d*j, a*k+c*l+e, b*k+d*l+f)

def mat_point(m,x,y):
    a,b,c,d,e,f=m
    return a*x+c*y+e, b*x+d*y+f

def cairo_mat(m):
    a,b,c,d,e,f=m
    return cairo.Matrix(xx=a,yx=b,xy=c,yy=d,x0=e,y0=f)

def parse_number(value, default=None):
    if isinstance(value,bool): return default
    if isinstance(value,(int,float)) and math.isfinite(float(value)): return float(value)
    if isinstance(value,str):
        text=value.strip()
        if text.endswith("px"): text=text[:-2]
        try:
            out=float(text)
            return out if math.isfinite(out) else default
        except ValueError: return default
    return default

def parse_color(value,current):
    if not isinstance(value,str): return None
    text=value.strip()
    if text.lower()=="none": return "none"
    if text.lower()=="currentcolor": return current
    rgba=Gdk.RGBA()
    try:
        if rgba.parse(text): return (float(rgba.red),float(rgba.green),float(rgba.blue),float(rgba.alpha))
    except Exception: pass
    return None

def parse_points(value):
    if not isinstance(value,str): return []
    nums=[float(x) for x in re.findall(r"[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?",value)]
    return list(zip(nums[0::2],nums[1::2]))

def parse_transform(value):
    if not isinstance(value,str) or not value.strip(): return IDENTITY
    result=IDENTITY
    for name,args_text in re.findall(r"(matrix|translate|scale|rotate|skewX|skewY)\s*\(([^)]*)\)",value):
        args=[float(x) for x in re.findall(r"[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?",args_text)]
        m=IDENTITY
        if name=="matrix" and len(args)>=6: m=tuple(args[:6])
        elif name=="translate":
            tx=args[0] if args else 0.0; ty=args[1] if len(args)>1 else 0.0
            m=(1.0,0.0,0.0,1.0,tx,ty)
        elif name=="scale":
            sx=args[0] if args else 1.0; sy=args[1] if len(args)>1 else sx
            m=(sx,0.0,0.0,sy,0.0,0.0)
        elif name=="rotate" and args:
            angle=math.radians(args[0]); co=math.cos(angle); si=math.sin(angle)
            rot=(co,si,-si,co,0.0,0.0)
            if len(args)>=3:
                cx,cy=args[1],args[2]
                m=mat_mul(mat_mul((1,0,0,1,cx,cy),rot),(1,0,0,1,-cx,-cy))
            else: m=rot
        elif name=="skewX" and args:
            m=(1.0,0.0,math.tan(math.radians(args[0])),1.0,0.0,0.0)
        elif name=="skewY" and args:
            m=(1.0,math.tan(math.radians(args[0])),0.0,1.0,0.0,0.0)
        result=mat_mul(result,m)
    return result

TOKEN_RE=re.compile(r"[AaCcHhLlMmQqSsTtVvZz]|[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?")
PARAMS={"M":2,"L":2,"H":1,"V":1,"C":6,"S":4,"Q":4,"T":2,"A":7}

def angle_between(ux,uy,vx,vy):
    dot=ux*vx+uy*vy
    length=math.sqrt((ux*ux+uy*uy)*(vx*vx+vy*vy))
    if length==0: return 0.0
    value=max(-1,min(1,dot/length))
    angle=math.acos(value)
    if ux*vy-uy*vx<0: angle=-angle
    return angle

def arc_cubics(x1,y1,rx,ry,rotation,large_arc,sweep,x2,y2):
    if rx==0 or ry==0 or (abs(x1-x2)<1e-12 and abs(y1-y2)<1e-12):
        return [(x1,y1,x1,y1,x2,y2)]
    rx=abs(rx); ry=abs(ry); phi=math.radians(rotation%360.0)
    co=math.cos(phi); si=math.sin(phi)
    dx=(x1-x2)/2.0; dy=(y1-y2)/2.0
    x1p=co*dx+si*dy; y1p=-si*dx+co*dy
    lam=(x1p*x1p)/(rx*rx)+(y1p*y1p)/(ry*ry)
    if lam>1:
        scale=math.sqrt(lam); rx*=scale; ry*=scale
    num=rx*rx*ry*ry-rx*rx*y1p*y1p-ry*ry*x1p*x1p
    den=rx*rx*y1p*y1p+ry*ry*x1p*x1p
    factor=0.0 if den==0 else math.sqrt(max(0.0,num/den))
    if bool(large_arc)==bool(sweep): factor=-factor
    cxp=factor*rx*y1p/ry; cyp=-factor*ry*x1p/rx
    cx=co*cxp-si*cyp+(x1+x2)/2.0; cy=si*cxp+co*cyp+(y1+y2)/2.0
    ux=(x1p-cxp)/rx; uy=(y1p-cyp)/ry
    vx=(-x1p-cxp)/rx; vy=(-y1p-cyp)/ry
    theta=angle_between(1,0,ux,uy)
    delta=angle_between(ux,uy,vx,vy)
    if sweep and delta<0: delta+=2*math.pi
    elif not sweep and delta>0: delta-=2*math.pi
    pieces=max(1,int(math.ceil(abs(delta)/(math.pi/2))))
    step=delta/pieces
    out=[]
    for index in range(pieces):
        t1=theta+index*step; t2=t1+step
        alpha=4.0/3.0*math.tan((t2-t1)/4.0)
        def point(t):
            x=rx*math.cos(t); y=ry*math.sin(t)
            return (cx+co*x-si*y,cy+si*x+co*y)
        def derivative(t):
            x=-rx*math.sin(t); y=ry*math.cos(t)
            return (co*x-si*y,si*x+co*y)
        p1=point(t1); p2=point(t2); d1=derivative(t1); d2=derivative(t2)
        out.append((p1[0]+alpha*d1[0],p1[1]+alpha*d1[1],p2[0]-alpha*d2[0],p2[1]-alpha*d2[1],p2[0],p2[1]))
    return out

def parse_path(data):
    if not isinstance(data,str): return []
    tokens=TOKEN_RE.findall(data)
    segments=[]; i=0; cmd=None; x=y=0.0; sx=sy=0.0; last_cubic=None; last_quad=None
    def iscmd(tok): return len(tok)==1 and tok.isalpha()
    def number():
        nonlocal i
        if i>=len(tokens) or iscmd(tokens[i]): raise ValueError("missing path number")
        v=float(tokens[i]); i+=1; return v
    while i<len(tokens):
        if iscmd(tokens[i]):
            cmd=tokens[i]; i+=1
            if cmd in "Zz":
                segments.append(("Z",)); x,y=sx,sy; last_cubic=last_quad=None; cmd=None
                continue
        if cmd is None: raise ValueError("path data does not start with a command")
        absolute=cmd.isupper(); op=cmd.upper()
        count=PARAMS.get(op)
        if count is None: raise ValueError("unsupported path command "+cmd)
        vals=[number() for _ in range(count)]
        def px(v,axis):
            return v+(x if axis==0 and not absolute else y if axis==1 and not absolute else 0)
        last_cubic=last_quad=None
        if op=="M":
            nx,ny=px(vals[0],0),px(vals[1],1)
            segments.append(("M",nx,ny)); x,y=nx,ny; sx,sy=nx,ny
            cmd="L" if absolute else "l"
        elif op=="L":
            nx,ny=px(vals[0],0),px(vals[1],1)
            segments.append(("L",nx,ny)); x,y=nx,ny
        elif op=="H":
            nx=px(vals[0],0); segments.append(("L",nx,y)); x=nx
        elif op=="V":
            ny=px(vals[0],1); segments.append(("L",x,ny)); y=ny
        elif op=="C":
            x1,y1=px(vals[0],0),px(vals[1],1); x2,y2=px(vals[2],0),px(vals[3],1); nx,ny=px(vals[4],0),px(vals[5],1)
            segments.append(("C",x1,y1,x2,y2,nx,ny)); last_cubic=(x2,y2); x,y=nx,ny
        elif op=="S":
            if last_cubic is None: x1,y1=x,y
            else: x1,y1=2*x-last_cubic[0],2*y-last_cubic[1]
            x2,y2=px(vals[0],0),px(vals[1],1); nx,ny=px(vals[2],0),px(vals[3],1)
            segments.append(("C",x1,y1,x2,y2,nx,ny)); last_cubic=(x2,y2); x,y=nx,ny
        elif op=="Q":
            qx,qy=px(vals[0],0),px(vals[1],1); nx,ny=px(vals[2],0),px(vals[3],1)
            c1=(x+2/3*(qx-x),y+2/3*(qy-y)); c2=(nx+2/3*(qx-nx),ny+2/3*(qy-ny))
            segments.append(("C",c1[0],c1[1],c2[0],c2[1],nx,ny)); last_quad=(qx,qy); x,y=nx,ny
        elif op=="T":
            if last_quad is None: qx,qy=x,y
            else: qx,qy=2*x-last_quad[0],2*y-last_quad[1]
            nx,ny=px(vals[0],0),px(vals[1],1)
            c1=(x+2/3*(qx-x),y+2/3*(qy-y)); c2=(nx+2/3*(qx-nx),ny+2/3*(qy-ny))
            segments.append(("C",c1[0],c1[1],c2[0],c2[1],nx,ny)); last_quad=(qx,qy); x,y=nx,ny
        elif op=="A":
            rx,ry,rot=vals[0],vals[1],vals[2]; large=int(vals[3])!=0; sweep=int(vals[4])!=0; nx,ny=px(vals[5],0),px(vals[6],1)
            for x1,y1,x2,y2,x3,y3 in arc_cubics(x,y,rx,ry,rot,large,sweep,nx,ny):
                segments.append(("C",x1,y1,x2,y2,x3,y3))
            x,y=nx,ny
    return segments

def cubic_point(p0,p1,p2,p3,t):
    mt=1-t
    return (mt**3*p0[0]+3*mt*mt*t*p1[0]+3*mt*t*t*p2[0]+t**3*p3[0],mt**3*p0[1]+3*mt*mt*t*p1[1]+3*mt*t*t*p2[1]+t**3*p3[1])

def segments_bounds(segments):
    points=[]; x=y=0.0; start=(0.0,0.0)
    for seg in segments:
        if seg[0]=="M": x,y=seg[1],seg[2]; start=(x,y); points.append((x,y))
        elif seg[0]=="L": x,y=seg[1],seg[2]; points.append((x,y))
        elif seg[0]=="C":
            p0=(x,y); p1=(seg[1],seg[2]); p2=(seg[3],seg[4]); p3=(seg[5],seg[6])
            for step in range(1,17): points.append(cubic_point(p0,p1,p2,p3,step/16.0))
            x,y=p3
        elif seg[0]=="Z": x,y=start; points.append((x,y))
    if not points: return None
    xs=[p[0] for p in points]; ys=[p[1] for p in points]
    return (min(xs),min(ys),max(xs),max(ys))

def union_bounds(a,b):
    if a is None: return b
    if b is None: return a
    return (min(a[0],b[0]),min(a[1],b[1]),max(a[2],b[2]),max(a[3],b[3]))

def transform_bounds(bounds,m):
    if bounds is None: return None
    x0,y0,x1,y1=bounds
    pts=[mat_point(m,x,y) for x in (x0,x1) for y in (y0,y1)]
    xs=[p[0] for p in pts]; ys=[p[1] for p in pts]
    return (min(xs),min(ys),max(xs),max(ys))

class SvgDocument:
    def __init__(self,node,scope,evaluator,current_color):
        self.node=node; self.scope=scope; self.evaluator=evaluator
        if isinstance(current_color,(tuple,list)) and len(current_color)>=4:
            self.current_color=tuple(float(x) for x in current_color[:4])
        else: self.current_color=(0.0,0.0,0.0,1.0)
        self.unsupported={}
        self.scan_unsupported(node)
    def prop(self,node,name,default=None):
        props=node.get("props") or {}
        keys=[name]
        camel=HYPHEN_TO_CAMEL.get(name)
        if camel: keys.insert(0,camel)
        if name in CAMEL: keys.append(CAMEL[name])
        for key in keys:
            if key in props:
                return self.evaluator(props.get(key),self.scope)
        return default
    def scan_unsupported(self,node):
        tag=(node.get("tag") or "").lower()
        if tag not in SVG_SUPPORTED_TAGS:
            if node.get("id"): self.unsupported[node.get("id")]="unrenderable: SVG element has no bounded GTK vector mapping"
        for child in node.get("children",[]) or []: self.scan_unsupported(child)
    def presentation(self,node,inherited):
        out=dict(inherited)
        for name in PRESENTATION:
            value=self.prop(node,name,None)
            if value is not None: out[name]=value
        out.setdefault("fill","black")
        out.setdefault("stroke","none")
        out.setdefault("stroke-width",1.0)
        out.setdefault("fill-opacity",1.0)
        out.setdefault("stroke-opacity",1.0)
        out.setdefault("opacity",1.0)
        out.setdefault("stroke-linecap","butt")
        out.setdefault("stroke-linejoin","miter")
        out.setdefault("fill-rule","nonzero")
        return out
    def root_size(self):
        width=parse_number(self.prop(self.node,"width"))
        height=parse_number(self.prop(self.node,"height"))
        viewbox=self.view_box()
        if width is None and viewbox: width=viewbox[2]
        if height is None and viewbox: height=viewbox[3]
        return width,height
    def view_box(self):
        value=self.prop(self.node,"viewBox")
        if not isinstance(value,str): return None
        nums=[float(x) for x in re.findall(r"[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?",value)]
        if len(nums)!=4 or nums[2]<=0 or nums[3]<=0: return None
        return tuple(nums)
    def viewport_matrix(self,width,height):
        vb=self.view_box()
        if not vb: return IDENTITY
        minx,miny,vbw,vbh=vb
        par=str(self.prop(self.node,"preserveAspectRatio","xMidYMid meet") or "xMidYMid meet").strip()
        if par.startswith("none"):
            return (width/vbw,0.0,0.0,height/vbh,-minx*width/vbw,-miny*height/vbh)
        scale=min(width/vbw,height/vbh) if "slice" not in par else max(width/vbw,height/vbh)
        extra_x=width-vbw*scale; extra_y=height-vbh*scale
        align=par.split()[0] if par.split() else "xMidYMid"
        xpart=align[:4]; ypart=align[4:]
        ax={"xMin":0.0,"xMid":extra_x/2,"xMax":extra_x}.get(xpart,extra_x/2)
        ay={"YMin":0.0,"YMid":extra_y/2,"YMax":extra_y}.get(ypart,extra_y/2)
        return (scale,0.0,0.0,scale,ax-minx*scale,ay-miny*scale)
    def shape_bounds(self,node):
        tag=(node.get("tag") or "").lower()
        if tag=="path": return segments_bounds(parse_path(self.prop(node,"d","")))
        if tag=="circle":
            cx=parse_number(self.prop(node,"cx"),0) or 0; cy=parse_number(self.prop(node,"cy"),0) or 0; r=parse_number(self.prop(node,"r"),0) or 0
            return (cx-r,cy-r,cx+r,cy+r) if r>=0 else None
        if tag=="ellipse":
            cx=parse_number(self.prop(node,"cx"),0) or 0; cy=parse_number(self.prop(node,"cy"),0) or 0; rx=parse_number(self.prop(node,"rx"),0) or 0; ry=parse_number(self.prop(node,"ry"),0) or 0
            return (cx-rx,cy-ry,cx+rx,cy+ry)
        if tag=="line":
            x1=parse_number(self.prop(node,"x1"),0) or 0; y1=parse_number(self.prop(node,"y1"),0) or 0; x2=parse_number(self.prop(node,"x2"),0) or 0; y2=parse_number(self.prop(node,"y2"),0) or 0
            return (min(x1,x2),min(y1,y2),max(x1,x2),max(y1,y2))
        if tag in ("polygon","polyline"):
            pts=parse_points(self.prop(node,"points",""))
            if not pts: return None
            xs=[p[0] for p in pts]; ys=[p[1] for p in pts]
            return (min(xs),min(ys),max(xs),max(ys))
        if tag=="rect":
            x=parse_number(self.prop(node,"x"),0) or 0; y=parse_number(self.prop(node,"y"),0) or 0; w=parse_number(self.prop(node,"width"),0) or 0; h=parse_number(self.prop(node,"height"),0) or 0
            return (x,y,x+w,y+h)
        return None
    def measure_node(self,node,matrix,inherited):
        transform=parse_transform(self.prop(node,"transform",""))
        own=mat_mul(matrix,transform)
        pres=self.presentation(node,inherited)
        bounds=transform_bounds(self.shape_bounds(node),own)
        for child in node.get("children",[]) or []:
            bounds=union_bounds(bounds,self.measure_node(child,own,pres))
        return bounds
    def node_bounds(self,target,width,height):
        root_matrix=self.viewport_matrix(width,height)
        root_pres=self.presentation(self.node,{})
        def find(node,matrix,inherited):
            transform=parse_transform(self.prop(node,"transform",""))
            own=mat_mul(matrix,transform)
            pres=self.presentation(node,inherited)
            if node is target: return transform_bounds(self.shape_bounds(node),own)
            for child in node.get("children",[]) or []:
                found=find(child,own,pres)
                if found is not None: return found
            return None
        return find(self.node,root_matrix,root_pres)
    def draw_shape(self,cr,node,pres):
        tag=(node.get("tag") or "").lower()
        if tag=="path":
            segments=parse_path(self.prop(node,"d",""))
            if not segments: return
            for seg in segments:
                if seg[0]=="M": cr.move_to(seg[1],seg[2])
                elif seg[0]=="L": cr.line_to(seg[1],seg[2])
                elif seg[0]=="C": cr.curve_to(seg[1],seg[2],seg[3],seg[4],seg[5],seg[6])
                elif seg[0]=="Z": cr.close_path()
        elif tag=="circle":
            cx=parse_number(self.prop(node,"cx"),0) or 0; cy=parse_number(self.prop(node,"cy"),0) or 0; r=parse_number(self.prop(node,"r"),0) or 0
            if r>0: cr.arc(cx,cy,r,0,2*math.pi)
        elif tag=="ellipse":
            cx=parse_number(self.prop(node,"cx"),0) or 0; cy=parse_number(self.prop(node,"cy"),0) or 0; rx=parse_number(self.prop(node,"rx"),0) or 0; ry=parse_number(self.prop(node,"ry"),0) or 0
            if rx>0 and ry>0:
                cr.save(); cr.translate(cx,cy); cr.scale(rx,ry); cr.arc(0,0,1,0,2*math.pi); cr.restore()
        elif tag=="line":
            cr.move_to(parse_number(self.prop(node,"x1"),0) or 0,parse_number(self.prop(node,"y1"),0) or 0)
            cr.line_to(parse_number(self.prop(node,"x2"),0) or 0,parse_number(self.prop(node,"y2"),0) or 0)
        elif tag in ("polygon","polyline"):
            pts=parse_points(self.prop(node,"points",""))
            if not pts: return
            cr.move_to(*pts[0])
            for point in pts[1:]: cr.line_to(*point)
            if tag=="polygon": cr.close_path()
        elif tag=="rect":
            x=parse_number(self.prop(node,"x"),0) or 0; y=parse_number(self.prop(node,"y"),0) or 0; w=parse_number(self.prop(node,"width"),0) or 0; h=parse_number(self.prop(node,"height"),0) or 0
            rx=parse_number(self.prop(node,"rx"),0) or 0; ry=parse_number(self.prop(node,"ry"),rx) or rx
            if w<=0 or h<=0: return
            if rx<=0 and ry<=0: cr.rectangle(x,y,w,h)
            else:
                rx=min(rx or ry,w/2); ry=min(ry or rx,h/2); k=0.5522847498307936
                cr.move_to(x+rx,y)
                cr.line_to(x+w-rx,y); cr.curve_to(x+w-rx+k*rx,y,x+w,y+ry-k*ry,x+w,y+ry)
                cr.line_to(x+w,y+h-ry); cr.curve_to(x+w,y+h-ry+k*ry,x+w-rx+k*rx,y+h,x+w-rx,y+h)
                cr.line_to(x+rx,y+h); cr.curve_to(x+rx-k*rx,y+h,x,y+h-ry+k*ry,x,y+h-ry)
                cr.line_to(x,y+ry); cr.curve_to(x,y+ry-k*ry,x+rx-k*rx,y,x+rx,y)
                cr.close_path()
        else: return
        alpha=parse_number(pres.get("opacity"),1) or 1
        fill=parse_color(str(pres.get("fill","black")),self.current_color)
        stroke=parse_color(str(pres.get("stroke","none")),self.current_color)
        fill_opacity=parse_number(pres.get("fill-opacity"),1) or 1
        stroke_opacity=parse_number(pres.get("stroke-opacity"),1) or 1
        if pres.get("fill-rule")=="evenodd": cr.set_fill_rule(cairo.FILL_RULE_EVEN_ODD)
        else: cr.set_fill_rule(cairo.FILL_RULE_WINDING)
        painted=False
        if fill!="none" and fill is not None:
            cr.set_source_rgba(fill[0],fill[1],fill[2],fill[3]*fill_opacity*alpha)
            if stroke!="none" and stroke is not None: cr.fill_preserve()
            else: cr.fill()
            painted=True
        if stroke!="none" and stroke is not None:
            width=parse_number(pres.get("stroke-width"),1) or 1
            cr.set_line_width(width)
            cap=str(pres.get("stroke-linecap","butt")).lower()
            cr.set_line_cap({"butt":cairo.LINE_CAP_BUTT,"round":cairo.LINE_CAP_ROUND,"square":cairo.LINE_CAP_SQUARE}.get(cap,cairo.LINE_CAP_BUTT))
            join=str(pres.get("stroke-linejoin","miter")).lower()
            cr.set_line_join({"miter":cairo.LINE_JOIN_MITER,"round":cairo.LINE_JOIN_ROUND,"bevel":cairo.LINE_JOIN_BEVEL}.get(join,cairo.LINE_JOIN_MITER))
            dash=str(pres.get("stroke-dasharray","") or "")
            if dash and dash!="none":
                vals=[float(x) for x in re.findall(r"[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?",dash)]
                if vals: cr.set_dash(vals,parse_number(pres.get("stroke-dashoffset"),0) or 0)
            cr.set_source_rgba(stroke[0],stroke[1],stroke[2],stroke[3]*stroke_opacity*alpha)
            cr.stroke()
        elif not painted: cr.new_path()
    def draw_node(self,cr,node,inherited):
        tag=(node.get("tag") or "").lower()
        if tag in SVG_KNOWN_INERT_TAGS: return
        if tag not in SVG_SUPPORTED_TAGS: return
        cr.save()
        transform=parse_transform(self.prop(node,"transform",""))
        if transform!=IDENTITY: cr.transform(cairo_mat(transform))
        pres=self.presentation(node,inherited)
        if tag in SVG_SHAPE_TAGS: self.draw_shape(cr,node,pres)
        for child in node.get("children",[]) or []: self.draw_node(cr,child,pres)
        cr.restore()
    def draw(self,_area,cr,width,height):
        cr.save()
        cr.rectangle(0,0,width,height); cr.clip()
        matrix=self.viewport_matrix(width,height)
        if matrix!=IDENTITY: cr.transform(cairo_mat(matrix))
        self.draw_node(cr,self.node,self.presentation(self.node,{}))
        cr.restore()

def vector_color(value):
    if not isinstance(value,str) or not value.startswith("#"): return None
    h=value[1:]
    try:
        if len(h)==6: return (int(h[0:2],16)/255,int(h[2:4],16)/255,int(h[4:6],16)/255,1.0)
        if len(h)==8: return (int(h[0:2],16)/255,int(h[2:4],16)/255,int(h[4:6],16)/255,int(h[6:8],16)/255)
    except ValueError: return None
    return None
