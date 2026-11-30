#!/usr/bin/env python3
"""Capture authored GtkLabel widgets or independently realize lowered text.run plans.

Opt-in GTK 4.24.1 experiment. Uses gtk_label_get_layout / label.get_layout directly
(never an auxiliary layout) for direction, resolved glyph/font runs, and extents.
Pure extraction/realization helpers are importable without GTK.
"""

import gzip
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time
import unicodedata
import xml.etree.ElementTree as ET

HERE = Path(__file__).resolve().parent
VIEWPORTS = ((390, 844), (1440, 920))
PINNED_GTK_VERSION = "4.24.1"
DEFAULT_PANGO_SCALE = 1024
EXTRACT_MODES = (
    "source",
    "neutral-ltr-source",
)
REALIZE_MODES = (
    "target",
    "repeat",
    "text-changed",
    "font-size",
    "font-fallback",
    "language-changed",
    "direction-rtl-auto",
    "direction-rtl-explicit",
    "neutral-ltr-target",
    "neutral-rtl",
)
PLAN_KEY_BY_MODE = {
    "target": "target",
    "repeat": "repeat",
    "text-changed": "textChanged",
    "font-size": "fontSize",
    "font-fallback": "fontFallback",
    "language-changed": "languageChanged",
    "direction-rtl-auto": "directionRtlAuto",
    "direction-rtl-explicit": "directionRtlExplicit",
    "neutral-ltr-target": "neutralTarget",
    "neutral-rtl": "neutralRtl",
}


def load_authored(path=None):
    target = Path(path) if path is not None else HERE / "authored.json"
    data = json.loads(target.read_text(encoding="utf-8"))
    if data.get("meaning") != "text.run":
        raise ValueError(f"invalid authored meaning: {data.get('meaning')!r}")
    if data.get("sourceOperation") != "Gtk.Label":
        raise ValueError(f"invalid sourceOperation: {data.get('sourceOperation')!r}")
    if data.get("targetOperation") != "pango-layout":
        raise ValueError(f"invalid targetOperation: {data.get('targetOperation')!r}")
    for key in ("primary", "neutral"):
        spec = data.get(key) or {}
        if not isinstance(spec.get("text"), str) or not spec["text"]:
            raise ValueError(f"authored.{key}.text must be non-empty")
        if spec.get("direction") not in ("ltr", "rtl"):
            raise ValueError(f"authored.{key}.direction must be ltr or rtl")
        if not isinstance(spec.get("language"), str) or not spec["language"]:
            raise ValueError(f"authored.{key}.language must be non-empty")
        font = spec.get("font") or {}
        if not isinstance(font.get("family"), str) or not font["family"]:
            raise ValueError(f"authored.{key}.font.family must be non-empty")
        if float(font.get("size", 0)) <= 0:
            raise ValueError(f"authored.{key}.font.size must be positive")
    return data


def parse_source_ui(path=None):
    target = Path(path) if path is not None else HERE / "source.ui"
    root = ET.fromstring(target.read_text(encoding="utf-8"))
    if root.tag != "interface":
        raise ValueError(f"expected <interface> root, got <{root.tag}>")
    labels = {}
    for elem in root.findall("object"):
        obj_id = elem.attrib.get("id")
        obj_class = elem.attrib.get("class")
        if not obj_id or not obj_class:
            raise ValueError("every top-level <object> in source.ui needs class and id")
        props = {prop.attrib["name"]: (prop.text or "") for prop in elem.findall("property")}
        attrs = []
        attrs_el = elem.find("attributes")
        if attrs_el is not None:
            for attr_el in attrs_el.findall("attribute"):
                attrs.append({
                    "name": attr_el.attrib.get("name"),
                    "value": attr_el.attrib.get("value"),
                })
        labels[obj_id] = {"class": obj_class, "properties": props, "attributes": attrs}
    return labels


def build_css(authored):
    pres = authored["presentation"]
    bg = pres["background"]
    fg = pres["textColor"]
    family = pres["contextFontFamily"]
    size_px = int(pres["contextFontSizePx"])
    pad = int(pres["stagePadding"])
    return " ".join([
        "window, box {"
        f" background-color: {bg}; color: {fg};"
        f" font-family: {family}; font-size: {size_px}px;"
        " font-weight: 400; font-style: normal;"
        " padding: 0; margin: 0; border: none; border-radius: 0;"
        " box-shadow: none; outline: none; min-width: 0; min-height: 0; }",
        f"#stage {{ padding: {pad}px; }}",
        "label {"
        f" background-color: transparent; color: {fg};"
        f" font-family: {family}; font-size: {size_px}px;"
        " font-weight: 400; font-style: normal;"
        " padding: 0; margin: 0; border: none; border-radius: 0;"
        " box-shadow: none; outline: none; min-width: 0; min-height: 0; }",
    ])


