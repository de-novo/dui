#!/usr/bin/env python3
"""Generate the test fonts of the render-web cells.

The fonts are original probe designs built with fontTools (MIT-licensed build tooling).
Every glyph is a plain box, so a cell measures layout, not a typeface, and draws the same
on every machine whatever fonts it has installed. The output is byte-for-byte the same on
every run: the font's dates are fixed.

- cell-phrase.ttf: one box an em wide for each character of the Japanese scene of
  `wordBreak: auto-phrase`, so six characters fill a line of six ems.
- cell-boxes.ttf: a box 0.6em wide for each printable ASCII character, with an ascent of
  0.9em and a descent of 0.1em, whole pixels at a font size of 20px, so a cell can place
  a box by the font's metrics without measuring them.
- cell-optical.ttf: a variable font with an optical size axis (`opsz`) from 1 to 1000.
  Each printable ASCII character is 0.6em wide and 水 (U+6C34) 1em wide; the x-height is
  0.5em and the cap height 0.7em, as high as `x` and `H`, so `ch`, `ic`, `ex` and `cap` have known lengths. The ink
  of every box widens by 0.5em from the least to the largest optical size, so a cell sees
  which size the font is drawn at.
- cell-math.ttf: an OpenType MATH table over boxes 0.6em wide for each printable ASCII
  character, inked from the baseline to 0.7em. A superscript is raised 0.6em, or 0.2em when
  cramped (`math-shift: compact`), and no other constant raises it further. Its line
  metrics are its own: an ascent of 1.1em and a descent of 0.4em, so a strut of this family
  makes lines 1.5em high. The signs a formula enlarges (cell_math_forms.py) have larger
  forms and pieces: a root sign, a pair of brackets, a sum, an integral, a brace and an arrow.
- cell-caps.ttf: the boxes of cell-boxes.ttf, and small capitals of its own: a box 0.5em
  wide and 0.45em high for each letter, which `smcp` puts in place of a lowercase letter and
  `c2sc` in place of a capital (GSUB), so a picture shows whether the font's own small
  capitals are drawn or smaller capitals are made up.
- cell-palette.ttf: a colour font (COLR version 0) of ASCII boxes 0.6em wide, each drawn as a
  left and a right half in the first and second colour of its palette. Its three palettes
  (CPAL version 1) are a plain one, one marked for a light background and one marked for a
  dark background, so that `font-palette: normal`, `light` and `dark` each draw other colours.

Usage: python generate-cell-fonts.py OUT_DIR
"""

import sys
from pathlib import Path

import cell_math_forms
from fontTools.colorLib.builder import buildCOLR, buildCPAL
from fontTools.feaLib.builder import addOpenTypeFeaturesFromString
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import newTable
from fontTools.ttLib.tables import otTables
from fontTools.ttLib.tables.TupleVariation import TupleVariation

UPEM = 1000
# 2026-01-01T00:00:00Z in seconds since 1904-01-01, the epoch of the head table.
FIXED_DATE = 3850243200
PHRASE_TEXT = "私の名前は中野です"


def box_glyph(width: int, bottom: int, top: int) -> object:
    pen = TTGlyphPen(None)
    pen.moveTo((60, bottom))
    pen.lineTo((width - 60, bottom))
    pen.lineTo((width - 60, top))
    pen.lineTo((60, top))
    pen.closePath()
    return pen.glyph()


def build_boxes(
    characters: str,
    family: str,
    out: Path,
    advance: int = UPEM,
    ascender: int = 880,
    descender: int = -120,
) -> None:
    font = boxes_font(characters, family, advance, ascender, descender)
    font.save(out)


