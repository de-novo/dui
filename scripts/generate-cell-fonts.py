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

Usage: python generate-cell-fonts.py OUT_DIR
"""

import sys
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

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
    names = {char: f"uni{ord(char):04X}" for char in sorted(set(characters)) if char != " "}
    order = [".notdef", "space", *names.values()]
    advances = {name: advance for name in order}
    advances["space"] = UPEM // 4
    fb = FontBuilder(UPEM, isTTF=True)
    fb.setupGlyphOrder(order)
    fb.setupCharacterMap({0x20: "space", **{ord(char): name for char, name in names.items()}})
    bottom, top = descender + 40, ascender - 80
    fb.setupGlyf({name: box_glyph(advances[name], bottom, top) for name in order})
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
    fb.font.save(out)


def main() -> None:
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    build_boxes(PHRASE_TEXT, "DuiCellPhrase", out / "cell-phrase.ttf")
    ascii = "".join(chr(code) for code in range(0x21, 0x7F))
    build_boxes(ascii, "DuiCellBoxes", out / "cell-boxes.ttf", 600, 900, -100)


if __name__ == "__main__":
    main()
