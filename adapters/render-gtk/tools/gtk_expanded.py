"""Expanded schema-v1 model rendering with GTK 4 widgets.

The input of this module is the artifact produced by ``dui expand``. It uses
GTK layout managers for ordinary boxes, grids, overlays and wrapping content.
Custom layout is limited to the single-child exact constraint box used for
max-width/max-height, because GTK has min-width/min-height CSS but no public
maximum-size constraint for a widget.
"""
from __future__ import annotations

import copy, math
from dataclasses import dataclass, field
from typing import Any

import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib
try:
    from gi.repository import Pango
except Exception:  # pragma: no cover - introspection always exists on the VM
    Pango = None

from gtk_native import css_color, css_num

INHERITED = {
    "borderCollapse", "color", "fontFamily", "fontSize", "fontStyle",
    "fontWeight", "letterSpacing", "lineHeight", "textAlign",
    "textTransform", "whiteSpace", "writingDirection",
}

# UA fallback facts encoded by this renderer. They are deliberately small and
# explicit; everything not listed here keeps GTK/initial behavior and is not
# invented. LinkText follows the web reference's light-scheme realization,
# documented in WHATWG HTML Rendering §15.3.4.
UA_LINK_COLOR = "#0000ee"
UA_BLOCK_TAGS = {
    "address", "article", "aside", "blockquote", "body", "dd", "details", "div",
    "dl", "dt", "fieldset", "figcaption", "figure", "footer", "form", "h1", "h2",
    "h3", "h4", "h5", "h6", "header", "hr", "html", "li", "main", "nav", "ol",
    "p", "pre", "section", "summary", "ul",
}
UA_INLINE_BLOCK_TAGS = {"button", "input", "meter", "progress", "select", "textarea"}
UA_BOLD_TAGS = {"b", "strong", "th"}
UA_ITALIC_TAGS = {"cite", "dfn", "em", "i", "var"}

LAYOUT_OR_VISUAL_PROPERTIES = {
    "alignItems", "justifyContent", "direction", "display", "wrap", "grow", "shrink",
    "flexBasis", "order", "rowGap", "columnGap", "gap",
    "paddingTop", "paddingBottom", "paddingStart", "paddingEnd",
    "marginTop", "marginBottom", "marginStart", "marginEnd",
    "width", "height", "minWidth", "maxWidth", "minHeight", "maxHeight",
    "color", "background", "opacity", "fontFamily", "fontSize", "fontWeight",
    "fontStyle", "lineHeight", "letterSpacing", "textAlign", "textDecorationLine",
    "textTransform", "whiteSpace", "writingDirection",
    "borderRadius", "borderWidth", "borderColor", "borderStyle",
    "borderTopLeftRadius", "borderTopRightRadius", "borderBottomRightRadius", "borderBottomLeftRadius",
    "borderTopWidth", "borderRightWidth", "borderBottomWidth", "borderLeftWidth",
    "borderTopColor", "borderRightColor", "borderBottomColor", "borderLeftColor",
    "borderTopStyle", "borderRightStyle", "borderBottomStyle", "borderLeftStyle",
    "overflowX", "overflowY", "position", "top", "right", "bottom", "left",
}

PARTIAL_REASONS = {
    "display": "GTK has no exact CSS inline/table display mode; nearest native box or flow layout is used",
    "order": "GTK boxes have no order field; children are sorted before insertion",
    "position": "GTK widget layout has no CSS relative/sticky positioning; offsets are approximated or omitted",
    "top": "CSS offsets require a positioned containing block, which GTK layout managers do not expose",
    "right": "CSS offsets require a positioned containing block, which GTK layout managers do not expose",
    "bottom": "CSS offsets require a positioned containing block, which GTK layout managers do not expose",
    "left": "CSS offsets require a positioned containing block, which GTK layout managers do not expose",
    "overflowX": "GTK clipping is widget-wide, not independently per axis",
    "overflowY": "GTK clipping is widget-wide, not independently per axis",
}

HARD_UNRENDERABLE_REASONS = {
    "gridColumnMinimum": "automatic responsive grid tracks have no exact GTK auto-fit API",
    "gridTemplateColumns": "Gtk.Grid exposes cell attachment, not CSS track lists",
    "gridTemplateRows": "Gtk.Grid exposes cell attachment, not CSS track lists",
    "gridColumnStart": "Gtk.Grid attachment is integer cells, not CSS line placement",
    "gridColumnSpan": "GTK cell spans do not implement CSS grid placement semantics",
    "gridRowStart": "Gtk.Grid attachment is integer cells, not CSS line placement",
    "gridRowSpan": "GTK cell spans do not implement CSS grid placement semantics",
    "transform": "GTK widget allocation transforms do not implement ordered CSS paint transforms",
    "transformOriginX": "GTK widget allocation transforms have no CSS transform-origin API",
    "transformOriginY": "GTK widget allocation transforms have no CSS transform-origin API",
    "isolation": "GTK has no explicit CSS stacking-context isolation property",
    "zIndex": "GTK widget layout has no CSS z-index field",
    "backdropBlur": "GTK CSS has no backdrop blur filter for arbitrary widgets",
    "dotRadius": "repeating dot-pattern backgrounds have no native GTK CSS fill API",
    "dotColor": "repeating dot-pattern backgrounds have no native GTK CSS fill API",
    "tileWidth": "repeating dot-pattern backgrounds have no native GTK CSS fill API",
    "tileHeight": "repeating dot-pattern backgrounds have no native GTK CSS fill API",
    "shadowX": "GTK CSS box-shadow serialization differs from the neutral shadow fields",
    "shadowY": "GTK CSS box-shadow serialization differs from the neutral shadow fields",
    "shadowBlur": "GTK CSS box-shadow serialization differs from the neutral shadow fields",
    "shadowSpread": "GTK CSS box-shadow serialization differs from the neutral shadow fields",
    "shadowColor": "GTK CSS box-shadow serialization differs from the neutral shadow fields",
    "boxShadow": "GTK CSS box-shadow supports a subset of CSS shadow syntax only",
    "verticalAlign": "GTK box/flow layout has no CSS inline vertical-align",
    "borderCollapse": "GTK has no HTML table border-collapse layout",
    "fontOpticalSize": "GTK font CSS exposes variation settings but not the CSS optical-size shorthand semantics",
    "lineSpacing": "GTK exposes line-height, not independent line spacing",
}

