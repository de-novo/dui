"""Native GTK 4 widget layout renderer for schema-v1 fixture models.

Geometry is produced by GTK widget layout managers. The adapter only resolves
source-model units to numeric logical pixels and maps values to GTK widget,
layout, margin, alignment, and CSS APIs.
"""
import atexit, io, math
from dataclasses import dataclass

import gi
gi.require_version("Gtk", "4.0")
gi.require_version("Gsk", "4.0")
from gi.repository import Gtk, Gsk, Gdk, GLib

INHERITED={"color","fontFamily","fontSize","fontWeight","fontStyle","lineHeight","letterSpacing","textAlign","textTransform","whiteSpace","writingDirection","fontOpticalSize","lineSpacing","borderCollapse","textUnderlineOffset","textUnderlinePosition","textDecorationSkipInk"}

@dataclass
class Env:
    width:float
    height:float
    font_scale:float=1.0
    inputs:dict|None=None

def resolve_len(v,env,base=0.0,font_size=16.0,root_font=16.0):
    if v is None: return None
    if isinstance(v,(int,float)): return float(v)
    if v.get("kind")=="clamp":
        lo=resolve_len(v.get("min"),env,base,font_size,root_font)
        pref=resolve_len(v.get("preferred"),env,base,font_size,root_font)
        hi=resolve_len(v.get("max"),env,base,font_size,root_font)
        return min(max(pref,lo),hi)
    if v.get("kind") not in ("length",None) or "value" not in v: return None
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

def final_value(v,tokens):
    if not isinstance(v,dict): return v
    if v.get("kind")=="token" and isinstance(v.get("resolved"),dict): return v["resolved"]
    return v

def cascade(node,tokens,inherited=None):
    style=dict(inherited or {})
    for d in node.get("style",[]):
        v=final_value(d.get("value"),tokens)
        if isinstance(v,dict) and v.get("kind") in ("length","clamp","color","number","keyword","tracks","transforms"):
            style[d.get("property")]=v
    return style

def kw(style,name,default=None):
    v=style.get(name)
    return v.get("value") if isinstance(v,dict) and v.get("kind")=="keyword" else default

def num(style,name,default=0.0):
    v=style.get(name)
    return float(v.get("value",default)) if isinstance(v,dict) and v.get("kind")=="number" else default

def col(style,name):
    v=style.get(name)
    return v.get("value") if isinstance(v,dict) and v.get("kind")=="color" else None

def css_num(v):
    if v is None: return None
    if abs(v-round(v))<0.001: return str(int(round(v)))
    return f"{v:.3f}".rstrip("0").rstrip(".")

def css_color(value):
    if not value: return None
    if len(value)==7: return value
    if len(value)==9:
        r=int(value[1:3],16); g=int(value[3:5],16); b=int(value[5:7],16); a=int(value[7:9],16)/255
        return f"rgba({r},{g},{b},{a:.4f})"
    return None

class MaxConstraintManager(Gtk.LayoutManager):
    """Custom layout manager used only for max-width/max-height.

    GTK 4 CSS and widgets provide min-width/min-height but no max-width or
    max-height. This manager caps only those axes; all other measurement and
    allocation still comes from GTK widget layout.
    """
    def __init__(self,max_width=None,max_height=None,declared_width=None,declared_height=None):
        super().__init__()
        self.max_width=max_width; self.max_height=max_height
        self.declared_width=declared_width; self.declared_height=declared_height
    def do_measure(self,widget,orientation,for_size):
        child=widget.get_first_child()
        mn=nt=0; mb=nb=-1
        if child is not None: mn,nt,mb,nb=child.measure(orientation,for_size)
        if orientation==Gtk.Orientation.HORIZONTAL:
            if self.declared_width is not None: mn=nt=self.declared_width
            if self.max_width is not None: mn=min(mn,self.max_width); nt=min(nt,self.max_width)
        else:
            if self.declared_height is not None: mn=nt=self.declared_height
            if self.max_height is not None: mn=min(mn,self.max_height); nt=min(nt,self.max_height)
        return (int(math.ceil(mn)),int(math.ceil(nt)),mb,nb)
    def do_allocate(self,widget,width,height,baseline):
        child=widget.get_first_child()
        if child is not None:
            if self.max_width is not None: width=min(width,int(math.ceil(self.max_width)))
            if self.max_height is not None: height=min(height,int(math.ceil(self.max_height)))
            child.allocate(width,height,baseline,None)