def normalize_rect(rect):
    x, y, w, h = rect
    x0 = min(x, x + w)
    x1 = max(x, x + w)
    y0 = min(y, y + h)
    y1 = max(y, y + h)
    return [x0, y0, x1 - x0, y1 - y0]


def _clean_number(value):
    num = round(float(value), 4)
    if num.is_integer():
        return int(num)
    return num


def direction_to_name(direction, ltr_value, rtl_value, none_value=None, default_direction=None):
    effective = direction
    if none_value is not None and effective == none_value:
        effective = default_direction
    if effective == ltr_value:
        return "ltr"
    if effective == rtl_value:
        return "rtl"
    raise ValueError(f"unsupported Gtk.TextDirection: {direction!r}")


def raw_direction_name(direction, ltr_value, rtl_value, none_value=None):
    if none_value is not None and direction == none_value:
        return "none"
    if direction == ltr_value:
        return "ltr"
    if direction == rtl_value:
        return "rtl"
    raise ValueError(f"unsupported Gtk.TextDirection: {direction!r}")


def name_to_direction(name, ltr_value, rtl_value):
    if name == "ltr":
        return ltr_value
    if name == "rtl":
        return rtl_value
    raise ValueError(f"unsupported direction name: {name!r}")


def style_to_name(style, style_map):
    for name, value in style_map.items():
        if style == value:
            return name
    nick = getattr(style, "value_nick", None)
    if nick in style_map:
        return nick
    raise ValueError(f"unsupported Pango.Style: {style!r}")


def font_desc_to_dict(desc, style_map, pango_scale=DEFAULT_PANGO_SCALE):
    if desc is None:
        return None
    family = desc.get_family() or ""
    raw_size = int(desc.get_size())
    is_abs = bool(desc.get_size_is_absolute())
    size = _clean_number(raw_size / float(pango_scale))
    unit = "px" if is_abs else "pt"
    weight = int(desc.get_weight())
    style = style_to_name(desc.get_style(), style_map)
    return {
        "family": family,
        "size": size,
        "unit": unit,
        "weight": weight,
        "style": style,
        "pangoString": desc.to_string(),
        "sizeIsAbsolute": is_abs,
    }


def neutral_font_from_details(details):
    return {
        "family": details["family"],
        "size": details["size"],
        "unit": details["unit"],
        "weight": details["weight"],
        "style": details["style"],
    }


def _read_attr_list(attr_list, attr_type_map):
    font_desc = None
    language = None
    attr_types_seen = []
    if attr_list is None:
        return font_desc, language, attr_types_seen
    attrs = list(attr_list.get_attributes()) if hasattr(attr_list, "get_attributes") else []
    for attr in attrs:
        klass = getattr(attr, "klass", None)
        atype = getattr(klass, "type", getattr(attr, "type", None))
        attr_types_seen.append(getattr(atype, "value_nick", str(atype)))
        if atype == attr_type_map["font_desc"]:
            typed = attr.as_font_desc() if hasattr(attr, "as_font_desc") else attr
            font_desc = getattr(typed, "desc", None)
        elif atype == attr_type_map["language"]:
            typed = attr.as_language() if hasattr(attr, "as_language") else attr
            language = getattr(typed, "value", None)
    return font_desc, language, attr_types_seen