@dataclass
class ExpandedEnv:
    width: float
    height: float
    font_scale: float = 1.0
    color_scheme: str = "light"
    color_scheme_unproven: bool = False
    unresolved_labels: bool = True
    inputs: dict[str, Any] = field(default_factory=dict)
    root_font_size: float = 16.0
    root_font_size_proven: bool = False

@dataclass
class Computed:
    values: dict[str, Any]
    issues: list[dict[str, Any]]
    declared: set[str]

def truthy(value):
    if value is None or value is False: return False
    if value == 0 or value == "": return False
    return True

def lookup(value, path):
    cur = value
    for part in path or []:
        if not isinstance(cur, (dict, list)): return None
        try: cur = cur[part]
        except Exception: return None
    return cur

def eval_expr(expr, scope=None):
    if not isinstance(expr, dict): return None
    kind = expr.get("kind")
    if kind == "literal": return expr.get("value")
    if kind == "undefined": return None
    if kind == "slot":
        slots = (scope or {}).get("slots", {})
        value = slots.get(expr.get("slot"))
        return lookup(value, expr.get("path"))
    if kind == "context":
        contexts = (scope or {}).get("contexts", {})
        value = contexts.get(expr.get("context"))
        return lookup(value, expr.get("path"))
    if kind == "array": return [eval_expr(x, scope) for x in expr.get("items", [])]
    if kind == "object": return {k: eval_expr(v, scope) for k, v in (expr.get("properties") or {}).items()}
    if kind == "record":
        base = eval_expr(expr.get("base"), scope)
        out = dict(base) if isinstance(base, dict) else {}
        out.update({k: eval_expr(v, scope) for k, v in (expr.get("fields") or {}).items()})
        return out
    if kind in ("index", "optionalIndex"):
        obj = eval_expr(expr.get("object"), scope)
        key = eval_expr(expr.get("key"), scope)
        if obj is None and kind == "optionalIndex": return None
        try: return obj[str(key)] if isinstance(obj, dict) else obj[int(key)]
        except Exception: return None
    if kind == "conditional":
        return eval_expr(expr.get("consequent") if truthy(eval_expr(expr.get("condition"), scope)) else expr.get("alternate"), scope)
    if kind == "unary":
        v = eval_expr(expr.get("value"), scope)
        op = expr.get("operator")
        if op == "!": return not truthy(v)
        try:
            if op == "-": return -float(v)
            if op == "+": return float(v)
        except Exception: return None
    if kind == "binary":
        left = eval_expr(expr.get("left"), scope); right = eval_expr(expr.get("right"), scope)
        op = expr.get("operator")
        try:
            if op == "===": return left == right
            if op == "!==": return left != right
            if op == "==": return left == right
            if op == "!=": return left != right
            if op == "<": return float(left) < float(right)
            if op == "<=": return float(left) <= float(right)
            if op == ">": return float(left) > float(right)
            if op == ">=": return float(left) >= float(right)
            if op == "+": return left + right if isinstance(left, (int, float)) and isinstance(right, (int, float)) else str(left or "") + str(right or "")
            if op == "-": return left - right
            if op == "*": return left * right
            if op == "/": return left / right
            if op == "%": return left % right
            if op == "&&": return right if truthy(left) else left
            if op == "||": return left if truthy(left) else right
            if op == "??": return right if left is None else left
        except Exception: return None
    if kind == "viewportMatches":
        width = float((scope or {}).get("viewport_width", 0))
        mn = length_px(expr.get("minWidth"), (scope or {}).get("env"), percent_base=width)
        mx = length_px(expr.get("maxWidth"), (scope or {}).get("env"), percent_base=width)
        return (mn is None or width >= mn) and (mx is None or width <= mx)
    return None

def length_px(value, env, font_size=16.0, percent_base=0.0):
    if not isinstance(value, dict): return None
    if value.get("kind") == "clamp":
        lo = length_px(value.get("min"), env, font_size, percent_base)
        pref = length_px(value.get("preferred"), env, font_size, percent_base)
        hi = length_px(value.get("max"), env, font_size, percent_base)
        if lo is None or pref is None or hi is None: return None
        return min(max(pref, lo), hi)
    if value.get("kind") not in ("length", None) or "value" not in value: return None
    try: n = float(value.get("value", 0))
    except Exception: return None
    unit = value.get("unit", "px")
    if unit in ("px", "dp"): return n
    if unit == "pt": return n * 96 / 72
    if unit == "sp": return n * env.font_scale
    if unit == "rem": return n * env.root_font_size
    if unit == "em": return n * font_size
    if unit == "percent": return percent_base * n / 100
    if unit in ("vw", "svw", "lvw", "dvw"): return env.width * n / 100
    if unit in ("vh", "svh", "lvh", "dvh"): return env.height * n / 100
    if unit == "vmin": return min(env.width, env.height) * n / 100
    if unit == "vmax": return max(env.width, env.height) * n / 100
    return None

def issue(property_name, text, reason, unrenderable=False):
    return {"property": property_name, "text": str(text), "reason": str(reason), "unrenderable": bool(unrenderable)}

def resolve_value(value, prop, parent_values, tokens, env, font_size=16.0, percent_base=0.0, depth=0):
    if not isinstance(value, dict):
        return None, issue(prop, prop, "missing or invalid value")
    kind = value.get("kind")
    if kind == "unresolved":
        return None, issue(prop, value.get("text", prop), value.get("reason", "unresolved"))
    if depth > 8:
        return None, issue(prop, prop, "token recursion")
    if kind == "token":
        resolved = value.get("resolved")
        if resolved is None:
            token = tokens.get(value.get("token")) or {}
            resolved = token.get("value")
        if resolved is None:
            return None, issue(prop, value.get("token", prop), "missing token")
        return resolve_value(resolved, prop, parent_values, tokens, env, font_size, percent_base, depth + 1)
    if kind == "keyword" and value.get("value") == "inherit":
        inherited = parent_values.get(prop)
        if inherited is None:
            return None, issue(prop, "inherit", "no inherited value")
        return inherited, None
    if kind in ("length", "clamp", "color", "number", "keyword", "tracks", "transforms"):
        return value, None
    return None, issue(prop, prop, f"unsupported value kind {kind}")

