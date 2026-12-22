"""Writes the small test fonts of the page-font comparison (fixtures/page-fonts).

The glyphs are simple geometric shapes drawn here, not letters from any typeface. Each printable
ASCII character gets its own advance and shape, so text set in these fonts is easy to tell from
any installed font. Run with fontTools (MIT) and brotli installed:

    python3 make_fonts.py

It writes the fonts into fonts/. They are committed; this script documents how they were made.
"""

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.pens.t2CharStringPen import T2CharStringPen
from fontTools.ttLib import TTFont, TTCollection
from fontTools.ttLib.tables import otTables
from fontTools.colorLib.builder import buildCOLR, buildCPAL
from fontTools.feaLib.builder import addOpenTypeFeaturesFromString
import os
import shutil

EM = 1000
CHARS = [chr(c) for c in range(0x20, 0x7F)]


def name(char):
    return "space" if char == " " else f"u{ord(char):04X}"


def advance(char, width_scale=1.0):
    code = ord(char)
    base = 300 if char == " " else 420 + (code * 37) % 260
    return int(base * width_scale)


def draw(pen, char, weight=0.0, slant=0.0, width_scale=1.0, cubic=False):
    """A stem whose height depends on the character, and a triangle beside it."""
    if char == " ":
        return
    code = ord(char)
    adv = advance(char, width_scale)
    stem = int(70 + 110 * weight)
    top = 450 + (code * 53) % 300
    left = 60

    def point(x, y):
        return (round(x + slant * y), y)

    pen.moveTo(point(left, 0))
    pen.lineTo(point(left + stem, 0))
    pen.lineTo(point(left + stem, top))
    pen.lineTo(point(left, top))
    pen.closePath()
    right = adv - 60
    # Every weight draws the same contours, so a variable font can interpolate them.
    if adv < 520 * width_scale:
        return
    mid = min(left + stem + 40, right - 60)
    peak = 200 + (code * 29) % 350
    pen.moveTo(point(mid, 0))
    pen.lineTo(point(right, 0))
    if cubic:
        pen.curveTo(point(right, peak / 2), point((mid + right) / 2, peak), point(mid, peak))
    else:
        pen.qCurveTo(point(right, peak), point(mid, peak))
    pen.closePath()


def glyph_set(weight=0.0, slant=0.0, width_scale=1.0, chars=CHARS):
    glyphs, metrics = {}, {}
    pen = TTGlyphPen(None)
    glyphs[".notdef"] = notdef()
    metrics[".notdef"] = (500, 50)
    for char in chars:
        pen = TTGlyphPen(None)
        draw(pen, char, weight, slant, width_scale)
        glyphs[name(char)] = pen.glyph()
        metrics[name(char)] = (advance(char, width_scale), 60)
    return glyphs, metrics


def notdef():
    pen = TTGlyphPen(None)
    pen.moveTo((50, 0))
    pen.lineTo((450, 0))
    pen.lineTo((450, 700))
    pen.lineTo((50, 700))
    pen.closePath()
    pen.moveTo((100, 50))
    pen.lineTo((100, 650))
    pen.lineTo((400, 650))
    pen.lineTo((400, 50))
    pen.closePath()
    return pen.glyph()


def base(family, style, chars=CHARS, ascent=800, descent=200, gap=0):
    order = [".notdef"] + [name(c) for c in chars]
    fb = FontBuilder(EM, isTTF=True)
    fb.setupGlyphOrder(order)
    fb.setupCharacterMap({ord(c): name(c) for c in chars})
    fb.setupHorizontalHeader(ascent=ascent, descent=-descent, lineGap=gap)
    fb.setupNameTable({"familyName": family, "styleName": style})
    fb.metrics = (ascent, descent, gap)
    return fb