def boxes_font(
    characters: str,
    family: str,
    advance: int,
    ascender: int,
    descender: int,
    ink: tuple[int, int] | None = None,
    more: dict[str, cell_math_forms.Shape] | None = None,
) -> object:
    """A font of one box per character; the ink runs inside the line metrics unless given.

    `more` has further glyphs by name. A name that is `uni` and a code point gets that character.
    """
    more = more or {}
    names = {char: f"uni{ord(char):04X}" for char in sorted(set(characters)) if char != " "}
    order = [".notdef", "space", *names.values()]
    advances = {name: advance for name in order}
    advances["space"] = UPEM // 4
    fb = FontBuilder(UPEM, isTTF=True)
    fb.setupGlyphOrder([*order, *more])
    signs = {int(name[3:], 16): name for name in more if "." not in name}
    characters = {ord(char): name for char, name in names.items()}
    fb.setupCharacterMap({0x20: "space", **characters, **signs})
    bottom, top = ink or (descender + 40, ascender - 80)
    boxes = {name: box_glyph(advances[name], bottom, top) for name in order}
    fb.setupGlyf(boxes | {name: cell_math_forms.outline(shape[1]) for name, shape in more.items()})
    bearings = {name: (shape[0], min(box[0] for box in shape[1])) for name, shape in more.items()}
    fb.setupHorizontalMetrics({name: (advances[name], 60) for name in order} | bearings)
    fb.setupHorizontalHeader(ascent=ascender, descent=descender, lineGap=0)
    fb.setupNameTable(
        {
            "familyName": family,
            "styleName": "Regular",
            "uniqueFontIdentifier": family,
            "fullName": family,
            "psName": family,
        }
    )
    fb.setupOS2(
        sTypoAscender=ascender,
        sTypoDescender=descender,
        sTypoLineGap=0,
        usWinAscent=ascender,
        usWinDescent=-descender,
    )
    fb.setupPost()
    fb.setupMaxp()
    fb.font["head"].created = FIXED_DATE
    fb.font["head"].modified = FIXED_DATE
    return fb.font


# The constants of the MATH table in font units (OpenType MATH, MathConstants). Only the
# superscript shifts differ from what a formula of boxes needs: SuperscriptBaselineDropMax
# and SuperscriptBottomMin never raise a superscript past them (MathML Core §3.4.3).
MATH_CONSTANTS = {
    "ScriptPercentScaleDown": 70,
    "ScriptScriptPercentScaleDown": 50,
    "DelimitedSubFormulaMinHeight": 1300,
    "DisplayOperatorMinHeight": 1300,
    "MathLeading": 150,
    "AxisHeight": 250,
    "AccentBaseHeight": 450,
    "FlattenedAccentBaseHeight": 650,
    "SubscriptShiftDown": 250,
    "SubscriptTopMax": 400,
    "SubscriptBaselineDropMin": 50,
    "SuperscriptShiftUp": 600,
    "SuperscriptShiftUpCramped": 200,
    "SuperscriptBottomMin": 0,
    "SuperscriptBaselineDropMax": 1000,
    "SubSuperscriptGapMin": 150,
    "SuperscriptBottomMaxWithSubscript": 400,
    "SpaceAfterScript": 50,
    "UpperLimitGapMin": 150,
    "UpperLimitBaselineRiseMin": 300,
    "LowerLimitGapMin": 150,
    "LowerLimitBaselineDropMin": 600,
    "StackTopShiftUp": 450,
    "StackTopDisplayStyleShiftUp": 700,
    "StackBottomShiftDown": 350,
    "StackBottomDisplayStyleShiftDown": 700,
    "StackGapMin": 120,
    "StackDisplayStyleGapMin": 280,
    "StretchStackTopShiftUp": 300,
    "StretchStackBottomShiftDown": 300,
    "StretchStackGapAboveMin": 100,
    "StretchStackGapBelowMin": 100,
    "FractionNumeratorShiftUp": 400,
    "FractionNumeratorDisplayStyleShiftUp": 700,
    "FractionDenominatorShiftDown": 350,
    "FractionDenominatorDisplayStyleShiftDown": 700,
    "FractionNumeratorGapMin": 40,
    "FractionNumDisplayStyleGapMin": 120,
    "FractionRuleThickness": 40,
    "FractionDenominatorGapMin": 40,
    "FractionDenomDisplayStyleGapMin": 120,
    "SkewedFractionHorizontalGap": 350,
    "SkewedFractionVerticalGap": 100,
    "OverbarVerticalGap": 120,
    "OverbarRuleThickness": 40,
    "OverbarExtraAscender": 40,
    "UnderbarVerticalGap": 120,
    "UnderbarRuleThickness": 40,
    "UnderbarExtraDescender": 40,
    "RadicalVerticalGap": 50,
    "RadicalDisplayStyleVerticalGap": 150,
    "RadicalRuleThickness": 40,
    "RadicalExtraAscender": 40,
    "RadicalKernBeforeDegree": 280,
    "RadicalKernAfterDegree": -550,
    "RadicalDegreeBottomRaisePercent": 60,
}