def condition_applies(cond, env, scope=None):
    if not isinstance(cond, dict): return True
    if cond.get("minWidth") is not None:
        v = length_px(cond.get("minWidth"), env, percent_base=env.width)
        if v is None or env.width < v: return False
    if cond.get("maxWidth") is not None:
        v = length_px(cond.get("maxWidth"), env, percent_base=env.width)
        if v is None or env.width > v: return False
    if cond.get("colorScheme") and cond.get("colorScheme") != env.color_scheme: return False
    if cond.get("interaction"): return False
    if cond.get("expr") is not None:
        value = eval_expr(cond.get("expr"), scope or {"env": env, "viewport_width": env.width})
        if "equals" in cond and cond.get("equals") is not None: return value == cond.get("equals")
        return truthy(value)
    return True

def compute_style(node, parent_values, tokens, env, scope=None):
    values = {k: v for k, v in parent_values.items() if k in INHERITED}
    issues=[]; declared=set()
    parent_font = length_px(parent_values.get("fontSize"), env, percent_base=env.width) or env.root_font_size
    for decl in node.get("style", []) or []:
        if not condition_applies(decl.get("when"), env, scope): continue
        prop = str(decl.get("property", ""))
        value, err = resolve_value(decl.get("value"), prop, parent_values, tokens, env, parent_font, env.width)
        if err:
            issues.append(err)
            continue
        values[prop] = value
        declared.add(prop)
    for entry in node.get("unresolvedStyle", []) or []:
        issues.append(issue("unmappedStyle", entry.get("text", "unmapped style"), entry.get("reason", "unresolved style")))
    return Computed(values, issues, declared)

def kw(values, name, default=None):
    v = values.get(name)
    return v.get("value") if isinstance(v, dict) and v.get("kind") == "keyword" else default

def num(values, name, default=None):
    v = values.get(name)
    try: return float(v.get("value")) if isinstance(v, dict) and v.get("kind") == "number" else default
    except Exception: return default

def col(values, name):
    v = values.get(name)
    return v.get("value") if isinstance(v, dict) and v.get("kind") == "color" else None

def transparent(color):
    if not color: return True
    c = color.strip().lower().replace(" ", "")
    return c == "transparent" or (len(c) == 9 and c.endswith("00")) or c in ("rgba(0,0,0,0)",)

def ua_display(tag):
    t = (tag or "div").lower()
    if t in UA_BLOCK_TAGS: return "block"
    if t in UA_INLINE_BLOCK_TAGS: return "inline-block"
    return "inline"

def apply_ua_defaults(node, computed):
    tag = (node.get("tag") or "").lower()
    if tag == "a" or node.get("role") == "link":
        if "color" not in computed.declared:
            computed.values["color"] = {"kind": "color", "value": UA_LINK_COLOR}
        if "textDecorationLine" not in computed.declared:
            computed.values["textDecorationLine"] = {"kind": "keyword", "value": "underline"}
    if tag in UA_BOLD_TAGS and "fontWeight" not in computed.declared:
        computed.values["fontWeight"] = {"kind": "number", "value": 700}
    if tag in UA_ITALIC_TAGS and "fontStyle" not in computed.declared:
        computed.values["fontStyle"] = {"kind": "keyword", "value": "italic"}

def text_content(node, scope):
    out=[]; unresolved=[]
    for part in node.get("parts", []) or []:
        value = eval_expr(part, scope)
        if part.get("kind") == "literal" and value is None: value = part.get("value")
        if isinstance(value, str): out.append(value)
        elif isinstance(value, (int, float, bool)): out.append(str(value).lower() if isinstance(value,bool) else str(value))
        elif value is not None: out.append(str(value))
        else: unresolved.append(str(part.get("kind", "unknown")))
    if unresolved: return None, "opaque text (" + ", ".join(unresolved) + ")"
    return "".join(out), None

def node_inlineish(node):
    if node.get("kind") in ("text", "placeholder"): return True
    if node.get("kind") != "element": return False
    display = None
    for d in reversed(node.get("style", []) or []):
        if d.get("property") == "display" and isinstance(d.get("value"), dict) and d["value"].get("kind") == "keyword":
            display = d["value"].get("value"); break
    if display in ("flex", "grid", "block", "none"): return False
    if display in ("inline", "inline-block", "inline-flex"): return True
    return (node.get("tag") or "").lower() not in UA_BLOCK_TAGS

def physical_edges(values, prefix, env, font_size, percent_base):
    top = length_px(values.get(prefix+"Top"), env, font_size, percent_base) or 0
    bottom = length_px(values.get(prefix+"Bottom"), env, font_size, percent_base) or 0
    start = length_px(values.get(prefix+"Start"), env, font_size, percent_base) or 0
    end = length_px(values.get(prefix+"End"), env, font_size, percent_base) or 0
    rtl = kw(values, "writingDirection", "ltr") == "rtl"
    return (end if rtl else start), (start if rtl else end), top, bottom

def edge_width(values, edge, env, font_size, percent_base):
    v = values.get(f"border{edge}Width", values.get("borderWidth"))
    return length_px(v, env, font_size, percent_base) or 0

def font_size(values, env):
    return length_px(values.get("fontSize"), env, percent_base=env.width) or env.root_font_size

def pango_rgb(value):
    if not isinstance(value,str) or not value.startswith("#"): return None
    h=value[1:]
    try:
        if len(h)==3:
            r,g,b=[int(ch*2,16) for ch in h]; a=255
        elif len(h)>=6:
            r,g,b=int(h[0:2],16),int(h[2:4],16),int(h[4:6],16); a=int(h[6:8],16) if len(h)>=8 else 255
        else: return None
    except ValueError: return None
    return r*257,g*257,b*257,a*257

def first_family(value):
    if not isinstance(value, dict): return None
    return str(value.get("value", ""))


class ExactBinLayoutManager(Gtk.LayoutManager):
    """Single-child exact-size box used only because GTK lacks max-width/max-height.

    The child keeps its own native Gtk.Box/Grid/FlowBox/Overlay layout manager;
    this manager merely gives the already-resolved outer constraint to GTK's
    parent layout and allocates the child into that box.
    """
    def __init__(self):
        super().__init__(); self.exact_width=None; self.exact_height=None
    def set_exact(self,width=None,height=None):
        self.exact_width=width; self.exact_height=height
    def do_measure(self,widget,orientation,for_size):
        exact=self.exact_width if orientation==Gtk.Orientation.HORIZONTAL else self.exact_height
        if exact is not None:
            v=int(math.ceil(exact)); return v,v,-1,-1
        child=widget.get_first_child()
        if child is not None:
            if orientation==Gtk.Orientation.VERTICAL and self.exact_width is not None and (for_size is None or for_size<0):
                for_size=int(math.ceil(self.exact_width))
            return child.measure(orientation,for_size)
        return 0,0,-1,-1
    def do_allocate(self,widget,width,height,baseline):
        child=widget.get_first_child()
        if child is not None: child.allocate(width,height,baseline,None)