def finish(fb, path, weight_class=400, italic=False):
    ascent, descent, gap = fb.metrics
    fb.setupOS2(
        usWeightClass=weight_class,
        sTypoAscender=ascent,
        sTypoDescender=-descent,
        sTypoLineGap=gap,
        usWinAscent=ascent,
        usWinDescent=descent,
        fsSelection=(0x01 if italic else 0) | (0x20 if weight_class >= 700 else 0) | (0x40 if not italic and weight_class < 700 else 0),
    )
    fb.font["head"].macStyle = (1 if weight_class >= 700 else 0) | (2 if italic else 0)
    fb.setupPost()
    fb.save(path)
    return path


def static(path, family, style, weight=0.0, slant=0.0, weight_class=400, italic=False, chars=CHARS, **metrics):
    fb = base(family, style, chars, **metrics)
    glyphs, hmtx = glyph_set(weight, slant, chars=chars)
    fb.setupGlyf(glyphs)
    fb.setupHorizontalMetrics(hmtx)
    return finish(fb, path, weight_class, italic)


def with_features(path):
    """`ss01` swaps lowercase a for capital A's shape; `liga` joins f and i."""
    font = TTFont(path)
    order = font.getGlyphOrder() + ["f_i"]
    font.setGlyphOrder(order)
    font["glyf"].glyphOrder = order
    pen = TTGlyphPen(None)
    draw(pen, "Q", 1.0)
    font["glyf"]["f_i"] = pen.glyph()
    font["hmtx"]["f_i"] = (900, 60)
    addOpenTypeFeaturesFromString(
        font,
        "feature ss01 { sub u0061 by u0041; } ss01;\nfeature liga { sub u0066 u0069 by f_i; } liga;\n",
    )
    font.save(path)


def variable(path):
    from fontTools.varLib import build
    from fontTools.designspaceLib import DesignSpaceDocument, AxisDescriptor, SourceDescriptor
    os.makedirs("build", exist_ok=True)
    light = static("build/var-light.ttf", "Dui Test Var", "Thin", weight=0.0, weight_class=100)
    heavy = static("build/var-heavy.ttf", "Dui Test Var", "Black", weight=2.5, weight_class=900)
    doc = DesignSpaceDocument()
    axis = AxisDescriptor()
    axis.tag, axis.name, axis.minimum, axis.default, axis.maximum = "wght", "Weight", 100, 100, 900
    doc.addAxis(axis)
    for file, value in [(light, 100), (heavy, 900)]:
        source = SourceDescriptor()
        source.path, source.location = file, {"Weight": value}
        doc.addSource(source)
    font, _, _ = build(doc)
    font.save(path)


def cff(path):
    order = [".notdef"] + [name(c) for c in CHARS]
    fb = FontBuilder(EM, isTTF=False)
    fb.setupGlyphOrder(order)
    fb.setupCharacterMap({ord(c): name(c) for c in CHARS})
    charstrings = {}
    for glyph in order:
        pen = T2CharStringPen(advance(" ") if glyph == ".notdef" else 0, None)
        if glyph != ".notdef":
            char = chr(int(glyph[1:], 16)) if glyph != "space" else " "
            pen = T2CharStringPen(advance(char), None)
            draw(pen, char, 0.6, cubic=True)
        charstrings[glyph] = pen.getCharString()
    fb.setupCFF("DuiTestCff-Regular", {"FullName": "Dui Test Cff"}, charstrings, {})
    fb.setupHorizontalMetrics({g: (advance(" ") if g in (".notdef",) else advance(chr(int(g[1:], 16)) if g != "space" else " "), 60) for g in order})
    fb.setupHorizontalHeader(ascent=800, descent=-200)
    fb.setupNameTable({"familyName": "Dui Test Cff", "styleName": "Regular"})
    fb.metrics = (800, 200, 0)
    finish(fb, path)