def extract_from_label(
    label,
    direction_map,
    style_map,
    attr_type_map,
    default_direction=None,
    pango_scale=DEFAULT_PANGO_SCALE,
):
    """Extract text, font, language, and direction from a live GtkLabel."""
    text = label.get_text()
    if not isinstance(text, str) or len(text) == 0:
        raise RuntimeError("GtkLabel text is empty")

    attr_list = label.get_attributes()
    attr_font_desc, attr_lang, attr_types_seen = _read_attr_list(attr_list, attr_type_map)

    ctx = label.get_pango_context()
    ctx_font_desc = ctx.get_font_description() if ctx is not None else None
    ctx_lang_obj = ctx.get_language() if ctx is not None else None
    ctx_font = font_desc_to_dict(ctx_font_desc, style_map, pango_scale=pango_scale)
    ctx_lang = ctx_lang_obj.to_string() if ctx_lang_obj is not None else None

    if attr_font_desc is not None:
        req_font = font_desc_to_dict(attr_font_desc, style_map, pango_scale=pango_scale)
        font_source = "pango-attr-font-desc"
    elif ctx_font is not None:
        req_font = ctx_font
        font_source = "pango-context"
    else:
        raise RuntimeError("GtkLabel has neither attribute font-desc nor context font description")

    if attr_lang is not None:
        req_lang = attr_lang.to_string() if hasattr(attr_lang, "to_string") else str(attr_lang)
        language_source = "pango-attr-language"
    elif ctx_lang is not None:
        req_lang = ctx_lang
        language_source = "pango-context"
    else:
        raise RuntimeError("GtkLabel has neither attribute language nor context language")

    raw_dir = raw_direction_name(
        label.get_direction(),
        direction_map["ltr"],
        direction_map["rtl"],
        none_value=direction_map.get("none"),
    )
    resolved_widget_dir = direction_to_name(
        label.get_direction(),
        direction_map["ltr"],
        direction_map["rtl"],
        none_value=direction_map.get("none"),
        default_direction=default_direction,
    )

    values = {
        "text": text,
        "font": neutral_font_from_details(req_font),
        "language": req_lang,
        "direction": resolved_widget_dir,
    }
    return {
        "operation": "Gtk.Label",
        "values": values,
        "requested": {
            "text": text,
            "useMarkup": bool(label.get_use_markup()),
            "useUnderline": bool(label.get_use_underline()),
            "font": req_font,
            "fontSource": font_source,
            "contextFont": ctx_font,
            "language": req_lang,
            "languageSource": language_source,
            "contextLanguage": ctx_lang,
            "widgetDirectionRaw": raw_dir,
            "widgetDirection": resolved_widget_dir,
            "attributeTypes": attr_types_seen,
            "attributesString": attr_list.to_string() if (attr_list is not None and hasattr(attr_list, "to_string")) else None,
        },
    }


def apply_font_dict_to_desc(font_dict, desc, style_map, weight_factory, pango_scale=DEFAULT_PANGO_SCALE):
    desc.set_family(str(font_dict["family"]))
    size_pango = int(round(float(font_dict["size"]) * pango_scale))
    if font_dict["unit"] == "px":
        desc.set_absolute_size(size_pango)
    elif font_dict["unit"] == "pt":
        desc.set_size(size_pango)
    else:
        raise ValueError(f"unsupported font unit: {font_dict['unit']!r}")
    desc.set_weight(weight_factory(int(font_dict["weight"])))
    if font_dict["style"] not in style_map:
        raise ValueError(f"unsupported font style: {font_dict['style']!r}")
    desc.set_style(style_map[font_dict["style"]])
    return desc


def realize_into_label(
    label,
    plan,
    direction_map,
    style_map,
    pango_factory,
    pango_scale=DEFAULT_PANGO_SCALE,
):
    """Configure a fresh GtkLabel solely from a lowered pango-layout plan."""
    if plan.get("operation") != "pango-layout":
        raise ValueError(f"expected pango-layout operation, got {plan.get('operation')!r}")
    fields = plan.get("fields") or {}
    text = fields.get("text")
    font = fields.get("font")
    language = fields.get("language")
    direction = fields.get("direction")

    if not isinstance(text, str) or not text:
        raise ValueError("lowered plan text must be non-empty")
    if not isinstance(font, dict):
        raise ValueError("lowered plan font must be an object")
    if not isinstance(language, str) or not language:
        raise ValueError("lowered plan language must be non-empty")
    if direction not in ("ltr", "rtl"):
        raise ValueError(f"lowered plan direction must be ltr or rtl, got {direction!r}")

    label.set_use_markup(False)
    label.set_use_underline(False)
    label.set_text(text)

    desc = apply_font_dict_to_desc(
        font,
        pango_factory["new_font_desc"](),
        style_map,
        pango_factory["weight"],
        pango_scale=pango_scale,
    )
    attrs = pango_factory["new_attr_list"]()
    attrs.insert(pango_factory["attr_font_desc_new"](desc))
    lang_obj = pango_factory["language_from_string"](language)
    attrs.insert(pango_factory["attr_language_new"](lang_obj))
    label.set_attributes(attrs)

    label.set_direction(name_to_direction(direction, direction_map["ltr"], direction_map["rtl"]))

    platform_fields = plan.get("platformFields") or {}
    requested_auto_dir = platform_fields.get("pangoAutoDir", None)
    if requested_auto_dir is not None and not isinstance(requested_auto_dir, bool):
        raise ValueError(f"pangoAutoDir must be bool or None, got {requested_auto_dir!r}")

    return {
        "appliedFields": {
            "text": text,
            "font": dict(font),
            "language": language,
            "direction": direction,
        },
        "requestedAutoDir": requested_auto_dir,
    }