def resolve_document_color_scheme(model, inputs):
    explicit=(inputs or {}).get("colorScheme")
    if explicit in ("light","dark"):
        return explicit, False
    proven=((model.get("documentStyle") or {}).get("colorScheme"))
    if proven in ("light","dark"):
        return proven, False
    return "light", True

def resolve_document_root_font_size(model):
    value=((model.get("documentStyle") or {}).get("rootFontSize"))
    if isinstance(value,dict) and value.get("unit")=="px":
        try:
            size=float(value.get("value",0))
            if math.isfinite(size) and size>0: return size, True
        except Exception: pass
    return 16.0, False

class ExpandedBuilder:
    def __init__(self, model, env):
        self.model=model; self.env=env
        self.tokens={t.get("id"):t for t in model.get("tokens",[]) if isinstance(t,dict)}
        self.css=[]; self.counter=0; self.records=[]; self.unresolved=[]; self.unrenderable=[]
        self.scope={"env":env,"viewport_width":env.width,"slots":env.inputs.get("slots",{}),"contexts":env.inputs}
    def cls(self):
        self.counter += 1; return f"dui-x{self.counter}"
    def add_issue(self, item):
        (self.unrenderable if item.get("unrenderable") else self.unresolved).append(dict(item))
    def lenv(self, value, base=None, fs=16.0):
        return length_px(value, self.env, fs, self.env.width if base is None else base)
    def unsupported_issues(self, computed):
        out=[]
        for prop in sorted(computed.declared):
            if prop in HARD_UNRENDERABLE_REASONS:
                out.append(issue(prop, prop, "unrenderable: "+HARD_UNRENDERABLE_REASONS[prop], True))
            elif prop in PARTIAL_REASONS:
                # The approximation is painted but the exact CSS feature is honestly reported.
                if prop == "display" and kw(computed.values,"display") in (None,"block","flex","grid","none"): continue
                if prop == "overflowX" and kw(computed.values,"overflowX") in (None,"visible"): continue
                if prop == "overflowY" and kw(computed.values,"overflowY") in (None,"visible"): continue
                if prop in ("top","right","bottom","left") and kw(computed.values,"position") in (None,"static"): continue
                out.append(issue(prop, prop, "unrenderable: "+PARTIAL_REASONS[prop], True))
            elif prop not in LAYOUT_OR_VISUAL_PROPERTIES and prop not in INHERITED:
                out.append(issue(prop, prop, "unrenderable: no native GTK or CSS-in-GTK API", True))
        return out
    def visual_css(self, values, clsname, issues):
        rules=[]; fs=font_size(values,self.env)
        color=col(values,"color")
        if color: rules.append(f"color: {css_color(color)};")
        bg=col(values,"background")
        if bg: rules.append(f"background-color: {css_color(bg)};")
        left,right,top,bottom=physical_edges(values,"padding",self.env,fs,self.env.width)
        for side,val in (("left",left),("right",right),("top",top),("bottom",bottom)):
            if val: rules.append(f"padding-{side}: {css_num(val)}px;")
        for prop,cssprop,base in (("minWidth","min-width",self.env.width),("minHeight","min-height",self.env.height)):
            v=length_px(values.get(prop),self.env,fs,base)
            if v is not None: rules.append(f"{cssprop}: {css_num(max(0,v))}px;")
        for edge,side in (("Top","top"),("Right","right"),("Bottom","bottom"),("Left","left")):
            width_value=values.get(f"border{edge}Width",values.get("borderWidth"))
            width=length_px(width_value,self.env,fs,self.env.width)
            if width is not None: rules.append(f"border-{side}-width: {css_num(width)}px;")
            color_value=col(values,f"border{edge}Color") or col(values,"borderColor")
            if color_value: rules.append(f"border-{side}-color: {css_color(color_value)};")
            style=kw(values,f"border{edge}Style") or kw(values,"borderStyle")
            if style in ("solid","dashed","dotted","double","groove","ridge","inset","outset","none","hidden"):
                rules.append(f"border-{side}-style: {style};")
        radius=length_px(values.get("borderRadius"),self.env,fs,self.env.width)
        if radius is not None: rules.append(f"border-radius: {css_num(radius)}px;")
        for prop,cssprop in (("borderTopLeftRadius","border-top-left-radius"),("borderTopRightRadius","border-top-right-radius"),("borderBottomRightRadius","border-bottom-right-radius"),("borderBottomLeftRadius","border-bottom-left-radius")):
            v=length_px(values.get(prop),self.env,fs,self.env.width)
            if v is not None: rules.append(f"{cssprop}: {css_num(v)}px;")
        if "fontSize" in values: rules.append(f"font-size: {css_num(fs)}px;")
        family=kw(values,"fontFamily")
        if family: rules.append("font-family: "+family+";")
        if kw(values,"fontStyle")=="italic": rules.append("font-style: italic;")
        weight=num(values,"fontWeight")
        if weight is not None: rules.append(f"font-weight: {int(round(weight))};")
        spacing=length_px(values.get("letterSpacing"),self.env,fs,self.env.width)
        if spacing is not None: rules.append(f"letter-spacing: {css_num(spacing)}px;")
        line_height=length_px(values.get("lineHeight"),self.env,fs,self.env.width)
        if line_height is not None: rules.append(f"line-height: {css_num(line_height)}px;")
        elif isinstance(values.get("lineHeight"),dict) and values["lineHeight"].get("kind")=="number":
            rules.append(f"line-height: {css_num(float(values['lineHeight'].get('value',1))*fs)}px;")
        deco=kw(values,"textDecorationLine")
        if deco in ("underline","line-through","overline","none"): rules.append(f"text-decoration-line: {deco};")
        transform=kw(values,"textTransform")
        if transform in ("uppercase","lowercase","capitalize","none"): rules.append(f"text-transform: {transform};")
        if issues:
            rules.append("outline-width: 1px; outline-style: dashed; outline-color: #d97706; outline-offset: 1px;")
        if rules: self.css.append(f".{clsname} {{ "+" ".join(rules)+" }")
    def apply_margins(self, widget, values):
        fs=font_size(values,self.env)
        # Gtk.Widget margin-start/end are logical edges and follow the widget's
        # text direction natively, including RTL.
        start=length_px(values.get("marginStart"),self.env,fs,self.env.width) or 0
        end=length_px(values.get("marginEnd"),self.env,fs,self.env.width) or 0
        top=length_px(values.get("marginTop"),self.env,fs,self.env.width) or 0
        bottom=length_px(values.get("marginBottom"),self.env,fs,self.env.width) or 0
        widget.set_margin_start(int(round(start))); widget.set_margin_end(int(round(end)))
        widget.set_margin_top(int(round(top))); widget.set_margin_bottom(int(round(bottom)))
    def make_container(self, values, node):
        display=kw(values,"display") or ua_display(node.get("tag"))
        direction=kw(values,"direction")
        if direction == "overlay": return Gtk.Overlay(), "overlay", display
        if display == "grid": return Gtk.Grid(), "grid", display
        if display in ("flex","inline-flex") or direction in ("row","column"):
            horizontal = direction != "column"
            return Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL if horizontal else Gtk.Orientation.VERTICAL), "flex", display
        children=node.get("children",[]) or []
        if children and all(node_inlineish(ch) for ch in children):
            flow=Gtk.FlowBox(); flow.set_selection_mode(Gtk.SelectionMode.NONE); flow.set_homogeneous(False)
            return flow, "flow", display
        return Gtk.Box(orientation=Gtk.Orientation.VERTICAL), "block", display
    def add_gap(self, widget, values, kind):
        fs=font_size(values,self.env)
        gap=length_px(values.get("gap"),self.env,fs,self.env.width) or 0
        rowgap=length_px(values.get("rowGap"),self.env,fs,self.env.width)
        colgap=length_px(values.get("columnGap"),self.env,fs,self.env.width)
        rowgap=gap if rowgap is None else rowgap; colgap=gap if colgap is None else colgap
        if isinstance(widget,Gtk.Box): widget.set_spacing(int(round(colgap if widget.get_orientation()==Gtk.Orientation.HORIZONTAL else rowgap)))
        elif isinstance(widget,Gtk.Grid): widget.set_row_spacing(int(round(rowgap))); widget.set_column_spacing(int(round(colgap)))
        elif isinstance(widget,Gtk.FlowBox): widget.set_row_spacing(int(round(rowgap))); widget.set_column_spacing(int(round(colgap)))
    def edge_extras(self, values, horizontal):
        fs=font_size(values,self.env)
        pl,pr,pt,pb=physical_edges(values,"padding",self.env,fs,self.env.width)
        if horizontal:
            return pl+pr+edge_width(values,"Left",self.env,fs,self.env.width)+edge_width(values,"Right",self.env,fs,self.env.width)
        return pt+pb+edge_width(values,"Top",self.env,fs,self.env.width)+edge_width(values,"Bottom",self.env,fs,self.env.width)
    def sizing(self, widget, values, is_root=False, parent_base=None):
        fs=font_size(values,self.env); borderbox=kw(values,"boxSizing")=="border-box"
        parent_base=self.env.width if parent_base is None else parent_base
        def horizontal_extra(): return self.edge_extras(values,True)
        def vertical_extra(): return self.edge_extras(values,False)
        def outer_length(prop,base,horizontal=True):
            raw=values.get(prop)
            if isinstance(raw,dict) and raw.get("kind")=="keyword":
                if raw.get("value") in ("fill",) and horizontal: v=base
                else: return None
            else:
                v=length_px(raw,self.env,fs,base)
            if v is None: return None
            extra=(horizontal_extra() if horizontal else vertical_extra())
            # gtk_widget_set_size_request is a total widget request: unlike GTK CSS
            # min-width, it includes padding and border. CSS content-box lengths
            # therefore need the resolved edge sum added; border-box lengths do not.
            return max(0,v if borderbox else v+extra)
        maxw=outer_length("maxWidth",self.env.width,True); maxh=outer_length("maxHeight",self.env.height,False)
        width_value=values.get("width")
        height_value=values.get("height")
        width_keyword=kw(values,"width"); height_keyword=kw(values,"height")
        reqw=reqh=None
        if width_keyword == "fill":
            reqw=max(0,parent_base)
        elif width_keyword == "fit": pass
        elif isinstance(width_value,dict):
            reqw=outer_length("width",parent_base,True)
        if reqw is not None and maxw is not None: reqw=min(reqw,maxw)
        if height_keyword == "fill":
            if maxh is not None: reqh=maxh
            else: widget.set_vexpand(True); widget.set_valign(Gtk.Align.FILL)
        elif isinstance(height_value,dict) and height_value.get("unit")!="percent":
            reqh=outer_length("height",self.env.height,False)
            if reqh is not None and maxh is not None: reqh=min(reqh,maxh)
        if reqw is not None or reqh is not None:
            curw,curh=widget.get_size_request()
            widget.set_size_request(int(round(reqw)) if reqw is not None else curw, int(round(reqh)) if reqh is not None else curh)
        # min sizes are emitted in CSS by visual_css. No duplicate widget request is needed.
        return reqw,reqh
    def estimate_content_width(self, values, parent_base):
        fs=font_size(values,self.env); extra=self.edge_extras(values,True)
        width=values.get("width"); width_keyword=kw(values,"width")
        if width_keyword in ("fill",): border=parent_base
        elif isinstance(width,dict):
            raw=length_px(width,self.env,fs,parent_base)
            if raw is None: border=parent_base
            else: border=raw if kw(values,"boxSizing")=="border-box" else raw+extra
        else: border=parent_base
        maxv=values.get("maxWidth")
        maxraw=length_px(maxv,self.env,fs,self.env.width)
        if maxraw is not None:
            maxborder=maxraw if kw(values,"boxSizing")=="border-box" else maxraw+extra
            border=min(border,maxborder)
        return max(0,border-extra)
    def sort_children(self, node, values):
        children=list(enumerate(node.get("children",[]) or []))
        def order(pair):
            index,ch=pair
            # Child order is only known after style computation. Sorting by the raw
            # declaration is sufficient for numeric literals; unsupported expressions remain stable.
            raw=0
            for d in reversed(ch.get("style",[]) or []):
                if d.get("property")=="order" and isinstance(d.get("value"),dict) and d["value"].get("kind")=="number":
                    raw=d["value"].get("value",0); break
            return raw,index
        children.sort(key=order)
        if kw(values,"writingDirection")=="rtl" and (kw(values,"direction") or "row")=="row" and (kw(values,"display") in ("flex","inline-flex")):
            children.reverse()
        return [ch for _i,ch in children]
    def append_children(self, widget, node, values, kind, parent_base=None):
        children=[]; parent_row=False
        if isinstance(widget,Gtk.Box): parent_row=widget.get_orientation()==Gtk.Orientation.HORIZONTAL
        for ch in self.sort_children(node,values):
            built=self.build(ch,values,parent_row,self.estimate_content_width(values,self.env.width if parent_base is None else parent_base))
            if built is not None: children.append(built)
        if isinstance(widget,Gtk.Grid):
            # CSS grid auto-flow row with no explicit tracks: one item per row in one column.
            # A stretch-aligned grid item also makes the single auto track consume
            # the grid container's inline space in CSS. Gtk.Grid only does that
            # when the child is allowed to expand.
            for i,ch in enumerate(children):
                if ch.get_halign()==Gtk.Align.FILL: ch.set_hexpand(True)
                widget.attach(ch,0,i,1,1)
            return
        if isinstance(widget,Gtk.Overlay):
            for i,ch in enumerate(children):
                ch.set_halign(Gtk.Align.START); ch.set_valign(Gtk.Align.START)
                if i==0: widget.set_child(ch)
                else: widget.add_overlay(ch)
            return
        visual=list(children)
        justify=kw(values,"justifyContent","start")
        horizontal=parent_row
        if isinstance(widget,Gtk.Box) and len(visual)>1 and justify!="start":
            def spacer():
                s=Gtk.Box(); s.set_size_request(0,0)
                if horizontal: s.set_hexpand(True)
                else: s.set_vexpand(True)
                return s
            if justify=="center": visual=[spacer()]+visual+[spacer()]
            elif justify=="end": visual=[spacer()]+visual
            elif justify=="spaceBetween":
                first=[visual[0]]; rest=[]
                for ch in visual[1:]: rest += [spacer(),ch]
                visual=first+rest
            elif justify in ("spaceAround","spaceEvenly"):
                visual=[spacer()]+sum(([ch,spacer()] for ch in visual),[])
        for ch in visual:
            if isinstance(widget,Gtk.FlowBox): widget.insert(ch,-1)
            else: widget.append(ch)
        align=kw(values,"alignItems")
        gtkalign={"start":Gtk.Align.START,"center":Gtk.Align.CENTER,"end":Gtk.Align.END,"stretch":Gtk.Align.FILL}.get(align)
        if gtkalign is not None and isinstance(widget,Gtk.Box):
            child=widget.get_first_child()
            while child is not None:
                if horizontal: child.set_valign(gtkalign)
                else: child.set_halign(gtkalign)
                child=child.get_next_sibling()
    def create_text_widget(self,node,values):
        text,error=text_content(node,self.scope)
        if error: return self.create_placeholder(error,None)
        label=Gtk.Label(label=text or "")
        label.set_xalign(0.0); label.set_halign(Gtk.Align.START); label.set_valign(Gtk.Align.START)
        wrap=kw(values,"whiteSpace")!="nowrap"
        label.set_wrap(wrap)
        if wrap and Pango is not None:
            try: label.set_wrap_mode(Pango.WrapMode.WORD_CHAR)
            except Exception: pass
        align=kw(values,"textAlign")
        try:
            if align in ("center",): label.set_justify(Gtk.Justification.CENTER); label.set_xalign(0.5)
            elif align in ("right","end"): label.set_justify(Gtk.Justification.RIGHT); label.set_xalign(1.0)
            else: label.set_justify(Gtk.Justification.LEFT)
        except Exception: pass
        color=col(values,"color")
        rgb=pango_rgb(color.get("value") if isinstance(color,dict) else color)
        if rgb is not None and Pango is not None:
            try:
                attrs=Pango.AttrList()
                attrs.insert(Pango.attr_foreground_new(rgb[0],rgb[1],rgb[2]))
                if rgb[3]<65535: attrs.insert(Pango.attr_foreground_alpha_new(rgb[3]))
                label.set_attributes(attrs)
            except Exception: pass
        cls=self.cls(); label.add_css_class(cls); self.visual_css(values,cls,[])
        return label
    def create_placeholder(self,reason,node):
        box=Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        label=Gtk.Label(label=str(reason or "placeholder"))
        label.set_wrap(True); label.set_xalign(0.0)
        if Pango is not None:
            try: label.set_wrap_mode(Pango.WrapMode.WORD_CHAR)
            except Exception: pass
        box.append(label)
        cls=self.cls(); box.add_css_class(cls)
        self.css.append(f".{cls} {{ background-color: #f5f5f5; color: #404040; border: 1px dashed #737373; border-radius: 3px; padding: 1px 4px; font-size: 11px; font-family: monospace; }}")
        box.set_hexpand(False); box.set_halign(Gtk.Align.START); box.set_valign(Gtk.Align.START)
        return box
    def register(self,node,widget,issues):
        for item in issues: self.add_issue(item)
        node_id=node.get("id")
        if node_id and node.get("kind") in ("element","layer"):
            self.records.append({"id":node_id,"node":node,"widget":widget,"issues":issues})
    def build(self,node,parent_values=None,parent_row=False,parent_base=None):
        parent_values=parent_values or {}
        kind=node.get("kind")
        if kind=="text": return self.create_text_widget(node,parent_values)
        if kind=="placeholder": return self.create_placeholder(node.get("reason","placeholder"),node)
        if kind not in ("element","layer","fragment"):
            return self.create_placeholder("unsupported expanded node kind: "+str(kind),node)
        computed=compute_style(node,parent_values,self.tokens,self.env,self.scope)
        apply_ua_defaults(node,computed)
        values=computed.values
        issues=list(computed.issues)+self.unsupported_issues(computed)
        display=kw(values,"display") or ua_display(node.get("tag"))
        if display=="none":
            hidden=Gtk.Box(); hidden.set_visible(False); self.register(node,hidden,issues); return hidden
        widget,layout_kind,used_display=self.make_container(values,node)
        has_max=values.get("maxWidth") is not None or values.get("maxHeight") is not None
        constraint_box=None; constraint_manager=None
        participant=widget
        if has_max and kind!="fragment":
            constraint_box=Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
            constraint_manager=ExactBinLayoutManager()
            constraint_box.set_layout_manager(constraint_manager)
            constraint_box.append(widget)
            widget.set_hexpand(True); widget.set_vexpand(True)
            widget.set_halign(Gtk.Align.FILL); widget.set_valign(Gtk.Align.FILL)
            participant=constraint_box
        cls=self.cls(); widget.add_css_class(cls); self.visual_css(values,cls,issues)
        opacity=num(values,"opacity")
        if opacity is not None: participant.set_opacity(max(0,min(1,opacity)))
        overflowx=kw(values,"overflowX"); overflowy=kw(values,"overflowY")
        if overflowx in ("hidden","clip") or overflowy in ("hidden","clip"):
            try: participant.set_overflow(Gtk.Overflow.HIDDEN)
            except Exception: pass
        if kw(values,"writingDirection")=="rtl":
            try: widget.set_direction(Gtk.TextDirection.RTL)
            except Exception: pass
        reqw=reqh=None
        if kind!="fragment": reqw,reqh=self.sizing(widget,values,False,parent_base)
        else: widget.set_hexpand(True)
        if constraint_box is not None:
            constraint_manager.set_exact(reqw,reqh)
            constraint_box.set_size_request(int(round(reqw)) if reqw is not None else -1,int(round(reqh)) if reqh is not None else -1)
        self.apply_margins(participant,values)
        # A grid/block item normally stretches in its inline axis unless an exact
        # width request (including a resolved max-width cap) was applied.
        stretchy_block = layout_kind in ("grid","block","flow") or (layout_kind=="flex" and used_display=="flex")
        if stretchy_block and parent_row is False and reqw is None:
            participant.set_halign(Gtk.Align.FILL)
        elif not isinstance(participant,(Gtk.FlowBox,)):
            participant.set_halign(Gtk.Align.START)
        participant.set_valign(Gtk.Align.START)
        grow=num(values,"grow",0) or 0
        if grow>0:
            if parent_row: participant.set_hexpand(True); participant.set_halign(Gtk.Align.FILL)
            else: participant.set_vexpand(True); participant.set_valign(Gtk.Align.FILL)
        self.add_gap(widget,values,layout_kind)
        tag=(node.get("tag") or "").lower()
        if tag=="select":
            # A collapsed HTML select is a replaced control. GTK has no DOM-select box
            # primitive inside arbitrary CSS layout, so draw its resolved control box and
            # the first option label; option nodes stay hidden zero-sized records below.
            text=""
            options=[c for c in node.get("children",[]) or [] if (c.get("tag") or "").lower()=="option"]
            if options:
                parts=[]
                for c in options[0].get("children",[]) or []:
                    if c.get("kind")=="text":
                        t,_=text_content(c,self.scope); parts.append(t or "")
                text="".join(parts)
            lab=Gtk.Label(label=text); lab.set_xalign(0); lab.set_halign(Gtk.Align.START); widget.append(lab)
            widget.set_hexpand(False)
            for ch in node.get("children",[]) or []:
                hidden=Gtk.Box(); hidden.set_visible(False); self.register(ch,hidden,[])
        else:
            self.append_children(widget,node,values,layout_kind,parent_base)
        self.register(node,participant,issues)
        return participant
    def document_values(self):
        values={}
        for section in ("root","body"):
            fake={"style":(((self.model.get("documentStyle") or {}).get(section) or {}).get("style") or [])}
            c=compute_style(fake,values,self.tokens,self.env,self.scope)
            values={k:v for k,v in c.values.items() if k in INHERITED}
        return values
    def declaration_background(self,decls,parent=None):
        parent=parent or {}; background=None
        for decl in decls or []:
            if decl.get("property")!="background" or not condition_applies(decl.get("when"),self.env,self.scope): continue
            value,err=resolve_value(decl.get("value"),"background",parent,self.tokens,self.env,self.env.root_font_size,self.env.width)
            if err is None and isinstance(value,dict) and value.get("kind")=="color" and not transparent(value.get("value")):
                background=value.get("value")
        return background
    def canvas_background(self,root):
        doc=self.model.get("documentStyle") or {}
        for section in ("root","body"):
            bg=self.declaration_background(((doc.get(section) or {}).get("style") or []))
            if bg: return css_color(bg)
        bg=self.declaration_background(root.get("style",[]) if isinstance(root,dict) else [])
        return css_color(bg) if bg else "#ffffff"
    def component(self):
        comps=self.model.get("components",[]) or []
        wanted=self.env.inputs.get("component")
        if wanted:
            for c in comps:
                if c.get("id")==wanted: return c
        return comps[0] if comps else None
    def build_canvas(self):
        comp=self.component()
        canvas=Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        canvas.set_hexpand(True); canvas.set_vexpand(True)
        if not comp:
            canvas.append(self.create_placeholder("missing component",None)); return canvas,None,"#ffffff"
        rootnode=copy.deepcopy(comp.get("root") or {})
        if self.env.color_scheme_unproven:
            rootnode.setdefault("style",[]).append({
                "property":"colorScheme",
                "value":{"kind":"unresolved","text":"document color scheme","reason":"Document color scheme is unproven; using the visible light fallback"},
            })
        if not self.env.root_font_size_proven:
            rootnode.setdefault("style",[]).append({
                "property":"rootFontSize",
                "value":{"kind":"unresolved","text":"document root font size","reason":"Document root font size is unproven; using the visible 16px fallback"},
            })
        initial=self.document_values()
        root=self.build(rootnode,initial,False)
        root.set_valign(Gtk.Align.START); root.set_vexpand(False)
        canvas.append(root)
        return canvas,root,self.canvas_background(rootnode)
    def report(self):
        return {"unresolved":self.unresolved,"unrenderable":self.unrenderable}