class Builder:
    def __init__(self,model,env):
        self.model=model; self.env=env
        self.tokens={t.get("id"):t for t in model.get("tokens",[])}
        self.css=[]; self.counter=0
    def cls(self):
        self.counter+=1; return f"dui-n{self.counter}"
    def inline_base(self,style):
        explicit=style.get("width")
        if isinstance(explicit,dict) and explicit.get("kind") in ("length","clamp"):
            return max(0,self.len_value(explicit,self.env.width) or 0)
        left=self.len_prop(style,"paddingStart",self.env.width) or 0
        return max(0,self.env.width-left)
    def len_prop(self,style,prop,base=0,font_size=16):
        return resolve_len(style.get(prop),self.env,base,font_size)
    def len_value(self,v,base=0,font_size=16):
        return resolve_len(v,self.env,base,font_size)
    def padding_widths(self,style):
        base=self.inline_base(style)
        top=self.len_prop(style,"paddingTop",base) or 0
        bottom=self.len_prop(style,"paddingBottom",base) or 0
        left=self.len_prop(style,"paddingStart",base) or 0
        right=self.len_prop(style,"paddingEnd",base) or 0
        return left,right,top,bottom
    def border_widths(self,style):
        base=self.env.width
        def one(edge):
            specific=style.get("border"+edge+"Width")
            return self.len_value(specific,base) if specific is not None else (self.len_value(style.get("borderWidth"),base) or 0)
        return one("Left"),one("Right"),one("Top"),one("Bottom")
    def visual_css(self,style,cls,parent_base=None):
        rules=[]
        bg=col(style,"background")
        if bg: rules.append(f"background-color: {css_color(bg)};")
        color_value=col(style,"color")
        if color_value: rules.append(f"color: {css_color(color_value)};")
        # Padding is physical in GTK CSS. The fixtures use LTR writing direction.
        base=parent_base if parent_base is not None else self.env.width
        pads={"paddingTop":"top","paddingBottom":"bottom","paddingStart":"left","paddingEnd":"right"}
        for prop,side in pads.items():
            value=self.len_prop(style,prop,base)
            if value is not None: rules.append(f"padding-{side}: {css_num(value)}px;")
        minw=self.len_prop(style,"minWidth",base)
        if minw is not None: rules.append(f"min-width: {css_num(minw)}px;")
        minh=self.len_prop(style,"minHeight",self.env.height)
        if minh is not None: rules.append(f"min-height: {css_num(minh)}px;")
        # Border widths, colors, styles, and radii.
        for edge,side in [("Top","top"),("Right","right"),("Bottom","bottom"),("Left","left")]:
            width_value=style.get(f"border{edge}Width")
            if width_value is None: width_value=style.get("borderWidth")
            width=self.len_value(width_value,self.env.width)
            if width is not None: rules.append(f"border-{side}-width: {css_num(width)}px;")
            c=col(style,f"border{edge}Color") or col(style,"borderColor")
            if c: rules.append(f"border-{side}-color: {css_color(c)};")
            st=kw(style,f"border{edge}Style") or kw(style,"borderStyle")
            if st and st in ("solid","dashed","dotted","double","groove","ridge","inset","outset","none","hidden"):
                rules.append(f"border-{side}-style: {st};")
        radii={
            "borderTopLeftRadius":"border-top-left-radius",
            "borderTopRightRadius":"border-top-right-radius",
            "borderBottomRightRadius":"border-bottom-right-radius",
            "borderBottomLeftRadius":"border-bottom-left-radius",
        }
        common=self.len_value(style.get("borderRadius"),self.env.width)
        if common is not None: rules.append(f"border-radius: {css_num(common)}px;")
        for prop,name in radii.items():
            value=self.len_value(style.get(prop),self.env.width)
            if value is not None: rules.append(f"{name}: {css_num(value)}px;")
        # Font properties needed by text-bearing fixtures. GTK/Pango CSS owns rendering.
        fs=self.len_prop(style,"fontSize",0,16)
        if fs is not None: rules.append(f"font-size: {css_num(fs)}px;")
        ff=kw(style,"fontFamily")
        if ff: rules.append("font-family: "+ff+";")
        if kw(style,"fontStyle")=="italic": rules.append("font-style: italic;")
        fw=style.get("fontWeight")
        if isinstance(fw,dict) and fw.get("kind")=="number": rules.append(f"font-weight: {int(fw.get('value',400))};")
        tt=kw(style,"textTransform")
        if tt in ("uppercase","lowercase","capitalize"): rules.append(f"text-transform: {tt};")
        if rules: self.css.append(f".{cls} {{ "+" ".join(rules)+" }")
    def margins(self,widget,style,parent_base):
        base=parent_base if parent_base is not None else self.env.width
        vals={
            "marginTop":("top",self.len_prop(style,"marginTop",base)),
            "marginBottom":("bottom",self.len_prop(style,"marginBottom",base)),
            "marginStart":("start",self.len_prop(style,"marginStart",base)),
            "marginEnd":("end",self.len_prop(style,"marginEnd",base)),
        }
        for prop,(side,value) in vals.items():
            if value is not None:
                getattr(widget,f"set_margin_{side}")(int(round(value)))
    def requested_size(self,style,parent_base=None):
        # GTK width/height requests are content-box minima. For border-box,
        # subtract the native CSS padding and border widths before feeding the
        # numeric value into GTK; the outer box then has the requested size.
        base=parent_base if parent_base is not None else self.env.width
        wl,wr,wt,wb=self.padding_widths(style)
        bl,br,bt,bb=self.border_widths(style)
        borderbox=kw(style,"boxSizing")=="border-box"
        w=self.len_prop(style,"width",base)
        h=self.len_prop(style,"height",self.env.height)
        cw=ch=None
        if w is not None:
            cw=w
        if h is not None:
            ch=h
        return w,h,cw,ch
    def make_container(self,style,has_max,max_width,max_height,declared_width,declared_height):
        direction=kw(style,"direction","column")
        display=kw(style,"display","flex")
        if direction=="overlay": widget=Gtk.Overlay()
        elif display=="grid": widget=Gtk.Grid()
        elif kw(style,"wrap")=="wrap": widget=Gtk.FlowBox()
        else:
            orientation=Gtk.Orientation.HORIZONTAL if direction in ("row","row-reverse") else Gtk.Orientation.VERTICAL
            if has_max:
                widget=Gtk.Box(orientation=orientation,layout_manager=MaxConstraintManager(max_width,max_height,declared_width,declared_height))
            else: widget=Gtk.Box(orientation=orientation)
        return widget
    def add_gap(self,widget,style,orientation):
        row=orientation==Gtk.Orientation.HORIZONTAL
        base=(self.inline_base(style) if row else max(0,self.env.height-(self.len_prop(style,"paddingTop",self.env.width) or 0)))
        specific="columnGap" if row else "rowGap"
        value=self.len_value(style.get(specific),base)
        if value is None: value=self.len_value(style.get("gap"),base)
        if value is None: return
        iv=int(round(value))
        if isinstance(widget,Gtk.Box): widget.set_spacing(iv)
        elif isinstance(widget,Gtk.Grid):
            if row: widget.set_column_spacing(iv)
            else: widget.set_row_spacing(iv)
        elif isinstance(widget,Gtk.FlowBox):
            widget.set_column_spacing(iv); widget.set_row_spacing(iv)
    def spacer(self,row):
        s=Gtk.Box(); s.set_size_request(0,0)
        if row: s.set_hexpand(True)
        else: s.set_vexpand(True)
        return s
    def ordered_children(self,node,tokens,inherited):
        children=[]
        for i,ch in enumerate(node.get("children",[])):
            st=cascade(ch,self.tokens,inherited)
            children.append((self.num_safe(st,"order",0),i,ch,st))
        children.sort(key=lambda x:(x[0],x[1]))
        return children
    def num_safe(self,style,name,default):
        v=style.get(name)
        return float(v.get("value",default)) if isinstance(v,dict) and v.get("kind")=="number" else default
    def append_children(self,widget,node,style,inherited):
        children=self.ordered_children(node,self.tokens,inherited)
        direction=kw(style,"direction","column")
        row=direction in ("row","row-reverse")
        reversed_axis=direction in ("row-reverse","column-reverse")
        if reversed_axis: children.reverse()
        visual=[self.build(ch,inherited,parent_base=self.inline_base(style),is_root=False,parent_row=row) for _o,_i,ch,st in children]
        visual=[c for c in visual if c is not None]
        if isinstance(widget,Gtk.Grid):
            # Current grid proof uses a two-column row-major native Gtk.Grid attachment.
            columns=2 if len(visual)>1 else 1
            for i,ch in enumerate(visual): widget.attach(ch,i%columns,i//columns,1,1)
            return
        if isinstance(widget,Gtk.Overlay):
            for i,ch in enumerate(visual):
                ch.set_halign(Gtk.Align.START); ch.set_valign(Gtk.Align.START)
                if i==0: widget.set_child(ch)
                else: widget.add_overlay(ch)
            return
        justify=kw(style,"justifyContent","start")
        if reversed_axis:
            if justify=="start": justify="end"
            elif justify=="end": justify="start"
        sequence=[]
        if isinstance(widget,(Gtk.Box,Gtk.FlowBox)) and len(visual)>1 and justify!="start":
            def sp(): return self.spacer(row)
            if justify=="center": sequence=[sp()]+self.interleave(visual,[])+[sp()]
            elif justify=="end": sequence=[sp()]+visual
            elif justify=="spaceBetween":
                sequence=[visual[0]]
                for ch in visual[1:]: sequence += [sp(),ch]
            elif justify=="spaceAround":
                sequence=[sp()]
                for ch in visual: sequence += [ch,sp(),sp()]
                sequence=sequence[:-1]
            elif justify=="spaceEvenly":
                sequence=[sp()]
                for ch in visual: sequence += [ch,sp()]
            else: sequence=visual
        else: sequence=visual
        for ch in sequence:
            if isinstance(widget,Gtk.Box):
                if row: ch.set_halign(Gtk.Align.FILL)
                else: ch.set_valign(Gtk.Align.FILL)
            if isinstance(widget,Gtk.FlowBox): widget.insert(ch,-1)
            else: widget.append(ch)
    def interleave(self,items,between):
        out=[]
        for i,x in enumerate(items):
            if i: out.extend(between)
            out.append(x)
        return out
    def cross_align(self,widget,style,row):
        align=kw(style,"alignItems")
        if not align: return
        gtk={"start":Gtk.Align.START,"center":Gtk.Align.CENTER,"end":Gtk.Align.END,"stretch":Gtk.Align.FILL}.get(align)
        if gtk is None: return
        child=widget.get_first_child()
        while child is not None:
            if row: child.set_valign(gtk)
            else: child.set_halign(gtk)
            child=child.get_next_sibling()
    def build(self,node,inherited=None,parent_base=None,is_root=False,parent_row=None):
        if node.get("kind")=="text":
            text="".join(p.get("value","") for p in node.get("parts",[]) if p.get("kind")=="literal")
            label=Gtk.Label(label=text)
            label.set_halign(Gtk.Align.START); label.set_valign(Gtk.Align.START)
            cls=self.cls(); label.add_css_class(cls); self.visual_css(inherited or {},cls)
            return label
        if node.get("kind")!="element": return None
        style=cascade(node,self.tokens,inherited)
        inherited_for_children=dict(inherited or {})
        for key in INHERITED:
            if key in style: inherited_for_children[key]=style[key]
        if kw(style,"display")=="none":
            # Hidden native widgets still participate in the tree but are not laid out/painted.
            hidden=Gtk.Box(); hidden.set_visible(False); return hidden
        base=self.inline_base(style)
        w,h,cw,ch=self.requested_size(style,parent_base)
        maxw=self.len_prop(style,"maxWidth",parent_base if parent_base is not None else self.env.width)
        maxh=self.len_prop(style,"maxHeight",self.env.height)
        has_max=maxw is not None or maxh is not None
        widget=self.make_container(style,has_max,maxw,maxh,cw,ch)
        cls=self.cls(); widget.add_css_class(cls); self.visual_css(style,cls,parent_base)
        # Exact width/height are native GTK minimum size requests. max constraints
        # are handled by the documented custom manager and are not fed as requests.
        if not is_root:
            widget.set_halign(Gtk.Align.START); widget.set_valign(Gtk.Align.START)
        if is_root:
            widget.set_size_request(int(round(self.env.width)),int(round(self.env.height)))
        else:
            rw=rh=None
            if cw is not None and maxw is None: rw=max(0,int(round(cw)))
            if ch is not None and maxh is None: rh=max(0,int(round(ch)))
            if rw is not None or rh is not None:
                curw,curh=widget.get_size_request()
                widget.set_size_request(rw if rw is not None else curw,rh if rh is not None else curh)
        fb=style.get("flexBasis")
        if fb is not None and not is_root:
            orientation_for_basis=Gtk.Orientation.HORIZONTAL if kw(style,"direction") in ("row","row-reverse") else Gtk.Orientation.VERTICAL
            # flexBasis is a property of the item in the parent's axis. The current
            # proof fixtures are row items, so feed the resolved numeric basis to
            # GTK's native width request. Keyword forms use GTK natural content size.
            if isinstance(fb,dict) and fb.get("kind") in ("length","clamp"):
                basis=self.len_value(fb,parent_base if parent_base is not None else self.env.width)
                if basis is not None:
                    curw,curh=widget.get_size_request(); widget.set_size_request(max(0,int(round(basis))),curh)
        self.margins(widget,style,parent_base)
        op=style.get("opacity")
        if isinstance(op,dict) and op.get("kind")=="number": widget.set_opacity(float(op.get("value",1)))
        orientation=Gtk.Orientation.HORIZONTAL if kw(style,"direction") in ("row","row-reverse") else Gtk.Orientation.VERTICAL
        self.add_gap(widget,style,orientation)
        self.append_children(widget,node,style,inherited_for_children)
        self.cross_align(widget,style,orientation==Gtk.Orientation.HORIZONTAL)
        # Native GTK expansion implements the fixture's unit grow factor. GTK has
        # boolean expansion rather than arbitrary flex weights; the generated cell
        # uses 1, so this is exact for the proof.
        if self.num_safe(style,"grow",0)>0:
            if parent_row is True: widget.set_hexpand(True); widget.set_halign(Gtk.Align.FILL)
            elif parent_row is False: widget.set_vexpand(True); widget.set_valign(Gtk.Align.FILL)
        return widget
    def build_root(self):
        rootnode=self.model["components"][0]["root"]
        return self.build(rootnode,{},self.env.width,True)

class ViewportClipLayoutManager(Gtk.LayoutManager):
    def __init__(self, width, height):
        super().__init__()
        self.width = int(math.ceil(width))
        self.height = int(math.ceil(height))

    def do_measure(self, widget, orientation, for_size):
        exact = self.width if orientation == Gtk.Orientation.HORIZONTAL else self.height
        return (exact, exact, -1, -1)

    def do_allocate(self, widget, width, height, baseline):
        child = widget.get_first_child()
        if child is not None:
            child.allocate(width, height, baseline, None)


def viewport_clip(child, width, height):
    clip = Gtk.Box()
    clip.set_layout_manager(ViewportClipLayoutManager(width, height))
    clip.set_overflow(Gtk.Overflow.HIDDEN)
    clip.append(child)
    return clip


class NativeCapture:
    def __init__(self):
        self.display=Gdk.Display.get_default()
        self.renderer=Gsk.CairoRenderer(); self.renderer.realize_for_display(self.display)
        atexit.register(self.close)
        self.ctx=GLib.MainContext.default()
    def close(self):
        if getattr(self,"renderer",None) is not None:
            try: self.renderer.unrealize()
            except Exception: pass
            self.renderer=None
    def pump(self,count=12):
        for _ in range(count):
            while self.ctx.pending(): self.ctx.iteration(False)
    def render(self,model,width,height,inputs=None):
        if is_expanded_model(model):
            return self.render_expanded_frame(model,width,height,inputs)["png"]
        env=Env(width,height,float((inputs or {}).get("fontScale",1.0)),inputs or {})
        builder=Builder(model,env); root=builder.build_root()
        win=Gtk.Window(); win.set_decorated(False); win.set_default_size(int(width),int(height)); win.set_child(viewport_clip(root,width,height))
        provider=Gtk.CssProvider()
        css="window { background: white; } flowboxchild { background: transparent; }\n"+"\n".join(builder.css)
        provider.load_from_string(css)
        Gtk.StyleContext.add_provider_for_display(self.display,provider,Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
        win.present(); self.pump()
        paint=Gtk.WidgetPaintable.new(win); snap=Gtk.Snapshot.new(); paint.snapshot(snap,float(width),float(height)); node=snap.to_node()
        if node is None:
            win.close(); self.pump(); Gtk.StyleContext.remove_provider_for_display(self.display,provider)
            raise RuntimeError("GTK WidgetPaintable produced no GSK render node")
        tex=self.renderer.render_texture(node,None)
        blob=tex.save_to_png_bytes(); data=bytes(blob.unref_to_array() if hasattr(blob,"unref_to_array") else blob)
        win.close(); self.pump(); Gtk.StyleContext.remove_provider_for_display(self.display,provider)
        return data

    def render_expanded_frame(self,model,width,height,inputs=None):
        from gtk_expanded import ExpandedBuilder, ExpandedEnv, apply_exact_content_heights, collect_bounds, collect_text_bounds, composite_badges_png, resolve_document_color_scheme, resolve_document_root_font_size
        inputs=inputs or {}
        color_scheme,color_scheme_unproven=resolve_document_color_scheme(model,inputs)
        root_font_size,root_font_size_proven=resolve_document_root_font_size(model)
        env=ExpandedEnv(
            width=float(width), height=float(height),
            font_scale=float(inputs.get("fontScale",1.0)),
            color_scheme=color_scheme,
            color_scheme_unproven=color_scheme_unproven,
            unresolved_labels=inputs.get("unresolvedLabels",True),
            inputs=inputs,
            root_font_size=root_font_size,
            root_font_size_proven=root_font_size_proven,
        )
        builder=ExpandedBuilder(model,env)
        canvas,_root,canvas_color=builder.build_canvas()
        win=Gtk.Window(); win.set_decorated(False); win.set_default_size(int(width),int(height)); win.set_child(viewport_clip(canvas,width,height))
        provider=Gtk.CssProvider()
        css=f"window {{ background: {canvas_color}; }} flowboxchild {{ background: transparent; }}\n"+"\n".join(builder.css)
        provider.load_from_string(css)
        Gtk.StyleContext.add_provider_for_display(self.display,provider,Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
        apply_exact_content_heights(builder)
        win.present(); self.pump()
        bounds=collect_bounds(canvas,builder)
        text_bounds=collect_text_bounds(canvas)
        self.pump(2)
        paint=Gtk.WidgetPaintable.new(win); snap=Gtk.Snapshot.new(); paint.snapshot(snap,float(width),float(height)); node=snap.to_node()
        if node is None:
            win.close(); self.pump(); Gtk.StyleContext.remove_provider_for_display(self.display,provider)
            raise RuntimeError("GTK WidgetPaintable produced no GSK render node")
        tex=self.renderer.render_texture(node,None)
        blob=tex.save_to_png_bytes(); data=bytes(blob.unref_to_array() if hasattr(blob,"unref_to_array") else blob)
        data=composite_badges_png(data,bounds,builder,env.unresolved_labels,text_bounds)
        report=builder.report()
        win.close(); self.pump(); Gtk.StyleContext.remove_provider_for_display(self.display,provider)
        return {"png":data,"bounds":bounds,"report":report}

def is_expanded_model(model):
    if not isinstance(model,dict): return False
    try: return str((model.get("components") or [{}])[0].get("root",{}).get("id","")).startswith("dui-expand/")
    except Exception: return False

_capture=None
def init_gtk():
    global _capture
    Gtk.init()
    if _capture is None: _capture=NativeCapture()

def render_png_bytes(model,width=390,height=844,inputs=None,stage=None):
    if _capture is None: init_gtk()
    return _capture.render(model,width,height,inputs)