def pango_direction_name(value, pango_dir_map):
    try:
        key = int(value)
    except (TypeError, ValueError):
        key = value
    if key in pango_dir_map:
        return pango_dir_map[key]
    return getattr(value, "value_nick", f"unknown({value!r})")


def _rect_to_list(rect, scale=1.0):
    return [
        _clean_number(rect.x / scale),
        _clean_number(rect.y / scale),
        _clean_number(rect.width / scale),
        _clean_number(rect.height / scale),
    ]


def _union_rects(rects):
    x0 = min(r[0] for r in rects)
    y0 = min(r[1] for r in rects)
    x1 = max(r[0] + r[2] for r in rects)
    y1 = max(r[1] + r[3] for r in rects)
    return [_clean_number(x0), _clean_number(y0), _clean_number(x1 - x0), _clean_number(y1 - y0)]


def compute_token_spans(layout_text, char_positions, tokens):
    spans = []
    for token in tokens:
        start = layout_text.find(token)
        if start < 0:
            continue
        end = start + len(token)
        chars = [c for c in char_positions if start <= c["charIndex"] < end]
        if not chars:
            continue
        rect = _union_rects([c["visualPosPx"] for c in chars])
        spans.append({
            "token": token,
            "startChar": start,
            "endChar": end - 1,
            "charCount": len(chars),
            "rectPx": rect,
            "xMin": rect[0],
            "xMax": _clean_number(rect[0] + rect[2]),
            "xMid": _clean_number(rect[0] + rect[2] / 2.0),
        })
    visual_order = [entry["token"] for entry in sorted(spans, key=lambda e: (e["xMin"], e["xMax"]))]
    return spans, visual_order