def rect_tuple(rect):
    try: return float(rect.origin.x),float(rect.origin.y),float(rect.size.width),float(rect.size.height)
    except Exception:
        try: return float(rect.get_x()),float(rect.get_y()),float(rect.get_width()),float(rect.get_height())
        except Exception: return 0.0,0.0,0.0,0.0

def natural_size(widget,horizontal=True):
    try:
        measured=widget.measure(Gtk.Orientation.HORIZONTAL if horizontal else Gtk.Orientation.VERTICAL,-1)
        return max(1,int(measured[1]))
    except Exception:
        return 14 if horizontal else 12

def apply_exact_content_heights(builder):
    """Ask GTK for content height at the exact width used by a max constraint."""
    for rec in builder.records:
        outer=rec.get("widget")
        if outer is None: continue
        try: manager=outer.get_layout_manager()
        except Exception: continue
        if not isinstance(manager,ExactBinLayoutManager): continue
        child=outer.get_first_child()
        reqw,reqh=outer.get_size_request()
        if child is None or reqw<=0 or reqh>0 or manager.exact_height is not None: continue
        measured=child.measure(Gtk.Orientation.VERTICAL,int(math.ceil(reqw)))
        outer.set_size_request(int(math.ceil(reqw)),int(math.ceil(measured[1])))

