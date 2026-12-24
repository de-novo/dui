"""Expanded schema-v1 model rendering with GTK 4 widgets.

The input of this module is the artifact produced by ``dui expand``. It uses
GTK layout managers for ordinary boxes, grids, overlays and wrapping content.
Custom layout is limited to the single-child exact constraint box used for
max-width/max-height, because GTK has min-width/min-height CSS but no public
maximum-size constraint for a widget.
"""
from __future__ import annotations

import copy, json, math, re

import cairo
from dataclasses import dataclass, field
from typing import Any

import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib, Gsk, Graphene
try:
    gi.require_version("Pango", "1.0")
    gi.require_version("PangoCairo", "1.0")
    from gi.repository import Pango, PangoCairo
except Exception:  # pragma: no cover - introspection always exists on the VM
    Pango = None
    PangoCairo = None

from gtk_native import css_color, css_num
from gtk_svg import SvgDocument, vector_color

INHERITED = {
    "borderCollapse", "color", "fontFamily", "fontSize", "fontStyle",
    "fontWeight", "letterSpacing", "lineHeight", "textAlign",
    "textTransform", "textUnderlineOffset", "textUnderlinePosition",
    "textDecorationSkipInk", "whiteSpace", "writingDirection",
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
    "alignItems", "justifyItems", "justifySelf", "alignSelf", "alignContent", "justifyContent", "direction", "display", "wrap", "grow", "shrink",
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
    "fillLayers", "appearance",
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
    "fontFeatures": "GTK font feature application is not mapped in this renderer yet",
    "fontVariationAxes": "GTK font variation axis application is not mapped in this renderer yet",
    "lineSpacing": "GTK exposes line-height, not independent line spacing",
    "textDecorationColor": "the modeled decoration detail mapping is not implemented in the GTK text path",
    "textDecorationStyle": "the modeled decoration detail mapping is not implemented in the GTK text path",
    "textDecorationThickness": "the modeled decoration detail mapping is not implemented in the GTK text path",
    "textUnderlineOffset": "GTK text decoration CSS has no underline offset control",
    "textUnderlinePosition": "GTK text decoration CSS has no underline position control",
    "textDecorationSkipInk": "GTK text decoration CSS has no skip-ink control",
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
    if kind in ("length", "clamp", "color", "number", "keyword", "tracks", "transforms", "fillLayers"):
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

DECORATION_DETAIL_PROPERTIES = (
    "textDecorationColor",
    "textDecorationStyle",
    "textDecorationThickness",
    "textUnderlineOffset",
    "textUnderlinePosition",
    "textDecorationSkipInk",
)

def decoration_detail_relevant(prop, values):
    lines = set((kw(values, "textDecorationLine") or "").split())
    any_line = bool(lines & {"underline", "overline", "line-through"})
    underline = "underline" in lines
    underline_or_overline = underline or "overline" in lines
    if prop in ("textDecorationColor", "textDecorationStyle", "textDecorationThickness"):
        return any_line
    if prop in ("textUnderlineOffset", "textUnderlinePosition"):
        return underline
    if prop == "textDecorationSkipInk":
        return underline_or_overline
    return True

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

CONTROL_TAGS = {"button", "input", "textarea", "select", "meter", "progress"}

CONTROL_BOX_STYLE_PROPERTIES = {
    "background", "fillLayers",
    "paddingTop", "paddingBottom", "paddingStart", "paddingEnd",
    "borderWidth", "borderColor", "borderStyle", "borderRadius",
    "borderTopWidth", "borderRightWidth", "borderBottomWidth", "borderLeftWidth",
    "borderTopColor", "borderRightColor", "borderBottomColor", "borderLeftColor",
    "borderTopStyle", "borderRightStyle", "borderBottomStyle", "borderLeftStyle",
    "borderTopLeftRadius", "borderTopRightRadius", "borderBottomRightRadius", "borderBottomLeftRadius",
}

CONTROL_NATIVE_APPEARANCES = {
    "button": {"button"},
    "input": {"textfield", "button"},
    "textarea": {"textfield"},
    "select": {"menulist"},
}

TEXT_PAINT_PROPERTIES = {
    "color", "fontFamily", "fontSize", "fontStyle", "fontWeight",
    "letterSpacing", "lineHeight", "lineSpacing", "fontOpticalSize",
    "textAlign", "textDecorationLine", "textTransform", "whiteSpace",
    "writingDirection",
}

def text_paint_values(values):
    return {k: v for k, v in (values or {}).items() if k in TEXT_PAINT_PROPERTIES}


_role_widget_types={}
def role_widget_type(base, role):
    """Return a container subclass with GTK's creation-time accessible role."""
    if role is None: return base
    key=(base,int(role))
    if key not in _role_widget_types:
        base_name=getattr(base,"__name__","Widget").replace(".","")
        role_name=getattr(role,"value_nick",str(int(role))).replace("-","_").title().replace("_","")
        cls=type("Dui"+role_name+base_name,(base,),{"__gtype_name__":"Dui"+role_name+base_name})
        cls.set_accessible_role(role)
        _role_widget_types[key]=cls
    return _role_widget_types[key]

def control_prop(node, name, scope):
    return eval_expr((node.get("props") or {}).get(name), scope)

def control_type(node, scope):
    value = control_prop(node, "type", scope)
    return str(value).lower() if value is not None else ""

def control_disabled(node, scope):
    return truthy(control_prop(node, "disabled", scope))

def control_display_text(node, scope):
    value = control_prop(node, "value", scope)
    if value is None: value = control_prop(node, "placeholder", scope)
    if value is None: return ""
    if isinstance(value, bool): return "true" if value else "false"
    return str(value)

def control_accessible_name(node, scope, text):
    for name in ("aria-label", "aria-labelledby", "title", "placeholder"):
        value = control_prop(node, name, scope)
        if value is not None and str(value): return str(value)
    if text: return text
    value = control_prop(node, "value", scope)
    return str(value) if value is not None and not isinstance(value, bool) else ""

def control_role(tag, node, scope):
    input_type = control_type(node, scope) if tag == "input" else ""
    if tag == "button" or input_type in ("button", "submit", "reset", "image"):
        return Gtk.AccessibleRole.BUTTON
    if input_type == "checkbox": return Gtk.AccessibleRole.CHECKBOX
    if input_type == "radio": return Gtk.AccessibleRole.RADIO
    if input_type == "range": return Gtk.AccessibleRole.SLIDER
    if tag in ("input", "textarea"): return Gtk.AccessibleRole.TEXT_BOX
    if tag == "select": return Gtk.AccessibleRole.COMBO_BOX
    if tag == "progress": return Gtk.AccessibleRole.PROGRESS_BAR
    if tag == "meter": return Gtk.AccessibleRole.METER
    return None

def apply_control_semantics(widget, node, scope, text=""):
    tag = (node.get("tag") or "").lower()
    if tag not in CONTROL_TAGS: return
    if tag == "input" and control_type(node, scope) == "hidden": return
    role = control_role(tag, node, scope)
    disabled = control_disabled(node, scope)
    try: widget.set_sensitive(not disabled)
    except Exception: pass
    focusable = not disabled
    tabindex = control_prop(node, "tabindex", scope)
    try:
        if tabindex is not None and float(tabindex) < 0: focusable = False
    except Exception: pass
    try: widget.set_focusable(focusable)
    except Exception: pass
    try: widget.set_can_focus(focusable)
    except Exception: pass
    label = control_accessible_name(node, scope, text)
    if label:
        try: widget.update_property([Gtk.AccessibleProperty.LABEL], [label])
        except Exception: pass
        try: widget.set_tooltip_text(label)
        except Exception: pass

def author_box_styling(node, env, scope):
    winners = {}
    for declaration in node.get("style", []) or []:
        prop = declaration.get("property")
        if prop not in CONTROL_BOX_STYLE_PROPERTIES: continue
        if not condition_applies(declaration.get("when"), env, scope): continue
        winners[prop] = declaration
    return any((declaration.get("from") or {}).get("syntax") != "userAgent" for declaration in winners.values())

def control_appearance_mode(node, values, env, scope):
    tag = (node.get("tag") or "").lower()
    if tag not in CONTROL_TAGS: return None
    if tag == "input" and control_type(node, scope) == "hidden": return None
    appearance = kw(values, "appearance")
    if appearance == "none": return "css"
    if author_box_styling(node, env, scope): return "css"
    if appearance == "auto" or appearance in CONTROL_NATIVE_APPEARANCES.get(tag, set()):
        return "native"
    return "css"

def native_control_values(values):
    return {k: v for k, v in (values or {}).items() if k not in CONTROL_BOX_STYLE_PROPERTIES}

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


def fill_length_css(value, env, font_size=16.0):
    if not isinstance(value, dict): return None
    if value.get("kind") != "length": return None
    try: number=float(value.get("value",0))
    except Exception: return None
    unit=value.get("unit","px")
    if unit=="percent": return css_num(number)+"%"
    px=length_px(value,env,font_size,env.width)
    if px is None: return None
    return css_num(px)+"px"

def fill_axis_css(axis, env, font_size=16.0):
    if not isinstance(axis,dict): return "0%"
    try: alignment=float(axis.get("alignment",0))*100
    except Exception: alignment=0.0
    offset=fill_length_css(axis.get("offset"),env,font_size)
    if not offset: return css_num(alignment)+"%"
    if abs(alignment)<0.0001: return offset
    if abs(alignment-100)<0.0001 and offset.startswith("-"):
        return "calc(100% - "+offset[1:]+")"
    sign="+" if not offset.startswith("-") else "-"
    magnitude=offset[1:] if offset.startswith("-") else offset
    return "calc("+css_num(alignment)+"% "+sign+" "+magnitude+")"

def fill_position_css(position, env, font_size=16.0):
    position=position if isinstance(position,dict) else {}
    return fill_axis_css(position.get("x"),env,font_size)+" "+fill_axis_css(position.get("y"),env,font_size)

def fill_stop_css(stop, env, font_size=16.0):
    color=css_color(stop.get("color","")) if isinstance(stop,dict) else None
    if not color: return None
    pieces=[color]
    for key in ("start","end"):
        length=fill_length_css(stop.get(key),env,font_size)
        if length: pieces.append(length)
    return " ".join(pieces)

def kebab(value):
    return re.sub(r"[A-Z]",lambda m:"-"+m.group(0).lower(),str(value))

def fill_paint_css(paint, env, font_size=16.0):
    if not isinstance(paint,dict): return None,"paint is missing or invalid"
    kind=paint.get("kind")
    if kind=="solid":
        color=css_color(paint.get("color",""))
        return ("linear-gradient("+color+", "+color+")",None) if color else (None,"solid paint color is invalid")
    stops=[]
    for stop in paint.get("stops",[]) or []:
        text=fill_stop_css(stop,env,font_size)
        if text: stops.append(text)
    if kind in ("linearGradient","radialGradient","conicGradient"):
        # GTK CSS has one interpolation space, no midpoint hints.
        if (paint.get("interpolation") or {}).get("space","srgb")!="srgb":
            return None,"GTK gradients interpolate in sRGB only"
        if any(isinstance(stop,dict) and stop.get("hint") for stop in paint.get("stops",[]) or []):
            return None,"GTK gradients have no midpoint hints"
    if kind in ("linearGradient","radialGradient","conicGradient") and len(stops)<2:
        return None,"gradient has fewer than two usable color stops"
    if kind=="linearGradient":
        name="repeating-linear-gradient" if paint.get("repeating") else "linear-gradient"
        line="to "+kebab(paint["corner"]).replace("-"," ") if paint.get("corner") else css_num(float(paint.get("angle",0)))+"deg"
        return name+"("+line+", "+", ".join(stops)+")",None
    if kind=="radialGradient":
        name="repeating-radial-gradient" if paint.get("repeating") else "radial-gradient"
        shape=str(paint.get("shape","ellipse"))
        extent=kebab(paint.get("extent","farthestCorner"))
        radius=paint.get("radius")
        if isinstance(radius,dict):
            extent=fill_length_css(radius.get("x"),env,font_size) or "0"
            if shape!="circle": extent+=" "+(fill_length_css(radius.get("y"),env,font_size) or "0")
        center=fill_position_css(paint.get("center"),env,font_size)
        return name+"("+shape+" "+extent+" at "+center+", "+", ".join(stops)+")",None
    if kind=="conicGradient":
        name="repeating-conic-gradient" if paint.get("repeating") else "conic-gradient"
        center=fill_position_css(paint.get("center"),env,font_size)
        return name+"(from "+css_num(float(paint.get("fromAngle",0)))+"deg at "+center+", "+", ".join(stops)+")",None
    if kind=="image":
        reference=paint.get("reference")
        if isinstance(reference,dict) and reference.get("kind")=="external" and isinstance(reference.get("url"),str):
            return "url("+json.dumps(reference.get("url"))+")",None
        return None,"project or archive image bytes are not available to the offline GTK rendering path"
    return None,"unsupported fill paint kind"

def fill_size_css(size, env, font_size=16.0):
    if not isinstance(size,dict): return "auto"
    kind=size.get("kind")
    if kind in ("auto","cover","contain"): return kind
    if kind=="explicit":
        width=fill_length_css(size.get("width"),env,font_size) or "auto"
        height=fill_length_css(size.get("height"),env,font_size) or "auto"
        return width+" "+height
    return "auto"

def fill_repeat_css(repeat):
    def mode(value): return kebab(value or "repeat")
    if not isinstance(repeat,dict): return "repeat"
    return mode(repeat.get("x"))+" "+mode(repeat.get("y"))

def fill_box_css(box,fallback):
    return kebab(box or fallback)

def fill_layers_css(value, env, font_size=16.0):
    if not isinstance(value,dict) or value.get("kind")!="fillLayers": return None,[]
    images=[]; sizes=[]; positions=[]; repeats=[]; origins=[]; clips=[]; errors=[]
    # Neutral fillLayers are painter order (back to front). CSS image layers are front-most first.
    for layer in reversed(value.get("layers",[]) or []):
        if not isinstance(layer,dict): continue
        image,error=fill_paint_css(layer.get("paint"),env,font_size)
        if error: errors.append(error)
        if not image: continue
        images.append(image)
        sizes.append(fill_size_css(layer.get("size"),env,font_size))
        positions.append(fill_position_css(layer.get("position"),env,font_size))
        repeats.append(fill_repeat_css(layer.get("repeat")))
        origins.append(fill_box_css(layer.get("origin"),"paddingBox"))
        clips.append(fill_box_css(layer.get("clip"),"borderBox"))
    if not images: return None,errors
    return {
        "background-image":", ".join(images),
        "background-size":", ".join(sizes),
        "background-position":", ".join(positions),
        "background-repeat":", ".join(repeats),
        "background-origin":", ".join(origins),
        "background-clip":", ".join(clips),
    },errors



class ExactFixedLayoutManager(Gtk.LayoutManager):
    """Absolute exact boxes for the shared layout path.

    Gtk.Fixed allocates children at their natural size, so even an exact
    size request can be enlarged by a label or form-control minimum. The shared
    layout contract is the opposite: dui-layout owns every border box and GTK
    only paints inside it. This manager reports and allocates exactly those
    boxes; it is not a general-purpose CSS layout manager.
    """
    def __init__(self):
        super().__init__(); self.exact_width=None; self.exact_height=None; self.children={}
    def set_exact(self,width,height):
        self.exact_width=width; self.exact_height=height
    def put(self,child,x,y,width,height):
        self.children[child]=(int(round(x)),int(round(y)),max(0,int(math.ceil(width))),max(0,int(math.ceil(height))))
    def do_measure(self,widget,orientation,for_size):
        exact=self.exact_width if orientation==Gtk.Orientation.HORIZONTAL else self.exact_height
        if exact is not None:
            v=int(math.ceil(exact)); return v,v,-1,-1
        extent=0
        for x,y,w,h in self.children.values():
            extent=max(extent,(x+w) if orientation==Gtk.Orientation.HORIZONTAL else (y+h))
        return extent,extent,-1,-1
    def do_allocate(self,widget,width,height,baseline):
        child=widget.get_first_child()
        while child is not None:
            x,y,w,h=self.children.get(child,(0,0,width,height))
            point=Graphene.Point(); point.x=float(x); point.y=float(y)
            transform=Gsk.Transform.new().translate(point)
            child.allocate(w,h,baseline,transform)
            child=child.get_next_sibling()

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


def paint_text_fragments(cr, fragments, rgb=None, border_left=0.0, border_top=0.0):
    from pango_measurer import configure_text_layout
    font_options=cairo.FontOptions()
    font_options.set_antialias(cairo.ANTIALIAS_GRAY)
    font_options.set_hint_metrics(cairo.HINT_METRICS_OFF)
    font_options.set_hint_style(cairo.HINT_STYLE_NONE)
    context=PangoCairo.create_context(cr)
    PangoCairo.context_set_font_options(context,font_options)
    context.set_round_glyph_positions(False)
    unknown_glyphs=0
    for fragment in fragments or []:
        text=str(fragment.get("text") or "")
        if not text: continue
        style=fragment.get("style") or {}
        font=style.get("font") or {}
        layout=Pango.Layout(context)
        attrs=Pango.AttrList()
        if rgb is not None:
            attrs.insert(Pango.attr_foreground_new(rgb[0],rgb[1],rgb[2]))
            if rgb[3]<65535: attrs.insert(Pango.attr_foreground_alpha_new(rgb[3]))
        configure_text_layout(layout,font,style.get("lineHeight"),attrs)
        layout.set_width(-1)
        layout.set_wrap(Pango.WrapMode.WORD_CHAR)
        layout.set_text(text,-1)
        iterator=layout.get_iter()
        layout_baseline=(iterator.get_baseline() if iterator is not None else 0)/Pango.SCALE
        x=float(fragment.get("x") or 0.0)-border_left
        baseline=float(fragment.get("baseline") or 0.0)-border_top
        cr.move_to(x,baseline-layout_baseline)
        PangoCairo.show_layout(cr,layout)
        unknown_glyphs+=layout.get_unknown_glyphs_count()
    return unknown_glyphs



def attach_generated_boxes(value):
    """Return the model with each element's generated boxes as its first and last child."""
    if isinstance(value,list): return [attach_generated_boxes(item) for item in value]
    if not isinstance(value,dict): return value
    out={key:attach_generated_boxes(item) for key,item in value.items()}
    boxes=out.pop("generatedBoxes",None)
    if out.get("kind")=="element" and isinstance(boxes,dict):
        out["children"]=[box for box in [boxes.get("before"),*(out.get("children") or []),boxes.get("after")] if box]
    return out

class ExpandedBuilder:
    def __init__(self, model, env):
        self.model=attach_generated_boxes(model); self.env=env
        self.tokens={t.get("id"):t for t in model.get("tokens",[]) if isinstance(t,dict)}
        self.css=[]; self.counter=0; self.records=[]; self.unresolved=[]; self.unrenderable=[]
        self.meta={}; self.svg_manual=[]
        self.scope={"env":env,"viewport_width":env.width,"slots":env.inputs.get("slots",{}),"contexts":env.inputs}
        self.shared_layout=env.inputs.get("layoutTree") if isinstance(env.inputs.get("layoutTree"),dict) else None
        self.shared_boxes={}
        self.model_nodes={}
        def flatten_box(box):
            if not isinstance(box,dict): return
            node_id=box.get("id")
            if isinstance(node_id,str) and node_id and node_id not in self.shared_boxes:
                self.shared_boxes[node_id]=box
            for child in box.get("children",[]) or []: flatten_box(child)
        if self.shared_layout:
            flatten_box(self.shared_layout.get("root"))
        def collect_node(node):
            if not isinstance(node,dict): return
            node_id=node.get("id")
            if isinstance(node_id,str) and node_id: self.model_nodes[node_id]=node
            for child in node.get("children",[]) or []: collect_node(child)
        for component in model.get("components",[]) or []:
            collect_node(component.get("root"))
    def cls(self):
        self.counter += 1; return f"dui-x{self.counter}"
    def add_issue(self, item):
        (self.unrenderable if item.get("unrenderable") else self.unresolved).append(dict(item))
    def lenv(self, value, base=None, fs=16.0):
        return length_px(value, self.env, fs, self.env.width if base is None else base)
    def unsupported_issues(self, computed):
        out=[]
        shared_geometry={
            "display","order","position","top","right","bottom","left","direction","wrap",
            "grow","shrink","flexBasis","rowGap","columnGap","gap",
            "paddingTop","paddingBottom","paddingStart","paddingEnd",
            "marginTop","marginBottom","marginStart","marginEnd",
            "width","height","minWidth","maxWidth","minHeight","maxHeight",
            "justifyItems","justifySelf","alignSelf","alignItems","alignContent","justifyContent",
        }
        for prop in sorted(computed.declared):
            if self.shared_layout and prop in shared_geometry:
                continue
            if prop in DECORATION_DETAIL_PROPERTIES:
                continue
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
        for prop in DECORATION_DETAIL_PROPERTIES:
            if prop in computed.values and decoration_detail_relevant(prop, computed.values):
                out.append(issue(prop, prop, "unrenderable: "+HARD_UNRENDERABLE_REASONS[prop], True))
        for prop in ("justifyItems","justifySelf","alignSelf","alignContent"):
            if kw(computed.values,prop)=="baseline":
                out.append(issue(prop, prop, "unrenderable: GTK baseline alignment is only vertical and container-dependent", True))
        if kw(computed.values,"alignContent") and kw(computed.values,"wrap")!="wrap" and kw(computed.values,"display")=="grid":
            out.append(issue("alignContent", "alignContent", "unrenderable: GTK grid rows do not expose CSS line distribution", True))
        if not self.shared_layout and kw(computed.values,"direction") in ("row-reverse","column-reverse"):
            direction = kw(computed.values,"direction")
            out.append(issue("direction", direction, "unrenderable: GTK native boxes do not reverse flex axis order without shared layout", True))
        return out
    def visual_css(self, values, clsname, issues, include_box_insets=True):
        rules=[]; fs=font_size(values,self.env)
        color=col(values,"color")
        if color: rules.append(f"color: {css_color(color)};")
        bg=col(values,"background")
        if bg: rules.append(f"background-color: {css_color(bg)};")
        fill_css,fill_errors=fill_layers_css(values.get("fillLayers"),self.env,fs)
        if fill_errors:
            for error in dict.fromkeys(fill_errors):
                issues.append(issue("fillLayers","fillLayers","unrenderable: "+error,True))
        if fill_css:
            for prop,text in fill_css.items(): rules.append(f"{prop}: {text};")
        left,right,top,bottom=physical_edges(values,"padding",self.env,fs,self.env.width)
        if include_box_insets:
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
    def make_container(self, values, node, accessible_role=None):
        display=kw(values,"display") or ua_display(node.get("tag"))
        direction=kw(values,"direction")
        if (node.get("tag") or "").lower()=="svg": return Gtk.DrawingArea(), "svg", display
        boxtype=role_widget_type(Gtk.Box,accessible_role)
        if direction == "overlay": return role_widget_type(Gtk.Overlay,accessible_role)(), "overlay", display
        if display == "grid": return role_widget_type(Gtk.Grid,accessible_role)(), "grid", display
        if display in ("flex","inline-flex") or direction in ("row","column","row-reverse","column-reverse"):
            horizontal = direction not in ("column","column-reverse")
            if horizontal and kw(values,"wrap")=="wrap":
                return boxtype(orientation=Gtk.Orientation.VERTICAL), "wrapped-flex", display
            return boxtype(orientation=Gtk.Orientation.HORIZONTAL if horizontal else Gtk.Orientation.VERTICAL), "flex", display
        children=node.get("children",[]) or []
        if children and all(node_inlineish(ch) for ch in children):
            flow=role_widget_type(Gtk.FlowBox,accessible_role)(); flow.set_selection_mode(Gtk.SelectionMode.NONE); flow.set_homogeneous(False)
            return flow, "flow", display
        return boxtype(orientation=Gtk.Orientation.VERTICAL), "block", display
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
            reqw=outer_length("width",parent_base,True)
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
        if width_keyword in ("fill",): border=parent_base if kw(values,"boxSizing")=="border-box" else parent_base+extra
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
        if kw(values,"direction") in ("row-reverse","column-reverse"):
            children.reverse()
        return [ch for _i,ch in children]
    def alignment_enum(self,value):
        return {"start":Gtk.Align.START,"center":Gtk.Align.CENTER,"end":Gtk.Align.END,"stretch":Gtk.Align.FILL}.get(value)
    def child_values(self,widget):
        entry=self.meta.get(id(widget))
        return entry[1] if entry else {}
    def apply_secondary_alignment(self,child,parent_values,layout_kind,parent_row):
        values=self.child_values(child)
        justify=kw(values,"justifySelf")
        if justify in (None,"auto"): justify=kw(parent_values,"justifyItems")
        halign=self.alignment_enum(justify)
        if halign is not None: child.set_halign(halign)
        align=kw(values,"alignSelf")
        if align in (None,"auto"): align=kw(parent_values,"alignItems")
        gtkalign=self.alignment_enum(align)
        if gtkalign is None: return
        if layout_kind=="grid": child.set_valign(gtkalign)
        elif parent_row: child.set_valign(gtkalign)
        else: child.set_halign(gtkalign)
    def justified_sequence(self,widgets,horizontal,justify):
        visual=list(widgets)
        if len(visual)<=1 or justify in (None,"start"): return visual
        def spacer():
            s=Gtk.Box(); s.set_size_request(0,0)
            if horizontal: s.set_hexpand(True)
            else: s.set_vexpand(True)
            return s
        if justify=="center": return [spacer()]+visual+[spacer()]
        if justify=="end": return [spacer()]+visual
        if justify=="spaceBetween":
            out=[visual[0]]
            for ch in visual[1:]: out += [spacer(),ch]
            return out
        if justify=="spaceAround":
            out=[spacer()]
            for ch in visual: out += [ch,spacer(),spacer()]
            return out[:-1]
        if justify=="spaceEvenly":
            out=[spacer()]
            for ch in visual: out += [ch,spacer()]
            return out
        return visual
    def natural_width(self,widget):
        try:
            reqw,_reqh=widget.get_size_request()
            if reqw>0: return reqw
            measured=widget.measure(Gtk.Orientation.HORIZONTAL,-1)
            return max(1,int(math.ceil(measured[1])))
        except Exception: return 1
    def natural_height(self,widget):
        try:
            _reqw,reqh=widget.get_size_request()
            if reqh>0: return reqh
            measured=widget.measure(Gtk.Orientation.VERTICAL,-1)
            return max(1,int(math.ceil(measured[1])))
        except Exception: return 1
    def fixed_spacer(self,horizontal,size):
        spacer=Gtk.Box()
        if horizontal: spacer.set_size_request(max(0,int(round(size))),0)
        else: spacer.set_size_request(0,max(0,int(round(size))))
        return spacer
    def append_children(self, widget, node, values, kind, parent_base=None):
        entries=[]; parent_row=False
        if isinstance(widget,Gtk.Box) and kind!="wrapped-flex": parent_row=widget.get_orientation()==Gtk.Orientation.HORIZONTAL
        content_width=self.estimate_content_width(values,self.env.width if parent_base is None else parent_base)
        for ch in self.sort_children(node,values):
            built=self.build(ch,values,parent_row,content_width)
            if built is not None: entries.append((built,ch))
        children=[item[0] for item in entries]
        if isinstance(widget,Gtk.Grid):
            # CSS grid auto-flow row with no explicit tracks: one item per row in one column.
            # Expansion creates a layout area for each item; halign/valign then implement
            # the neutral justify/align placement inside that area.
            for i,ch in enumerate(children):
                ch.set_hexpand(True); ch.set_vexpand(True)
                self.apply_secondary_alignment(ch,values,"grid",False)
                widget.attach(ch,0,i,1,1)
            return
        if isinstance(widget,Gtk.Overlay):
            for i,ch in enumerate(children):
                ch.set_halign(Gtk.Align.START); ch.set_valign(Gtk.Align.START)
                if i==0: widget.set_child(ch)
                else: widget.add_overlay(ch)
            return
        if kind=="wrapped-flex":
            fs=font_size(values,self.env)
            column_gap=length_px(values.get("columnGap"),self.env,fs,self.env.width)
            if column_gap is None: column_gap=length_px(values.get("gap"),self.env,fs,self.env.width) or 0
            row_gap=length_px(values.get("rowGap"),self.env,fs,self.env.width)
            if row_gap is None: row_gap=length_px(values.get("gap"),self.env,fs,self.env.width) or 0
            lines=[]; current=[]; used=0.0
            for ch in children:
                width=self.natural_width(ch)
                extra=width if not current else width+column_gap
                if current and used+extra>content_width+0.5:
                    lines.append(current); current=[ch]; used=width
                else:
                    current.append(ch); used+=extra
            if current: lines.append(current)
            line_widgets=[]
            justify=kw(values,"justifyContent","start")
            for line in lines:
                row=Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL)
                row.set_spacing(int(round(column_gap)))
                row.set_halign(Gtk.Align.FILL); row.set_hexpand(True)
                for ch in self.justified_sequence(line,True,justify):
                    row.append(ch)
                    self.apply_secondary_alignment(ch,values,kind,True)
                line_widgets.append(row)
            align_content=kw(values,"alignContent","start")
            horizontal=False
            sequence=None
            explicit_height=length_px(values.get("height"),self.env,fs,self.env.height)
            if explicit_height is not None and kw(values,"height") not in ("auto","fit","fill") and len(line_widgets)>0:
                heights=[self.natural_height(line) for line in line_widgets]
                extra=max(0.0,explicit_height-sum(heights)-row_gap*max(0,len(line_widgets)-1))
                def fixed(size): return self.fixed_spacer(False,size)
                if align_content=="end": sequence=[fixed(extra)]+line_widgets
                elif align_content=="center":
                    half=extra/2; sequence=[fixed(half)]+line_widgets+[fixed(half)]
                elif align_content=="spaceBetween" and len(line_widgets)>1:
                    sequence=[line_widgets[0]]
                    for line in line_widgets[1:]: sequence += [fixed(extra/(len(line_widgets)-1)),line]
                elif align_content=="spaceAround":
                    unit=extra/len(line_widgets); sequence=[fixed(unit/2)]
                    for index,line in enumerate(line_widgets):
                        sequence.append(line)
                        sequence.append(fixed(unit if index+1<len(line_widgets) else unit/2))
                elif align_content=="spaceEvenly":
                    unit=extra/(len(line_widgets)+1); sequence=[fixed(unit)]
                    for line in line_widgets: sequence += [line,fixed(unit)]
            if sequence is None:
                sequence=self.justified_sequence(line_widgets,horizontal,align_content)
            if align_content=="stretch":
                for line in line_widgets: line.set_vexpand(True); line.set_valign(Gtk.Align.FILL)
            widget.set_spacing(int(round(row_gap)))
            for line in sequence: widget.append(line)
            return
        visual=list(children)
        justify=kw(values,"justifyContent","start")
        if kw(values,"direction") in ("row-reverse","column-reverse"):
            if justify=="start": justify="end"
            elif justify=="end": justify="start"
        horizontal=parent_row
        if isinstance(widget,Gtk.Box): visual=self.justified_sequence(visual,horizontal,justify)
        for ch in visual:
            if isinstance(widget,Gtk.FlowBox): widget.insert(ch,-1)
            else: widget.append(ch)
            self.apply_secondary_alignment(ch,values,kind,horizontal)

    def create_native_control(self,tag,node,values,text):
        if tag=="button":
            children=node.get("children",[]) or []
            if any(ch.get("kind") not in ("text",) for ch in children): return None
            return Gtk.Button(label=text or "")
        if tag=="input":
            input_type=control_type(node,self.scope)
            value=control_prop(node,"value",self.scope)
            if input_type in ("button","submit","reset","image"):
                return Gtk.Button(label="" if value is None else str(value))
            if input_type in ("checkbox","radio"):
                widget=Gtk.CheckButton()
                try: widget.set_active(truthy(control_prop(node,"checked",self.scope)))
                except Exception: pass
                return widget
            widget=Gtk.Entry()
            if value is not None: widget.set_text(str(value))
            placeholder=control_prop(node,"placeholder",self.scope)
            if placeholder is not None:
                try: widget.set_placeholder_text(str(placeholder))
                except Exception: pass
            return widget
        if tag=="textarea":
            widget=Gtk.TextView()
            text_value=control_prop(node,"value",self.scope)
            if text_value is not None:
                try: widget.get_buffer().set_text(str(text_value))
                except Exception: pass
            return widget
        if tag=="select":
            widget=Gtk.ComboBoxText()
            options=[c for c in node.get("children",[]) or [] if (c.get("tag") or "").lower()=="option"]
            selected=0; wanted=control_prop(node,"value",self.scope)
            for index,option in enumerate(options):
                option_text=self.subtree_text(option)
                option_value=control_prop(option,"value",self.scope)
                ident=str(option_value if option_value is not None else option_text or index)
                widget.append(ident,option_text)
                if wanted is not None and str(wanted)==ident: selected=index
                elif truthy(control_prop(option,"selected",self.scope)): selected=index
            if options: widget.set_active(selected)
            return widget
        if tag in ("meter","progress"):
            widget=Gtk.ProgressBar()
            try:
                value=float(control_prop(node,"value",self.scope) or 0)
                low=float(control_prop(node,"min",self.scope) or 0)
                high=float(control_prop(node,"max",self.scope) or 1)
                widget.set_fraction(max(0,min(1,(value-low)/(high-low)))) if high!=low else widget.set_fraction(0)
            except Exception: pass
            return widget
        return None

    def create_text_widget(self,node,values,visual=True):
        text,error=text_content(node,self.scope)
        if error: return self.create_placeholder(error,None,"opaque text")
        white_space=kw(values,"whiteSpace") or "normal"
        if self.shared_layout and text is not None:
            try:
                from pango_measurer import normalized_text
                text=normalized_text(text,white_space)
            except Exception: pass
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
        if Pango is not None:
            try:
                attrs=Pango.AttrList()
                if rgb is not None:
                    attrs.insert(Pango.attr_foreground_new(rgb[0],rgb[1],rgb[2]))
                    if rgb[3]<65535: attrs.insert(Pango.attr_foreground_alpha_new(rgb[3]))
                if self.shared_layout:
                    fs=font_size(values,self.env)
                    line_height=length_px(values.get("lineHeight"),self.env,fs,self.env.width)
                    if line_height is None and isinstance(values.get("lineHeight"),dict) and values["lineHeight"].get("kind")=="number":
                        line_height=float(values["lineHeight"].get("value",1))*fs
                    if line_height is not None and line_height>0:
                        attrs.insert(Pango.attr_line_height_new_absolute(int(round(line_height*Pango.SCALE))))
                label.set_attributes(attrs)
            except Exception: pass
        if visual:
            cls=self.cls(); label.add_css_class(cls); self.visual_css(text_paint_values(values),cls,[])
        return label
    def create_placeholder(self,reason,node,subject=None):
        reason_text=str(reason or "placeholder")
        label_text=str(subject or ((node or {}).get("subject") if isinstance(node,dict) else None) or "placeholder")
        overlay=Gtk.Overlay()
        # The full diagnostic remains in the measurement child at zero opacity. This
        # preserves the historic placeholder geometry while keeping the visible text
        # limited to the additive short subject.
        reason_label=Gtk.Label(label=reason_text)
        reason_label.set_wrap(True); reason_label.set_xalign(0.0)
        if Pango is not None:
            try:
                reason_label.set_wrap_mode(Pango.WrapMode.WORD_CHAR)
                attrs=Pango.AttrList()
                # GTK/Pango's natural 11px monospace line box is about 14px;
                # the shared placeholder contract uses 1.4em (15.4px).
                attrs.insert(Pango.attr_line_height_new(1.1))
                reason_label.set_attributes(attrs)
            except Exception: pass
        reason_cls=self.cls(); reason_label.add_css_class(reason_cls)
        self.css.append(f".{reason_cls} {{ opacity: 0; font-size: 11px; font-family: monospace; }}")
        overlay.set_child(reason_label)
        content=Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL)
        content.set_spacing(3); content.set_halign(Gtk.Align.FILL); content.set_valign(Gtk.Align.FILL)
        glyph=Gtk.Label(label="?")
        glyph.set_width_chars(1); glyph.set_halign(Gtk.Align.CENTER); glyph.set_valign(Gtk.Align.CENTER)
        subject_label=Gtk.Label(label=label_text)
        subject_label.set_single_line_mode(True); subject_label.set_xalign(0.0)
        if Pango is not None:
            try: subject_label.set_ellipsize(Pango.EllipsizeMode.END)
            except Exception: pass
        content.append(glyph); content.append(subject_label)
        overlay.add_overlay(content)
        overlay.set_tooltip_text(reason_text)
        try: overlay.update_property([Gtk.AccessibleProperty.DESCRIPTION],[reason_text])
        except Exception: pass
        cls=self.cls(); overlay.add_css_class(cls)
        glyph_cls=self.cls(); glyph.add_css_class(glyph_cls)
        if self.env.color_scheme=="dark":
            ink="#d4d4d4"; border="#a3a3a3"; fill="#262626"; hatch="rgba(255,255,255,0.055)"
        else:
            ink="#404040"; border="#737373"; fill="#f5f5f5"; hatch="rgba(0,0,0,0.045)"
        self.css.append(
            f".{cls} {{ background-color: {fill}; background-image: repeating-linear-gradient(135deg, transparent 0, transparent 5px, {hatch} 5px, {hatch} 6px); color: {ink}; border: 1px dashed {border}; border-radius: 3px; padding: 1px 4px; font-size: 11px; font-family: monospace; }}"
        )
        self.css.append(f".{glyph_cls} {{ border: 1px dashed currentColor; border-radius: 999px; min-width: 12px; min-height: 12px; font-size: 9px; }}")
        if isinstance(node,dict):
            width=node.get("style") and any(d.get("property")=="width" for d in node.get("style",[]) if isinstance(d,dict))
            if width: content.set_halign(Gtk.Align.CENTER)
        overlay.set_hexpand(False); overlay.set_halign(Gtk.Align.START); overlay.set_valign(Gtk.Align.START)
        return overlay
    def register(self,node,widget,issues):
        for item in issues: self.add_issue(item)
        node_id=node.get("id")
        if node_id and node.get("kind") in ("element","layer"):
            self.records.append({"id":node_id,"node":node,"widget":widget,"issues":issues})

    def register_shared(self,node,widget,issues):
        for item in issues: self.add_issue(item)
        node_id=node.get("id")
        if node_id:
            self.records.append({"id":node_id,"node":node,"widget":widget,"issues":issues})

    def shared_exact(self,widget,box):
        try: width=float(box.get("width",0)); height=float(box.get("height",0))
        except Exception: width=height=0.0
        manager=getattr(widget,"_dui_exact_fixed",None)
        if manager is not None: manager.set_exact(width,height)
        widget.set_size_request(max(0,int(math.ceil(width))),max(0,int(math.ceil(height))))
        widget.set_hexpand(False); widget.set_vexpand(False)
        widget.set_halign(Gtk.Align.START); widget.set_valign(Gtk.Align.START)
        if width<=0 or height<=0: widget.set_visible(False)
        return widget

    def create_shared_container(self, accessible_role=None):
        widget=role_widget_type(Gtk.Box,accessible_role)()
        manager=ExactFixedLayoutManager()
        widget.set_layout_manager(manager)
        widget._dui_exact_fixed=manager
        return widget

    def shared_border_offset(self,values):
        fs=font_size(values,self.env)
        return (
            edge_width(values,"Left",self.env,fs,self.env.width),
            edge_width(values,"Top",self.env,fs,self.env.width),
        )

    def shared_put(self,parent,parent_box,child,child_box,parent_values):
        border_left,border_top=self.shared_border_offset(parent_values)
        # Gtk.Fixed positions relative to the parent's content box. dui-layout
        # boxes are viewport border-box rectangles, so remove the native border
        # offset that GTK will add again during allocation. Padding is not emitted
        # on shared containers for the same reason.
        x=float(child_box.get("x",0))-float(parent_box.get("x",0))-border_left
        y=float(child_box.get("y",0))-float(parent_box.get("y",0))-border_top
        manager=getattr(parent,"_dui_exact_fixed",None)
        if manager is not None:
            manager.put(child,x,y,float(child_box.get("width",0)),float(child_box.get("height",0)))
            parent.append(child)
        else:
            parent.put(child,int(round(x)),int(round(y)))

    def subtree_text(self,node):
        if not isinstance(node,dict): return ""
        if node.get("kind")=="text":
            text,error=text_content(node,self.scope)
            return text if error is None and text is not None else ""
        return "".join(self.subtree_text(child) for child in node.get("children",[]) or [])

    def select_options(self,nodes):
        out=[]
        for child in nodes or []:
            if not isinstance(child,dict): continue
            tag=(child.get("tag") or "").lower()
            if child.get("kind")=="element" and tag=="option": out.append(child)
            elif tag=="optgroup" or child.get("kind") in ("fragment","layer"):
                out.extend(self.select_options(child.get("children",[]) or []))
        return out

    def select_display_text(self,node):
        options=self.select_options(node.get("children",[]) or [])
        if not options: return ""
        def option_text(option): return self.subtree_text(option)
        def option_value(option):
            value=control_prop(option,"value",self.scope)
            return str(value) if value is not None else option_text(option)
        value=control_prop(node,"value",self.scope)
        if value is not None:
            for option in options:
                if option_value(option)==str(value): return option_text(option)
        for option in options:
            selected=(option.get("props") or {}).get("selected")
            if selected is not None and eval_expr(selected,self.scope) is not False:
                return option_text(option)
        return option_text(options[0])

    def shared_layout_issues(self,box):
        out=[]
        for text in box.get("unresolved",[]) or []:
            prop=str(text).split(":",1)[0] if isinstance(text,str) and ":" in text else "layout"
            out.append(issue(prop,text,"shared layout used the cascade fallback without this declaration"))
        return out

    def create_shared_text_element(self,text,values,visual=True):
        node={"kind":"text","parts":[{"kind":"literal","value":text}]}
        return self.create_text_widget(node,values,visual)

    def create_fragment_canvas(self,fragments,values,border_left=0.0,border_top=0.0):
        if Pango is None or PangoCairo is None: return None
        color=col(values,"color")
        rgb=pango_rgb(color.get("value") if isinstance(color,dict) else color)
        canvas=Gtk.DrawingArea()
        try: canvas.set_can_target(False)
        except Exception: pass

        def draw(_widget,cr,_width,_height):
            paint_text_fragments(cr,fragments,rgb,border_left,border_top)

        canvas.set_draw_func(draw)
        return canvas


    def build_shared(self,node,parent_values,box,text_covered=False):
        parent_values=parent_values or {}
        kind=node.get("kind")
        if kind=="text":
            widget=None
            fragments=box.get("textLines") or []
            if fragments:
                widget=self.create_fragment_canvas(fragments,parent_values)
            if widget is None and not text_covered:
                widget=self.create_text_widget(node,parent_values)
            if widget is None:
                widget=Gtk.Box()
            self.shared_exact(widget,box)
            self.register_shared(node,widget,self.shared_layout_issues(box))
            return widget
        if kind=="placeholder":
            widget=self.create_placeholder(node.get("reason","placeholder"),node)
            self.shared_exact(widget,box)
            return widget
        if kind not in ("element","layer"):
            widget=self.create_placeholder("unsupported expanded node kind in shared layout: "+str(kind),node)
            self.shared_exact(widget,box)
            self.register_shared(node,widget,self.shared_layout_issues(box))
            return widget
        computed=compute_style(node,parent_values,self.tokens,self.env,self.scope)
        apply_ua_defaults(node,computed)
        values=computed.values
        issues=list(computed.issues)+self.unsupported_issues(computed)+self.shared_layout_issues(box)
        display=kw(values,"display") or ua_display(node.get("tag"))
        if display=="none":
            hidden=Gtk.Box(); hidden.set_visible(False); self.register_shared(node,hidden,issues); return hidden
        tag=(node.get("tag") or "").lower()
        children=node.get("children",[]) or []
        all_text=bool(children) and all(ch.get("kind")=="text" for ch in children)
        text=self.subtree_text(node) if all_text else ""
        text_leaf=all_text and bool(text)
        if tag=="select":
            text=self.select_display_text(node)
            text_leaf=bool(text)
        elif tag in ("input","textarea") and not children:
            text=control_display_text(node,self.scope)
            text_leaf=bool(text)
        appearance_mode=control_appearance_mode(node,values,self.env,self.scope)
        css_accessible_role=control_role(tag,node,self.scope) if appearance_mode=="css" else None
        native_widget=self.create_native_control(tag,node,values,text) if appearance_mode=="native" else None
        fragments=box.get("textLines") or []
        inner_text=None
        if native_widget is not None:
            widget=native_widget
            include_padding=False
        elif text_leaf:
            # A text leaf is a two-box structure: the outer widget paints the
            # element's border/background at the layout border box, while the
            # label occupies only the content box. GTK has no box-sizing control,
            # so putting padding on the outer widget would make GTK add those
            # insets a second time.
            widget=self.create_shared_container(css_accessible_role)
            if not fragments and not text_covered:
                inner_text=self.create_shared_text_element(text,values,visual=True)
            include_padding=False
        elif tag=="svg":
            widget=Gtk.DrawingArea()
            include_padding=False
        else:
            widget=self.create_shared_container(css_accessible_role)
            include_padding=False
        paint_values=native_control_values(values) if native_widget is not None else values
        cls=self.cls(); widget.add_css_class(cls); self.visual_css(paint_values,cls,issues,include_box_insets=include_padding)
        opacity=num(values,"opacity")
        if opacity is not None: widget.set_opacity(max(0,min(1,opacity)))
        overflowx=kw(values,"overflowX"); overflowy=kw(values,"overflowY")
        if overflowx in ("hidden","clip") or overflowy in ("hidden","clip"):
            try: widget.set_overflow(Gtk.Overflow.HIDDEN)
            except Exception: pass
        if kw(values,"writingDirection")=="rtl":
            try: widget.set_direction(Gtk.TextDirection.RTL)
            except Exception: pass
        self.shared_exact(widget,box)
        if inner_text is not None:
            fs=font_size(values,self.env)
            pad_left,pad_right,pad_top,pad_bottom=physical_edges(values,"padding",self.env,fs,self.env.width)
            border_left=edge_width(values,"Left",self.env,fs,self.env.width)
            border_right=edge_width(values,"Right",self.env,fs,self.env.width)
            border_top=edge_width(values,"Top",self.env,fs,self.env.width)
            border_bottom=edge_width(values,"Bottom",self.env,fs,self.env.width)
            try:
                outer_w=float(box.get("width",0)); outer_h=float(box.get("height",0))
            except Exception:
                outer_w=outer_h=0.0
            content_w=max(0,int(math.ceil(outer_w-pad_left-pad_right-border_left-border_right)))
            content_h=max(0,int(math.ceil(outer_h-pad_top-pad_bottom-border_top-border_bottom)))
            inner_text.set_size_request(content_w,content_h)
            inner_text.set_hexpand(False); inner_text.set_vexpand(False)
            inner_text.set_halign(Gtk.Align.START); inner_text.set_valign(Gtk.Align.START)
            manager=getattr(widget,"_dui_exact_fixed",None)
            if manager is not None:
                manager.put(inner_text,pad_left+border_left,pad_top+border_top,content_w,content_h)
                widget.append(inner_text)
            else:
                widget.put(inner_text,int(round(pad_left+border_left)),int(round(pad_top+border_top)))
        if fragments and native_widget is None:
            fs=font_size(values,self.env)
            border_left=edge_width(values,"Left",self.env,fs,self.env.width)
            border_right=edge_width(values,"Right",self.env,fs,self.env.width)
            border_top=edge_width(values,"Top",self.env,fs,self.env.width)
            border_bottom=edge_width(values,"Bottom",self.env,fs,self.env.width)
            try:
                outer_w=float(box.get("width",0)); outer_h=float(box.get("height",0))
            except Exception:
                outer_w=outer_h=0.0
            canvas=self.create_fragment_canvas(fragments,values,border_left,border_top)
            if canvas is not None:
                canvas_w=max(0,outer_w-border_left-border_right)
                canvas_h=max(0,outer_h-border_top-border_bottom)
                manager=getattr(widget,"_dui_exact_fixed",None)
                if manager is not None:
                    manager.put(canvas,0,0,canvas_w,canvas_h)
                    widget.append(canvas)
        if tag=="svg":
            paint_color=vector_color(col(values,"color") or "#000000")
            svgdoc=SvgDocument(node,self.scope,eval_expr,paint_color)
            widget.set_draw_func(svgdoc.draw)
            intrinsic_w,intrinsic_h=svgdoc.root_size()
            if intrinsic_w is not None: widget.set_content_width(int(math.ceil(intrinsic_w)))
            if intrinsic_h is not None: widget.set_content_height(int(math.ceil(intrinsic_h)))
            for vector_node in children:
                pending=[vector_node]
                while pending:
                    item=pending.pop(0)
                    vector_issues=[]
                    if item.get("id") and item.get("id") in svgdoc.unsupported:
                        vector_issues.append(issue("svg",item.get("tag","svg"),svgdoc.unsupported[item.get("id")],True))
                    if item.get("id") and item.get("kind")=="element":
                        record={"id":item["id"],"node":item,"widget":None,"issues":vector_issues,"svg_doc":svgdoc,"svg_root":node.get("id")}
                        self.records.append(record)
                        self.svg_manual.append(record)
                        for vector_issue in vector_issues: self.add_issue(vector_issue)
                    pending.extend(item.get("children",[]) or [])
        elif native_widget is None and getattr(widget,"_dui_exact_fixed",None) is not None:
            for child_box in box.get("children",[]) or []:
                child_node=self.model_nodes.get(child_box.get("id"))
                if child_node is None: continue
                child=self.build_shared(child_node,values,child_box,text_covered=text_covered or bool(fragments))
                self.shared_put(widget,box,child,child_box,values)
        if tag=="select":
            for option in children:
                if (option.get("tag") or "").lower()=="option":
                    hidden=Gtk.Box(); hidden.set_visible(False)
                    self.register_shared(option,hidden,[])
        apply_control_semantics(widget,node,self.scope,text)
        self.register_shared(node,widget,issues)
        self.meta[id(widget)]=(node,values)
        return widget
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
        tag=(node.get("tag") or "").lower()
        appearance_mode=control_appearance_mode(node,values,self.env,self.scope)
        css_accessible_role=control_role(tag,node,self.scope) if appearance_mode=="css" else None
        widget,layout_kind,used_display=self.make_container(values,node,css_accessible_role)
        children=node.get("children",[]) or []
        control_text=""
        if tag=="select":
            control_text=self.select_display_text(node)
        elif tag in ("input","textarea") and not children:
            control_text=control_display_text(node,self.scope)
        elif children and all(ch.get("kind")=="text" for ch in children):
            control_text=self.subtree_text(node)
        native_widget=self.create_native_control(tag,node,values,control_text) if appearance_mode=="native" else None
        if native_widget is not None:
            widget=native_widget; layout_kind="native-control"
        has_max=values.get("maxWidth") is not None or values.get("maxHeight") is not None
        exact_width=isinstance(values.get("width"),dict) and (values.get("width",{}).get("kind") in ("length","clamp") or kw(values,"width")=="fill")
        exact_height=isinstance(values.get("height"),dict) and values.get("height",{}).get("kind") in ("length","clamp")
        constraint_box=None; constraint_manager=None
        participant=widget
        if (has_max or exact_width or exact_height) and kind!="fragment":
            constraint_box=Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
            constraint_manager=ExactBinLayoutManager()
            constraint_box.set_layout_manager(constraint_manager)
            constraint_box.append(widget)
            widget.set_hexpand(True); widget.set_vexpand(True)
            widget.set_halign(Gtk.Align.FILL); widget.set_valign(Gtk.Align.FILL)
            participant=constraint_box
        paint_values=native_control_values(values) if native_widget is not None else values
        cls=self.cls(); widget.add_css_class(cls); self.visual_css(paint_values,cls,issues,include_box_insets=native_widget is None)
        opacity=num(values,"opacity")
        if opacity is not None: participant.set_opacity(max(0,min(1,opacity)))
        overflowx=kw(values,"overflowX"); overflowy=kw(values,"overflowY")
        if overflowx in ("hidden","clip") or overflowy in ("hidden","clip"):
            try: participant.set_overflow(Gtk.Overflow.HIDDEN)
            except Exception: pass
        if kw(values,"writingDirection")=="rtl":
            try:
                widget.set_direction(Gtk.TextDirection.RTL)
                if participant is not widget: participant.set_direction(Gtk.TextDirection.RTL)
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
        if native_widget is not None:
            if tag=="select":
                for ch in children:
                    hidden=Gtk.Box(); hidden.set_visible(False); self.register(ch,hidden,[])
        elif tag=="select":
            # A collapsed HTML select is a replaced control. GTK has no DOM-select box
            # primitive inside arbitrary CSS layout, so draw its resolved control box and
            # the displayed option label; option nodes stay hidden zero-sized records below.
            text=self.select_display_text(node)
            lab=Gtk.Label(label=text); lab.set_xalign(0); lab.set_halign(Gtk.Align.START); widget.append(lab)
            widget.set_hexpand(False)
            for ch in node.get("children",[]) or []:
                hidden=Gtk.Box(); hidden.set_visible(False); self.register(ch,hidden,[])
        elif tag in ("input","textarea") and control_text:
            lab=self.create_shared_text_element(control_text,values,visual=True)
            lab.set_halign(Gtk.Align.START); lab.set_valign(Gtk.Align.CENTER)
            widget.append(lab)
        elif tag=="svg":
            paint_color=vector_color(col(values,"color") or "#000000")
            svgdoc=SvgDocument(node,self.scope,eval_expr,paint_color)
            widget.set_draw_func(svgdoc.draw)
            intrinsic_w,intrinsic_h=svgdoc.root_size()
            if reqw is None and intrinsic_w is not None: widget.set_content_width(int(math.ceil(intrinsic_w)))
            if reqh is None and intrinsic_h is not None: widget.set_content_height(int(math.ceil(intrinsic_h)))
            for vector_node in node.get("children",[]) or []:
                pending=[vector_node]
                while pending:
                    item=pending.pop(0)
                    vector_issues=[]
                    if item.get("id") and item.get("id") in svgdoc.unsupported:
                        vector_issues.append(issue("svg",item.get("tag","svg"),svgdoc.unsupported[item.get("id")],True))
                    if item.get("id") and item.get("kind")=="element":
                        record={"id":item["id"],"node":item,"widget":None,"issues":vector_issues,"svg_doc":svgdoc,"svg_root":node.get("id")}
                        self.records.append(record)
                        self.svg_manual.append(record)
                        for vector_issue in vector_issues: self.add_issue(vector_issue)
                    pending.extend(item.get("children",[]) or [])
        else:
            self.append_children(widget,node,values,layout_kind,parent_base)
        apply_control_semantics(widget,node,self.scope,control_text)
        self.register(node,participant,issues)
        self.meta[id(participant)]=(node,values)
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
        shared=bool(self.shared_layout)
        canvas=Gtk.Fixed() if shared else Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        canvas.set_hexpand(True); canvas.set_vexpand(True)
        if not comp:
            missing=self.create_placeholder("missing component",None)
            if shared: canvas.put(missing,0,0)
            else: canvas.append(missing)
            return canvas,None,"#ffffff"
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
        if shared:
            rootbox=self.shared_layout.get("root") or {}
            root=self.build_shared(rootnode,initial,rootbox)
            canvas.put(root,int(round(float(rootbox.get("x",0)))),int(round(float(rootbox.get("y",0)))))
        else:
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
        target=rec.get("widget")
        if target is None: continue
        ok,bounds=target.compute_bounds(canvas)
        if not ok:
            if not target.get_visible(): boxes.append({"id":rec["id"],"x":0.0,"y":0.0,"width":0.0,"height":0.0})
            continue
        x,y,w,h=rect_tuple(bounds)
        boxes.append({"id":rec["id"],"x":x,"y":y,"width":w,"height":h})
    byid={box["id"]:box for box in boxes}
    for rec in getattr(builder,"svg_manual",[]):
        root=byid.get(rec.get("svg_root"))
        if not root: continue
        local=rec["svg_doc"].node_bounds(rec["node"],root["width"],root["height"])
        if local is None:
            boxes.append({"id":rec["id"],"x":root["x"],"y":root["y"],"width":0.0,"height":0.0})
            continue
        x0,y0,x1,y1=local
        boxes.append({"id":rec["id"],"x":root["x"]+x0,"y":root["y"]+y0,"width":max(0.0,x1-x0),"height":max(0.0,y1-y0)})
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
    # Text bounds arrive as x/y/width/height. Normalize them once and bin them
    # into a coarse spatial grid; large real screens can otherwise turn the
    # glyph-avoidance scan into a quadratic per-badge search.
    text_rects=[(x,y,x+w,y+h) for x,y,w,h in (text_bounds or [])]
    grid_size=32
    occupied=set()
    for x0,y0,x1,y1 in text_rects:
        if x1<=x0 or y1<=y0: continue
        for gx in range(int(math.floor(x0/grid_size)),int(math.floor((x1-1)/grid_size))+1):
            for gy in range(int(math.floor(y0/grid_size)),int(math.floor((y1-1)/grid_size))+1):
                occupied.add((gx,gy))
    def glyph_free(rect):
        x0,y0,x1,y1=rect
        if x1<=x0 or y1<=y0: return False
        for gx in range(int(math.floor(x0/grid_size)),int(math.floor((x1-1)/grid_size))+1):
            for gy in range(int(math.floor(y0/grid_size)),int(math.floor((y1-1)/grid_size))+1):
                if (gx,gy) in occupied: return False
        return True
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