def inspect_label_layout(
    label,
    direction_map,
    style_map,
    pango_dir_map,
    find_base_dir,
    default_direction=None,
    pango_scale=DEFAULT_PANGO_SCALE,
    tokens=(),
    script_enum=None,
):
    """Inspect gtk_label_get_layout / label.get_layout directly (no auxiliary layout)."""
    layout = label.get_layout()
    if layout is None:
        raise RuntimeError("label.get_layout() returned None")

    layout_text = layout.get_text()
    layout_bytes = layout_text.encode("utf-8")
    ctx = layout.get_context()
    ctx_font = font_desc_to_dict(ctx.get_font_description(), style_map, pango_scale=pango_scale) if ctx is not None else None
    ctx_lang_obj = ctx.get_language() if ctx is not None else None
    ctx_lang = ctx_lang_obj.to_string() if ctx_lang_obj is not None else None
    ctx_base_dir = pango_direction_name(ctx.get_base_dir(), pango_dir_map) if ctx is not None else None

    line = layout.get_line_readonly(0) if hasattr(layout, "get_line_readonly") else layout.get_line(0)
    if line is not None and hasattr(line, "get_resolved_direction"):
        resolved_dir = pango_direction_name(line.get_resolved_direction(), pango_dir_map)
    elif hasattr(layout, "get_direction"):
        resolved_dir = pango_direction_name(layout.get_direction(0), pango_dir_map)
    else:
        resolved_dir = None

    layout_dir_at_0 = (
        pango_direction_name(layout.get_direction(0), pango_dir_map)
        if hasattr(layout, "get_direction")
        else None
    )
    text_strong_dir = pango_direction_name(find_base_dir(layout_text, -1), pango_dir_map)

    ink_pango, logical_pango = layout.get_extents()
    ink_px, logical_px = layout.get_pixel_extents()
    baseline_pango = int(layout.get_baseline())
    off_x, off_y = tuple(label.get_layout_offsets())

    runs = []
    effective_fonts = []
    effective_font_keys = set()
    effective_languages = []

    it = layout.get_iter()
    visual_idx = 0
    while True:
        run = it.get_run_readonly() if hasattr(it, "get_run_readonly") else it.get_run()
        if run is not None and getattr(run, "item", None) is not None:
            item = run.item
            offset = int(item.offset)
            length = int(item.length)
            num_chars = int(item.num_chars)
            run_text = layout_bytes[offset : offset + length].decode("utf-8", errors="replace")
            analysis = item.analysis
            level = int(analysis.level)
            lang_obj = getattr(analysis, "language", None)
            eff_lang = lang_obj.to_string() if lang_obj is not None else None
            if eff_lang is not None and eff_lang not in effective_languages:
                effective_languages.append(eff_lang)

            script_val = getattr(analysis, "script", None)
            if script_enum is not None and isinstance(script_val, int):
                try:
                    script_val = script_enum(script_val)
                except ValueError:
                    pass
            script_name = getattr(script_val, "value_nick", str(script_val))

            font_obj = getattr(analysis, "font", None)
            eff_font = None
            if font_obj is not None:
                desc_pt = font_obj.describe()
                desc_abs = (
                    font_obj.describe_with_absolute_size()
                    if hasattr(font_obj, "describe_with_absolute_size")
                    else desc_pt
                )
                eff_font = {
                    "family": desc_abs.get_family() or "",
                    "sizePx": _clean_number(int(desc_abs.get_size()) / float(pango_scale)),
                    "weight": int(desc_abs.get_weight()),
                    "style": style_to_name(desc_abs.get_style(), style_map),
                    "describe": desc_pt.to_string(),
                    "describeAbsolute": desc_abs.to_string(),
                }
                fkey = (eff_font["describe"], eff_font["describeAbsolute"])
                if fkey not in effective_font_keys:
                    effective_font_keys.add(fkey)
                    effective_fonts.append(eff_font)

            glyphs_obj = run.glyphs
            num_glyphs = int(glyphs_obj.num_glyphs)
            advance_pango = int(glyphs_obj.get_width()) if hasattr(glyphs_obj, "get_width") else 0
            run_ink, run_logical = it.get_run_extents()

            runs.append({
                "visualRunIndex": visual_idx,
                "byteOffset": offset,
                "byteLength": length,
                "numChars": num_chars,
                "text": run_text,
                "bidiLevel": level,
                "bidiDirection": "rtl" if (level % 2 == 1) else "ltr",
                "script": script_name,
                "effectiveLanguage": eff_lang,
                "effectiveFont": eff_font,
                "numGlyphs": num_glyphs,
                "advancePango": advance_pango,
                "advancePx": _clean_number(advance_pango / float(pango_scale)),
                "inkRectPx": _rect_to_list(run_ink, float(pango_scale)),
                "logicalRectPx": _rect_to_list(run_logical, float(pango_scale)),
            })
            visual_idx += 1
        if not it.next_run():
            break

    char_positions = []
    byte_cursor = 0
    for char_index, ch in enumerate(layout_text):
        pos = layout.index_to_pos(byte_cursor)
        raw_px = _rect_to_list(pos, float(pango_scale))
        visual_px = [_clean_number(v) for v in normalize_rect(raw_px)]
        char_positions.append({
            "charIndex": char_index,
            "byteOffset": byte_cursor,
            "char": ch,
            "codepoint": f"U+{ord(ch):04X}",
            "bidi": unicodedata.bidirectional(ch),
            "rawPosPx": raw_px,
            "visualPosPx": visual_px,
        })
        byte_cursor += len(ch.encode("utf-8"))

    token_spans, token_visual_order = compute_token_spans(layout_text, char_positions, tokens)

    layout_attrs = layout.get_attributes()
    return {
        "layoutSource": "gtk_label_get_layout",
        "layoutText": layout_text,
        "textMatchesLabel": layout_text == label.get_text(),
        "lineCount": int(layout.get_line_count()),
        "autoDir": bool(layout.get_auto_dir()),
        "unknownGlyphs": int(layout.get_unknown_glyphs_count()),
        "baselinePango": baseline_pango,
        "baselinePx": _clean_number(baseline_pango / float(pango_scale)),
        "layoutOffsets": [int(off_x), int(off_y)],
        "extentsPango": {
            "ink": _rect_to_list(ink_pango, 1.0),
            "logical": _rect_to_list(logical_pango, 1.0),
        },
        "extentsPx": {
            "ink": _rect_to_list(ink_pango, float(pango_scale)),
            "logical": _rect_to_list(logical_pango, float(pango_scale)),
        },
        "pixelExtents": {
            "ink": _rect_to_list(ink_px, 1.0),
            "logical": _rect_to_list(logical_px, 1.0),
        },
        "contextFont": ctx_font,
        "contextLanguage": ctx_lang,
        "contextBaseDir": ctx_base_dir,
        "widgetDirection": direction_to_name(
            label.get_direction(),
            direction_map["ltr"],
            direction_map["rtl"],
            none_value=direction_map.get("none"),
            default_direction=default_direction,
        ),
        "widgetDirectionRaw": raw_direction_name(
            label.get_direction(),
            direction_map["ltr"],
            direction_map["rtl"],
            none_value=direction_map.get("none"),
        ),
        "defaultWidgetDirection": raw_direction_name(
            default_direction,
            direction_map["ltr"],
            direction_map["rtl"],
            none_value=direction_map.get("none"),
        ) if default_direction is not None else None,
        "textStrongBaseDir": text_strong_dir,
        "resolvedDirection": resolved_dir,
        "layoutDirectionAt0": layout_dir_at_0,
        "layoutAttributesString": layout_attrs.to_string() if (layout_attrs is not None and hasattr(layout_attrs, "to_string")) else None,
        "runLevels": [r["bidiLevel"] for r in runs],
        "totalGlyphs": sum(r["numGlyphs"] for r in runs),
        "effectiveRunFonts": effective_fonts,
        "effectiveRunLanguages": effective_languages,
        "runs": runs,
        "charPositions": char_positions,
        "tokenSpans": token_spans,
        "tokenVisualOrder": token_visual_order,
    }