def color(path, version):
    """Each glyph is its two shapes in two palette colours (COLR v0), or a stem filled with a
    linear gradient between two palette entries and a solid triangle (COLR v1)."""
    chars = [c for c in CHARS if c != " "]
    fb = base("Dui Test Color", "Regular", CHARS)
    glyphs, hmtx = glyph_set(0.4)
    layers = {}
    for char in chars:
        stem, tri = f"{name(char)}.stem", f"{name(char)}.tri"
        pen = TTGlyphPen(None)
        draw(_Only(pen, 0), char, 0.4)
        glyphs[stem] = pen.glyph()
        pen = TTGlyphPen(None)
        draw(_Only(pen, 1), char, 0.4)
        glyphs[tri] = pen.glyph()
        hmtx[stem] = hmtx[tri] = hmtx[name(char)]
        if version == 0:
            layers[name(char)] = [(stem, 0), (tri, 1)]
        else:
            layers[name(char)] = (otTables.PaintFormat.PaintColrLayers, [
                {"Format": otTables.PaintFormat.PaintGlyph, "Glyph": stem, "Paint": {
                    "Format": otTables.PaintFormat.PaintLinearGradient,
                    "ColorLine": {"ColorStop": [(0.0, 0), (1.0, 2)]},
                    "x0": 0, "y0": 0, "x1": 0, "y1": 700, "x2": 300, "y2": 0}},
                {"Format": otTables.PaintFormat.PaintGlyph, "Glyph": tri, "Paint": {
                    "Format": otTables.PaintFormat.PaintSolid, "PaletteIndex": 1, "Alpha": 1.0}},
            ])
    fb.setupGlyphOrder([".notdef"] + [name(c) for c in CHARS] + sorted(g for g in glyphs if "." in g and g != ".notdef"))
    fb.setupCharacterMap({ord(c): name(c) for c in CHARS})
    fb.setupGlyf(glyphs)
    fb.setupHorizontalMetrics(hmtx)
    fb.font["COLR"] = buildCOLR(layers, version=version)
    fb.font["CPAL"] = buildCPAL([
        [(0.80, 0.10, 0.10, 1.0), (0.10, 0.30, 0.85, 1.0), (0.95, 0.75, 0.10, 1.0)],
        [(0.10, 0.55, 0.20, 1.0), (0.55, 0.10, 0.60, 1.0), (0.10, 0.10, 0.10, 1.0)],
    ])
    finish(fb, path)


class _Only:
    """A pen that passes on only the `index`-th contour."""

    def __init__(self, pen, index):
        self.pen, self.index, self.at = pen, index, -1

    def moveTo(self, p):
        self.at += 1
        if self.at == self.index:
            self.pen.moveTo(p)

    def __getattr__(self, attr):
        method = getattr(self.pen, attr)
        return lambda *args: method(*args) if self.at == self.index else None


def main():
    fonts = os.path.join(os.path.dirname(os.path.abspath(__file__)), "fonts")
    os.makedirs(fonts, exist_ok=True)
    os.chdir(fonts)
    regular = static("DuiTestSans-Regular.ttf", "Dui Test Sans", "Regular", 0.0)
    with_features(regular)
    static("DuiTestSans-Bold.ttf", "Dui Test Sans", "Bold", 1.2, weight_class=700)
    static("DuiTestSans-Italic.ttf", "Dui Test Sans", "Italic", 0.0, slant=0.25, italic=True)
    static("DuiTestTall.ttf", "Dui Test Tall", "Regular", 0.3, ascent=950, descent=350, gap=250)
    # Digits only, as a face of a `unicode-range` subset often is: it has no `m`.
    static("DuiTestDigits.ttf", "Dui Test Digits", "Regular", 2.0, chars=[chr(c) for c in range(0x30, 0x3A)])
    variable("DuiTestVar.ttf")
    cff("DuiTestCff.otf")
    color("DuiTestColor-COLRv0.ttf", 0)
    color("DuiTestColor-COLRv1.ttf", 1)
    for flavor in ["woff", "woff2"]:
        font = TTFont(regular)
        font.flavor = flavor
        font.save(f"DuiTestSans-Regular.{flavor}")
    collection = TTCollection()
    collection.fonts = [TTFont("DuiTestTall.ttf"), TTFont("DuiTestSans-Bold.ttf")]
    collection.save("DuiTestPair.ttc")
    with open("DuiTestBroken.woff2", "wb") as broken:
        broken.write(open("DuiTestSans-Regular.woff2", "rb").read()[:200])
    shutil.rmtree("build")


if __name__ == "__main__":
    main()
