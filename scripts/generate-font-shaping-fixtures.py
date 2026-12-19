#!/usr/bin/env python3
"""Generate the synthetic font-shaping fixtures of issue #1583.

The fonts are original probe designs built programmatically with fontTools
(MIT-licensed build tooling): every glyph is a plain rectangle whose advance
carries the probe value, so the fixture measures shaping inputs rather than
any real typeface. Three fonts are produced:

- 1583-digits.ttf: proportional digit advances with a `tnum` single-substitution
  feature that swaps in uniform tabular variants (and a no-op `pnum`).
- 1583-ligatures.ttf: `liga` (default-on) and `dlig` (default-off) ligature
  substitutions whose ligature advance differs from the component sum.
- 1583-variable.ttf: a `wght` variation axis (100..900, default 400) whose HVAR
  adds exactly +100 units per glyph advance at the normalized maximum.

Usage: fontTools python generate-font-shaping-fixtures.py OUT_DIR
"""
import sys
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.feaLib.builder import addOpenTypeFeaturesFromString
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import newTable
from fontTools.ttLib.tables import otTables
from fontTools.varLib.builder import (
    buildVarData,
    buildVarRegionList,
    buildVarStore,
)

UPEM = 1000
ASCENDER = 800
DESCENDER = -200


def rect_glyph(width: int) -> object:
    pen = TTGlyphPen(None)
    inset = 20
    pen.moveTo((inset, 0))
    pen.lineTo((max(width - inset, inset + 1), 0))
    pen.lineTo((max(width - inset, inset + 1), 700))
    pen.lineTo((inset, 700))
    pen.closePath()
    return pen.glyph()


def base_builder(glyph_order, charmap, advances, family: str) -> FontBuilder:
    fb = FontBuilder(UPEM, isTTF=True)
    fb.setupGlyphOrder(glyph_order)
    fb.setupCharacterMap(charmap)
    glyphs = {name: rect_glyph(advances.get(name, 400)) for name in glyph_order}
    fb.setupGlyf(glyphs)
    fb.setupHorizontalMetrics({name: (advances.get(name, 400), 0) for name in glyph_order})
    fb.setupHorizontalHeader(ascent=ASCENDER, descent=DESCENDER)
    fb.setupNameTable({"familyName": family, "styleName": "Regular", "uniqueFontIdentifier": family, "fullName": family, "psName": family})
    fb.setupOS2()
    fb.setupPost()
    fb.setupMaxp()
    return fb


def build_digits(out: Path) -> None:
    order = [".notdef", "space"]
    # Proportional digits: advances 420..510 in steps of 10, tabular uniform 500.
    prop_names = []
    tab_names = []
    advances = {"space": 300}
    charmap = {0x20: "space"}
    for digit in range(10):
        prop = f"d{digit}"
        tab = f"d{digit}.tnum"
        prop_names.append(prop)
        tab_names.append(tab)
        advances[prop] = 420 + digit * 10
        advances[tab] = 500
        charmap[ord(str(digit))] = prop
    order += prop_names + tab_names
    fb = base_builder(order, charmap, advances, "DuiProbeDigits")
    font = fb.font
    substitutions = "\n".join(f"    sub {prop} by {tab};" for prop, tab in zip(prop_names, tab_names))
    fea = f"""
languagesystem DFLT dflt;
languagesystem latn dflt;
feature tnum {{
{substitutions}
}} tnum;
feature pnum {{
}} pnum;
"""
    addOpenTypeFeaturesFromString(font, fea)
    font.save(out / "1583-digits.ttf")


def build_ligatures(out: Path) -> None:
    order = [".notdef", "space", "f", "i", "l", "f_i", "f_f_i"]
    advances = {
        "space": 300,
        "f": 320,
        "i": 240,
        "l": 260,
        "f_i": 460,  # ligature advance below the 320+240 component sum
        "f_f_i": 640,  # discretionary ligature below the 320+320+240 sum
    }
    charmap = {0x20: "space", ord("f"): "f", ord("i"): "i", ord("l"): "l"}
    fb = base_builder(order, charmap, advances, "DuiProbeLigatures")
    font = fb.font
    fea = """
languagesystem DFLT dflt;
languagesystem latn dflt;
feature liga {
    sub f i by f_i;
} liga;
feature dlig {
    sub f f i by f_f_i;
} dlig;
"""
    addOpenTypeFeaturesFromString(font, fea)
    font.save(out / "1583-ligatures.ttf")


def build_variable(out: Path) -> None:
    order = [".notdef", "space", "a", "zero"]
    advances = {"space": 300, "a": 400, "zero": 450}
    charmap = {0x20: "space", ord("a"): "a", ord("0"): "zero"}
    fb = base_builder(order, charmap, advances, "DuiProbeVariable")
    font = fb.font
    fb.setupFvar([("wght", 100.0, 400.0, 900.0, "Weight")], [])
    # HVAR: one region spanning the positive normalized wght range with a peak
    # delta of exactly +100 units per glyph advance at the normalized maximum.
    # There is no delta-set index mapping, so glyph IDs index the single VarData
    # subtable directly (OpenType HVAR implicit indexing).
    region_list = buildVarRegionList([{"wght": (0.0, 1.0, 1.0)}], ["wght"])
    var_data = buildVarData([0], [], optimize=False)
    for _name in order:
        var_data.addItem([100])
    store = buildVarStore(region_list, [var_data])
    hvar_table = newTable("HVAR")
    hvar = hvar_table.table = otTables.HVAR()
    hvar.Version = 0x00010000
    hvar.VarStore = store
    hvar.AdvWidthMap = None
    hvar.LsbMap = None
    hvar.RsbMap = None
    font["HVAR"] = hvar_table
    font.save(out / "1583-variable.ttf")


def main() -> None:
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(".")
    out.mkdir(parents=True, exist_ok=True)
    build_digits(out)
    build_ligatures(out)
    build_variable(out)


if __name__ == "__main__":
    main()