def read_label_measure(label, horizontal_value, vertical_value):
    h_res = tuple(label.measure(horizontal_value, -1))
    v_res = tuple(label.measure(vertical_value, -1))
    return {
        "horizontal": {"min": int(h_res[0]), "nat": int(h_res[1])},
        "vertical": {"min": int(v_res[0]), "nat": int(v_res[1])},
    }


def linked_runtime():
    rows = []
    seen = set()
    interesting = (
        "libgtk-4",
        "libglib-2.0",
        "libgobject-2.0",
        "libpango-1.0",
        "libpangocairo-1.0",
        "libpangoft2-1.0",
        "libharfbuzz",
        "libfontconfig",
        "libfreetype",
        "libcairo.so",
    )
    try:
        lines = Path("/proc/self/maps").read_text(encoding="utf-8", errors="replace").splitlines()
    except OSError as error:
        return {"error": str(error), "maps": []}
    for line in lines:
        parts = line.split()
        if len(parts) < 6:
            continue
        path = parts[-1]
        if not path.startswith("/") or path in seen:
            continue
        if not any(token in path for token in interesting):
            continue
        seen.add(path)
        try:
            data = Path(path).read_bytes()
            stat = os.stat(path)
        except OSError as error:
            rows.append({"path": path, "error": str(error)})
            continue
        rows.append({
            "path": path,
            "sha256": hashlib.sha256(data).hexdigest(),
            "size": stat.st_size,
        })
    marker = None
    marker_path = Path("/etc/gtk-pinned-runtime")
    if marker_path.is_file():
        marker = marker_path.read_text(encoding="utf-8")
    return {"maps": rows, "runtimeMarker": marker}


def _read_bounds(widget, window):
    result = widget.compute_bounds(window)
    if isinstance(result, tuple):
        ok, rect = result[0], result[1]
    else:
        ok, rect = True, result
    if not ok:
        return None
    if hasattr(rect, "get_x"):
        return [float(rect.get_x()), float(rect.get_y()), float(rect.get_width()), float(rect.get_height())]
    return [float(rect.origin.x), float(rect.origin.y), float(rect.size.width), float(rect.size.height)]


def _wait_for_stable_label(
    GLib,
    Gtk,
    window,
    label,
    width,
    height,
    expected_auto_dir=None,
    min_elapsed_s=0.12,
    timeout_s=4.0,
):
    ctx = GLib.MainContext.default()
    start = time.monotonic()
    deadline = start + timeout_s
    last = None
    stable_ticks = 0
    while time.monotonic() < deadline:
        while ctx.pending():
            ctx.iteration(False)
        label_bounds = _read_bounds(label, window)
        label_measure = read_label_measure(
            label,
            Gtk.Orientation.HORIZONTAL,
            Gtk.Orientation.VERTICAL,
        )
        layout = label.get_layout()
        ink_px, logical_px = layout.get_pixel_extents()
        offsets = tuple(label.get_layout_offsets())
        stage = window.get_child()
        auto_dir_ok = (expected_auto_dir is None) or (bool(layout.get_auto_dir()) == bool(expected_auto_dir))
        ready = (
            window.get_width() == width
            and window.get_height() == height
            and stage is not None
            and stage.get_width() > 0
            and stage.get_height() > 0
            and label.get_width() > 0
            and label.get_height() > 0
            and label_bounds is not None
            and label_bounds[2] > 0
            and label_bounds[3] > 0
            and label_measure["horizontal"]["nat"] > 0
            and label_measure["vertical"]["nat"] > 0
            and logical_px.width > 0
            and logical_px.height > 0
            and auto_dir_ok
        )
        if ready:
            snapshot = (
                label_bounds,
                label_measure,
                (int(ink_px.x), int(ink_px.y), int(ink_px.width), int(ink_px.height)),
                (int(logical_px.x), int(logical_px.y), int(logical_px.width), int(logical_px.height)),
                offsets,
                bool(layout.get_auto_dir()),
            )
            if snapshot == last:
                stable_ticks += 1
                if stable_ticks >= 4 and (time.monotonic() - start) >= min_elapsed_s:
                    return label_bounds, label_measure
            else:
                last = snapshot
                stable_ticks = 0
        time.sleep(0.025)
    raise RuntimeError(f"label layout failed to stabilize before timeout (last={last})")