def collect_text_bounds(canvas):
    out=[]
    def walk(widget):
        if isinstance(widget,Gtk.Label) and widget.get_visible():
            try:
                ok,rect=widget.compute_bounds(canvas)
                if ok:
                    r=rect_tuple(rect)
                    if r[2]>0 and r[3]>0 and (widget.get_text() or ""): out.append(r)
            except Exception: pass
        child=widget.get_first_child()
        while child is not None:
            walk(child); child=child.get_next_sibling()
    walk(canvas)
    return out

def collect_bounds(canvas,builder):
    ctx=GLib.MainContext.default()
    for _ in range(8):
        while ctx.pending(): ctx.iteration(False)
    boxes=[]
    for rec in builder.records:
        target=rec["widget"]
        ok,bounds=target.compute_bounds(canvas)
        if not ok: continue
        x,y,w,h=rect_tuple(bounds)
        boxes.append({"id":rec["id"],"x":x,"y":y,"width":w,"height":h})
    boxes.sort(key=lambda b:b["id"])
    return boxes

def composite_badges_png(data,bounds,builder,enabled=True,text_bounds=None):
    """Composite diagnostic count badges after layout.

    Badges are deliberately post-paint compositing: unlike even a native overlay
    child, they can never participate in GTK measurement or allocation. The
    unresolved outline itself remains native GTK CSS; this layer only adds the
    tiny count labels required by the shared diagnostic policy.
    """
    if not enabled: return data
    try:
        from PIL import Image, ImageDraw, ImageFont
        import io
    except Exception:
        return data
    counts={rec["id"]:len(rec.get("issues") or []) for rec in builder.records if rec.get("issues")}
    if not counts: return data
    img=Image.open(io.BytesIO(data)).convert("RGBA")
    draw=ImageDraw.Draw(img)
    try: font=ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",9)
    except Exception: font=ImageFont.load_default()
    def dashed_rect(xy,color):
        x0,y0,x1,y1=xy
        # dashed horizontal and vertical segments
        x=x0
        while x<x1:
            draw.line((x,y0,min(x+3,x1),y0),fill=color,width=1); x+=5
            draw.line((x,y1,min(x+3,x1),y1),fill=color,width=1); x+=5
        y=y0
        while y<y1:
            draw.line((x0,y,x0,min(y+3,y1)),fill=color,width=1); y+=5
            draw.line((x1,y,x1,min(y+3,y1)),fill=color,width=1); y+=5
    vw,vh=img.size; gap=2
    text_bounds=text_bounds or []
    def overlaps(a,b):
        return a[0]<b[0]+b[2] and a[2]>b[0] and a[1]<b[1]+b[3] and a[3]>b[1]
    def glyph_free(rect):
        return not any(overlaps(rect,tb) for tb in text_bounds)
    def ink_in(rect):
        x0,y0,x1,y1=[int(round(v)) for v in rect]
        if x1<=x0 or y1<=y0: return 10**9
        crop=img.crop((x0,y0,x1,y1))
        colors=crop.getcolors(maxcolors=max(4096,(x1-x0)*(y1-y0)+1)) or []
        if len(colors)<=1: return 0
        dominant=max(colors)[1]
        total=0
        for count,color in colors:
            if max(abs(color[i]-dominant[i]) for i in range(3))>18: total+=count
        return total
    def inside(cx,cy,bw,bh):
        return cx>=0 and cy>=0 and cx+bw<=vw and cy+bh<=vh
    for box in bounds:
        count=counts.get(box.get("id"),0)
        if not count: continue
        x,y,w,h=box["x"],box["y"],box["width"],box["height"]
        text=f"!{count}"
        try:
            bb=draw.textbbox((0,0),text,font=font); tw,th=bb[2]-bb[0],bb[3]-bb[1]
        except Exception: tw,th=7*len(text),9
        bw,bh=tw+5,max(13,th+4)
        candidates=[
            (x+w+gap,y),(x+w+gap,y+h-bh),(x-bw-gap,y),(x-bw-gap,y+h-bh),
            (x,y-bh-gap),(x+w-bw,y-bh-gap),(x,y+h+gap),(x+w-bw,y+h+gap),
            (x+w-bw-gap,y+gap),(x+gap,y+gap),(x+w-bw-gap,y+h-bh-gap),(x+gap,y+h-bh-gap),
        ]
        candidates=[(min(max(cx,0),max(0,vw-bw)),min(max(cy,0),max(0,vh-bh))) for cx,cy in candidates if inside(cx,cy,bw,bh)]
        glyphfree=[]
        for cx,cy in candidates:
            rect=(cx,cy,cx+bw,cy+bh)
            if glyph_free(rect): glyphfree.append((cx,cy))
        if glyphfree:
            cx,cy=glyphfree[0]
        else:
            # Diagnostics may never hide glyphs. If every adjacent position is
            # occupied by a label, use the nearest glyph-free viewport position.
            targetx,targety=x+w+gap,y
            nearby=[]
            step=4
            for cy in range(0,max(1,vh-bh+1),step):
                for cx in range(0,max(1,vw-bw+1),step):
                    rect=(cx,cy,cx+bw,cy+bh)
                    if glyph_free(rect): nearby.append(((cx-targetx)**2+(cy-targety)**2,cx,cy))
            if nearby:
                _dist,cx,cy=min(nearby)
            else:
                scored=[]
                for cx,cy in candidates:
                    ink=ink_in((cx,cy,cx+bw,cy+bh)); scored.append((ink,cx,cy))
                if scored: _ink,cx,cy=min(scored,key=lambda item:(item[0],item[2],item[1]))
                else: cx,cy=min(max(x+w+gap,0),max(0,vw-bw)),min(max(y,0),max(0,vh-bh))
        draw.rounded_rectangle((cx,cy,cx+bw,cy+bh),radius=2,fill=(255,247,237,235))
        dashed_rect((cx,cy,cx+bw,cy+bh),(217,119,6,255))
        draw.text((cx+2.5,cy+1.5),text,fill=(154,52,18,255),font=font)
    out=io.BytesIO(); img.save(out,format="PNG")
    return out.getvalue()
