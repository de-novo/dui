#!/usr/bin/env python3
"""JSON-lines Pango text measurer for the shared dui-layout box writer.

The Rust composition root owns process and file I/O. This helper owns only GTK's
text stack: Pango font selection, shaping and line breaking. Units coming in
are CSS pixels; Pango font descriptions use points at 96 CSS px per inch.
"""
from __future__ import annotations

import json
import sys

import cairo
import gi

gi.require_version("Pango", "1.0")
gi.require_version("PangoCairo", "1.0")
from gi.repository import Pango, PangoCairo

_surface = cairo.ImageSurface(cairo.FORMAT_ARGB32, 1, 1)
_context = PangoCairo.create_context(cairo.Context(_surface))
# CSS text layout uses fractional glyph advances. Cairo's default hinted
# metrics quantise widths and line heights to whole device pixels, which is
# visible in the shared geometry comparisons.
_font_options = cairo.FontOptions()
_font_options.set_hint_metrics(cairo.HINT_METRICS_OFF)
_font_options.set_hint_style(cairo.HINT_STYLE_NONE)
PangoCairo.context_set_font_options(_context, _font_options)
_context.set_round_glyph_positions(False)


def normalized_text(text: str, white_space: str) -> str:
    if white_space in ("pre", "pre-wrap"):
        return text
    out = []
    pending_space = False
    for ch in text:
        if ch == "\n" and white_space == "pre-line":
            out.append(ch)
            pending_space = False
        elif ch.isspace():
            pending_space = True
        else:
            if pending_space:
                out.append(" ")
            pending_space = False
            out.append(ch)
    if pending_space:
        out.append(" ")
    return "".join(out)


CSS_GENERIC_FAMILY_ALIASES = {
    "system-ui": "sans-serif",
    "ui-sans-serif": "sans-serif",
    "ui-monospace": "monospace",
}


def css_font_family_list(value: str) -> list[str]:
    families = []
    current = []
    quote = None
    escaped = False

    def commit() -> None:
        family = "".join(current).strip()
        if family:
            families.append(family)
        current.clear()

    for ch in value:
        if escaped:
            current.append(ch)
            escaped = False
        elif ch == "\\":
            escaped = True
        elif quote is not None:
            if ch == quote:
                quote = None
            else:
                current.append(ch)
        elif ch in ("\"", "'"):
            quote = ch
        elif ch == ",":
            commit()
        else:
            current.append(ch)
    commit()

    normalized = []
    for family in families:
        mapped = CSS_GENERIC_FAMILY_ALIASES.get(family.casefold(), family)
        if mapped not in normalized:
            normalized.append(mapped)
    return normalized or ["sans-serif"]


def css_font_families(value: str) -> str:
    return ",".join(css_font_family_list(value))


def pango_font_description(font: dict) -> Pango.FontDescription:
    size = float(font.get("size") or 16.0)
    family = str(font.get("family") or "sans-serif")
    description = Pango.FontDescription(css_font_families(family))
    # Pango font descriptions are points. GTK CSS px are CSS pixels; at the
    # fixed 96dpi CSS reference pixel, one px is 0.75pt.
    description.set_size(max(1, int(round(size * 0.75 * Pango.SCALE))))
    try:
        description.set_weight(int(round(float(font.get("weight") or 400))))
    except Exception:
        pass
    if font.get("italic"):
        description.set_style(Pango.Style.ITALIC)
    return description


def insert_text_attributes(attrs: Pango.AttrList, font: dict, line_height) -> None:
    letter_spacing = float(font.get("letterSpacing") or 0.0)
    if letter_spacing:
        attrs.insert(Pango.attr_letter_spacing_new(int(round(letter_spacing * Pango.SCALE))))
    if isinstance(line_height, (int, float)) and float(line_height) > 0:
        attrs.insert(Pango.attr_line_height_new_absolute(int(round(float(line_height) * Pango.SCALE))))


def configure_text_layout(layout: Pango.Layout, font: dict, line_height, attrs: Pango.AttrList | None = None) -> None:
    layout.set_font_description(pango_font_description(font))
    attrs = attrs or Pango.AttrList()
    insert_text_attributes(attrs, font, line_height)
    layout.set_attributes(attrs)


def measuring_layout(text: str, style: dict, available_width: float | None) -> Pango.Layout:
    font = style.get("font") or {}
    line_height = style.get("lineHeight")
    white_space = str(style.get("whiteSpace") or "normal")
    text = normalized_text(text, white_space)
    layout = Pango.Layout(_context)
    configure_text_layout(layout, font, line_height)

    nowrap = white_space in ("nowrap", "pre")
    if available_width is not None and not nowrap:
        layout.set_width(max(0, int(round(float(available_width) * Pango.SCALE))))
    else:
        layout.set_width(-1)
    layout.set_wrap(Pango.WrapMode.WORD_CHAR)
    layout.set_text(text, -1)
    return layout


def measure(text: str, style: dict, available_width: float | None) -> dict:
    font = style.get("font") or {}
    size = float(font.get("size") or 16.0)
    line_height = style.get("lineHeight")
    layout = measuring_layout(text, style, available_width)
    width_units, height_units = layout.get_size()
    width = width_units / Pango.SCALE
    height = height_units / Pango.SCALE
    effective_line = float(line_height) if isinstance(line_height, (int, float)) and float(line_height) > 0 else max(size * 1.2, float(height) / max(1, layout.get_line_count()))
    iterator = layout.get_iter()
    ascent = (iterator.get_baseline() / Pango.SCALE) if iterator is not None else effective_line * 0.8
    return {
        "width": float(width),
        "height": float(height),
        "ascent": float(ascent),
    }


def main() -> int:
    for line in sys.stdin:
        try:
            request = json.loads(line)
            answer = measure(
                str(request.get("text") or ""),
                request.get("style") or {},
                request.get("availableWidth"),
            )
        except Exception:
            answer = {"width": 0.0, "height": 0.0, "ascent": 0.0}
        sys.stdout.write(json.dumps(answer, separators=(",", ":")) + "\n")
        sys.stdout.flush()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