def _new_stage_box(Gtk):
    stage = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
    stage.set_name("stage")
    stage.set_halign(Gtk.Align.FILL)
    stage.set_valign(Gtk.Align.FILL)
    stage.set_hexpand(True)
    stage.set_vexpand(True)
    return stage


def _new_independent_label(Gtk, name):
    label = Gtk.Label()
    label.set_name(name)
    label.set_use_markup(False)
    label.set_use_underline(False)
    label.set_wrap(False)
    label.set_single_line_mode(False)
    label.set_selectable(False)
    label.set_can_focus(False)
    label.set_focusable(False)
    label.set_halign(Gtk.Align.START)
    label.set_valign(Gtk.Align.START)
    label.set_xalign(0.0)
    label.set_yalign(0.0)
    label.set_hexpand(False)
    label.set_vexpand(False)
    return label


def run_capture(phase, out_dir, authored_path=None):
    if phase not in ("extract", "realize"):
        raise ValueError(f"phase must be 'extract' or 'realize', got {phase!r}")
    sys.path.insert(0, str(HERE.parent / "gtk-grid-native"))
    from probe import gtk_version, import_gtk, snapshot_window

    Gdk, GLib, Gtk = import_gtk()
    import gi

    gi.require_version("Pango", "1.0")
    from gi.repository import GdkX11, Pango

    Gtk.init()
    version = gtk_version(Gtk)["version"]
    assert version == PINNED_GTK_VERSION, f"expected GTK {PINNED_GTK_VERSION}, got {version}"

    direction_map = {
        "ltr": Gtk.TextDirection.LTR,
        "rtl": Gtk.TextDirection.RTL,
        "none": Gtk.TextDirection.NONE,
    }
    style_map = {
        "normal": Pango.Style.NORMAL,
        "italic": Pango.Style.ITALIC,
        "oblique": Pango.Style.OBLIQUE,
    }
    attr_type_map = {
        "font_desc": Pango.AttrType.FONT_DESC,
        "language": Pango.AttrType.LANGUAGE,
    }
    pango_dir_map = {
        int(Pango.Direction.LTR): "ltr",
        int(Pango.Direction.RTL): "rtl",
        int(Pango.Direction.TTB_LTR): "ttb-ltr",
        int(Pango.Direction.TTB_RTL): "ttb-rtl",
        int(Pango.Direction.WEAK_LTR): "weak-ltr",
        int(Pango.Direction.WEAK_RTL): "weak-rtl",
        int(Pango.Direction.NEUTRAL): "neutral",
    }
    pango_factory = {
        "new_font_desc": Pango.FontDescription,
        "new_attr_list": Pango.AttrList,
        "attr_font_desc_new": Pango.attr_font_desc_new,
        "attr_language_new": Pango.attr_language_new,
        "language_from_string": Pango.Language.from_string,
        "weight": Pango.Weight,
    }

    authored = load_authored(authored_path)
    css = Gtk.CssProvider()
    css_text = build_css(authored)
    if hasattr(css, "load_from_string"):
        css.load_from_string(css_text)
    else:
        css.load_from_data(css_text.encode("utf-8"))
    Gtk.StyleContext.add_provider_for_display(
        Gdk.Display.get_default(),
        css,
        Gtk.STYLE_PROVIDER_PRIORITY_USER,
    )

    out = Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)
    scale = int(os.environ["GDK_SCALE"])
    linked = linked_runtime()
    modes = EXTRACT_MODES if phase == "extract" else REALIZE_MODES

    extract_object_id = {
        "source": authored["primaryLabelId"],
        "neutral-ltr-source": authored["neutralLabelId"],
    }
    extract_direction = {
        "source": authored["primary"]["direction"],
        "neutral-ltr-source": authored["neutral"]["direction"],
    }
    extract_read_file = {
        "source": "read.json",
        "neutral-ltr-source": "read-neutral.json",
    }

    for width, height in VIEWPORTS:
        case = out / f"{width}-{scale}"
        case.mkdir(parents=True, exist_ok=True)
        for mode in modes:
            requested_auto_dir = None
            if phase == "extract":
                builder = Gtk.Builder.new_from_file(str(HERE / "source.ui"))
                obj_id = extract_object_id[mode]
                label = builder.get_object(obj_id)
                assert label is not None, f"missing authored label {obj_id}"
                label.set_direction(
                    name_to_direction(
                        extract_direction[mode],
                        direction_map["ltr"],
                        direction_map["rtl"],
                    )
                )
            else:
                lowered = json.loads((case / "lowered.json").read_text(encoding="utf-8"))
                plan = lowered[PLAN_KEY_BY_MODE[mode]]
                label = _new_independent_label(Gtk, f"realized-{mode}")
                realized = realize_into_label(
                    label,
                    plan,
                    direction_map,
                    style_map,
                    pango_factory,
                    pango_scale=Pango.SCALE,
                )
                requested_auto_dir = realized["requestedAutoDir"]

            stage = _new_stage_box(Gtk)
            stage.append(label)
            window = Gtk.Window(decorated=False, resizable=False)
            window.set_default_size(width, height)
            window.set_child(stage)
            if requested_auto_dir is not None:
                window.realize()
                label.get_layout().set_auto_dir(bool(requested_auto_dir))
            window.present()

            label_bounds, label_measure = _wait_for_stable_label(
                GLib,
                Gtk,
                window,
                label,
                width,
                height,
                expected_auto_dir=requested_auto_dir,
                min_elapsed_s=0.14,
            )

            assert window.get_scale_factor() == scale

            extracted = extract_from_label(
                label,
                direction_map,
                style_map,
                attr_type_map,
                default_direction=Gtk.Widget.get_default_direction(),
                pango_scale=Pango.SCALE,
            )
            if phase == "extract":
                (case / extract_read_file[mode]).write_text(
                    json.dumps(
                        {"operation": extracted["operation"], "values": extracted["values"]},
                        indent=2,
                        ensure_ascii=False,
                    )
                    + "\n",
                    encoding="utf-8",
                )

            tokens = authored["tokens"]["neutral"] if mode.startswith("neutral-") else authored["tokens"]["primary"]
            layout_info = inspect_label_layout(
                label,
                direction_map,
                style_map,
                pango_dir_map,
                Pango.find_base_dir,
                default_direction=Gtk.Widget.get_default_direction(),
                pango_scale=Pango.SCALE,
                tokens=tokens,
                script_enum=Pango.Script,
            )
            if requested_auto_dir is not None:
                assert layout_info["autoDir"] is bool(requested_auto_dir), (
                    f"label.get_layout().get_auto_dir() did not persist as {requested_auto_dir!r}"
                )

            window.get_display().sync()
            xid = GdkX11.X11Surface.get_xid(window.get_surface())
            xwd = subprocess.check_output(["xwd", "-silent", "-nobdrs", "-screen", "-id", hex(xid)])
            (case / f"{mode}.xwd.gz").write_bytes(gzip.compress(xwd, mtime=0))
            snap = snapshot_window(window, str(case / f"{mode}.png"))
            assert [snap["width"], snap["height"]] == [width * scale, height * scale]

            if requested_auto_dir is not None:
                assert bool(label.get_layout().get_auto_dir()) is bool(requested_auto_dir), (
                    "label.get_layout().get_auto_dir() changed during capture"
                )

            record = {
                "gtk": version,
                "pango": Pango.version_string(),
                "backend": os.environ.get("GDK_BACKEND"),
                "mode": mode,
                "viewport": [width, height],
                "scale": scale,
                "requestedAutoDir": requested_auto_dir,
                "extractedValues": extracted["values"],
                "requested": extracted["requested"],
                "layout": layout_info,
                "labelMeasure": label_measure,
                "labelBounds": label_bounds,
                "linked": linked,
                "capture": snap,
                "x11": {"xid": hex(xid), "xwdSha256": hashlib.sha256(xwd).hexdigest()},
            }
            (case / f"{mode}.json").write_text(
                json.dumps(record, indent=2, ensure_ascii=False) + "\n",
                encoding="utf-8",
            )
            window.destroy()


def main():
    args = sys.argv[1:]
    authored_path = None
    if "--authored" in args:
        idx = args.index("--authored")
        if idx + 1 >= len(args):
            raise SystemExit("missing value for --authored")
        authored_path = args[idx + 1]
        del args[idx : idx + 2]
    if len(args) != 2:
        raise SystemExit("usage: capture.py [--authored <path>] <extract|realize> <out-dir>")
    run_capture(args[0], args[1], authored_path=authored_path)


if __name__ == "__main__":
    main()