def build_math(out: Path) -> None:
    ascii = "".join(chr(code) for code in range(0x21, 0x7F))
    signs = cell_math_forms.glyphs()
    font = boxes_font(ascii, "DuiCellMath", 600, 1100, -400, ink=(0, 700), more=signs)
    constants = otTables.MathConstants()
    for name, value in MATH_CONSTANTS.items():
        if name in ("ScriptPercentScaleDown", "ScriptScriptPercentScaleDown"):
            setattr(constants, name, value)
        elif name in ("DelimitedSubFormulaMinHeight", "DisplayOperatorMinHeight"):
            setattr(constants, name, value)
        elif name == "RadicalDegreeBottomRaisePercent":
            setattr(constants, name, value)
        else:
            setattr(constants, name, cell_math_forms.value_record(value))
    glyph_info = otTables.MathGlyphInfo()
    glyph_info.MathItalicsCorrectionInfo = cell_math_forms.leans()
    glyph_info.MathTopAccentAttachment = None
    glyph_info.ExtendedShapeCoverage = None
    glyph_info.MathKernInfo = None
    math = otTables.MATH()
    math.Version = 0x00010000
    math.MathConstants = constants
    math.MathGlyphInfo = glyph_info
    math.MathVariants = cell_math_forms.variants()
    table = newTable("MATH")
    table.table = math
    font["MATH"] = table
    font.save(out)


# The palettes of cell-palette.ttf, each its two colours as RGBA in 0 to 1, and how CPAL marks
# it: 0 for none, 1 usable with a light background, 2 usable with a dark background.
PALETTES = [
    ((0.80, 0.10, 0.10, 1.0), (0.10, 0.30, 0.85, 1.0), 0),
    ((0.10, 0.55, 0.20, 1.0), (0.95, 0.75, 0.10, 1.0), 1),
    ((0.55, 0.10, 0.60, 1.0), (0.10, 0.10, 0.10, 1.0), 2),
]


def build_palette(out: Path) -> None:
    ascii = "".join(chr(code) for code in range(0x21, 0x7F))
    halves = {}
    layers = {}
    for char in ascii:
        name = f"uni{ord(char):04X}"
        halves[f"{name}.left"] = (600, [(60, 0, 300, 700)])
        halves[f"{name}.right"] = (600, [(300, 0, 540, 700)])
        layers[name] = [(f"{name}.left", 0), (f"{name}.right", 1)]
    font = boxes_font(ascii, "DuiCellPalette", 600, 900, -100, ink=(0, 700), more=halves)
    font["COLR"] = buildCOLR(layers, version=0)
    font["CPAL"] = buildCPAL(
        [[first, second] for first, second, _ in PALETTES],
        paletteTypes=[flag for _, _, flag in PALETTES],
    )
    font.save(out)


def build_caps(out: Path) -> None:
    ascii = "".join(chr(code) for code in range(0x21, 0x7F))
    small = {
        f"uni{ord(letter):04X}.sc": (600, [(50, 0, 550, 450)])
        for letter in "abcdefghijklmnopqrstuvwxyz"
    }
    font = boxes_font(ascii, "DuiCellCaps", 600, 900, -100, more=small)
    lower = " ".join(f"uni{code:04X}" for code in range(ord("a"), ord("z") + 1))
    upper = " ".join(f"uni{code:04X}" for code in range(ord("A"), ord("Z") + 1))
    caps = " ".join(f"uni{code:04X}.sc" for code in range(ord("a"), ord("z") + 1))
    addOpenTypeFeaturesFromString(
        font,
        f"""
        languagesystem DFLT dflt;
        languagesystem latn dflt;
        feature smcp {{ sub [{lower}] by [{caps}]; }} smcp;
        feature c2sc {{ sub [{upper}] by [{caps}]; }} c2sc;
        """,
    )
    font.save(out)


def build_optical(out: Path) -> None:
    family = "DuiCellOptical"
    ascii = [chr(code) for code in range(0x21, 0x7F)]
    names = {char: f"uni{ord(char):04X}" for char in [*ascii, "水"]}
    order = [".notdef", "space", *names.values()]
    advances = {name: 600 for name in order}
    advances["space"] = UPEM // 4
    advances[names["水"]] = UPEM
    ascender, descender = 900, -100
    bottom, top = descender + 40, ascender - 80
    fb = FontBuilder(UPEM, isTTF=True)
    fb.setupGlyphOrder(order)
    fb.setupCharacterMap({0x20: "space", **{ord(char): name for char, name in names.items()}})
    # The narrowest ink, at the least optical size: 80 units wide, 60 from the left side.
    # `x` and `H` stand on the baseline as high as the x-height and the cap height, so
    # these lengths agree whether a browser reads them from the font's table or the glyphs.
    heights = {names["x"]: (0, 500), names["H"]: (0, 700)}
    fb.setupGlyf({name: box_glyph(200, *heights.get(name, (bottom, top))) for name in order})
    fb.setupHorizontalMetrics({name: (advances[name], 60) for name in order})
    fb.setupHorizontalHeader(ascent=ascender, descent=descender, lineGap=0)
    fb.setupNameTable(
        {
            "familyName": family,
            "styleName": "Regular",
            "uniqueFontIdentifier": family,
            "fullName": family,
            "psName": family,
        }
    )
    fb.setupOS2(
        version=4,
        sTypoAscender=ascender,
        sTypoDescender=descender,
        sTypoLineGap=0,
        usWinAscent=ascender,
        usWinDescent=-descender,
        sxHeight=500,
        sCapHeight=700,
    )
    fb.setupPost()
    fb.setupFvar([("opsz", 1, 1, 1000, "Optical Size")], [])
    # The right edge of each box moves 500 units out at the largest optical size; the four
    # phantom points of the glyph stay.
    widen = [(0, 0), (500, 0), (500, 0), (0, 0), (0, 0), (0, 0), (0, 0), (0, 0)]
    fb.setupGvar(
        {name: [TupleVariation({"opsz": (0, 1.0, 1.0)}, list(widen))] for name in order}
    )
    fb.setupMaxp()
    fb.font["head"].created = FIXED_DATE
    fb.font["head"].modified = FIXED_DATE
    fb.font.save(out)


def main() -> None:
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    build_boxes(PHRASE_TEXT, "DuiCellPhrase", out / "cell-phrase.ttf")
    ascii = "".join(chr(code) for code in range(0x21, 0x7F))
    build_boxes(ascii, "DuiCellBoxes", out / "cell-boxes.ttf", 600, 900, -100)
    build_optical(out / "cell-optical.ttf")
    build_math(out / "cell-math.ttf")
    build_palette(out / "cell-palette.ttf")
    build_caps(out / "cell-caps.ttf")


if __name__ == "__main__":
    main()
