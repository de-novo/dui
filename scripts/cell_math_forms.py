"""The signs of cell-math.ttf that a formula enlarges, and their part of the MATH table.

Each sign is made of plain boxes that show which way it stands: a root sign has its foot on
the left, a bracket its arms toward the content, an arrow its head at the end. A sign has two
larger forms, and all but the sum and the integral also pieces that make any size.
"""

from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib.tables import otTables

# Left, bottom, right and top of a box, in font units.
Box = tuple[int, int, int, int]
# An advance and the boxes of a glyph.
Shape = tuple[int, list[Box]]
# A piece: its shape, how much of its start and end may be covered, whether it repeats.
Piece = tuple[Shape, int, int, bool]

LEAST_OVERLAP = 50


def root(height: int, advance: int) -> Shape:
    """Hangs 0.2em below the baseline, with the stem at its right edge."""
    top = height - 200
    return (advance, [(advance - 60, -200, advance, top), (100, -200, advance, -140)])


def bracket(height: int, advance: int, opens: bool) -> Shape:
    top = height - 200
    boxes = [(80, -200, 140, top), (80, -200, advance - 40, -140), (80, top - 60, advance - 40, top)]
    return (advance, boxes if opens else mirrored(boxes, advance))


def mirrored(boxes: list[Box], advance: int) -> list[Box]:
    return [(advance - right, low, advance - left, high) for left, low, right, high in boxes]


def bracket_pieces(opens: bool) -> list[Piece]:
    advance = 500
    stem = (80, 0, 140, 600)
    ends = [[stem, (80, 0, 460, 60)], [stem], [stem, (80, 540, 460, 600)]]
    shapes = [(advance, boxes if opens else mirrored(boxes, advance)) for boxes in ends]
    return [
        (shapes[0], 0, 400, False),
        (shapes[1], 400, 400, True),
        (shapes[2], 400, 0, False),
    ]


def total(height: int, advance: int) -> Shape:
    """The sum: three bars and a stem."""
    low, right = -200, advance - 60
    middle = low + height // 2
    bars = [(60, at, right, at + 60) for at in (low, middle - 30, low + height - 60)]
    return (advance, [(60, low, 120, low + height), *bars])


def slanted(height: int, advance: int) -> Shape:
    """The integral: a lower half to the left of its upper half."""
    low, middle, right = -200, -200 + height // 2, advance - 60
    return (advance, [(60, low, 160, middle), (right - 100, middle, right, low + height)])


def brace(width: int) -> Shape:
    middle = width // 2
    feet = [(0, 700, 60, 800), (width - 60, 700, width, 800)]
    return (width, [(0, 800, width, 860), *feet, (middle - 30, 860, middle + 30, 960)])


def arrow(width: int) -> Shape:
    return (width, [(40, 220, width - 40, 280), (width - 140, 120, width - 40, 380)])


BRACE_PIECES: list[Piece] = [
    ((300, [(0, 800, 300, 860), (0, 700, 60, 800)]), 0, 200, False),
    ((300, [(0, 800, 300, 860)]), 200, 200, True),
    ((300, [(0, 800, 300, 860), (120, 860, 180, 960)]), 100, 100, False),
    ((300, [(0, 800, 300, 860)]), 200, 200, True),
    ((300, [(0, 800, 300, 860), (240, 700, 300, 800)]), 200, 0, False),
]
ROOT_PIECES: list[Piece] = [
    ((560, [(500, 0, 560, 800), (100, 0, 560, 60)]), 0, 600, False),
    ((560, [(500, 0, 560, 500)]), 400, 400, True),
]
ARROW_PIECES: list[Piece] = [
    ((400, [(40, 220, 400, 280)]), 300, 300, True),
    ((400, [(0, 220, 360, 280), (260, 120, 360, 380)]), 200, 0, False),
]

# The forms of each sign from the smallest on, with their size along the axis, and its pieces.
ACROSS: dict[str, tuple[list[tuple[Shape, int]], list[Piece]]] = {
    "√": ([(root(1000, 500), 1000), (root(1500, 600), 1500), (root(2100, 660), 2100)], ROOT_PIECES),
    "⟨": ([(bracket(h, w, True), h) for h, w in ((900, 400), (1500, 500))], bracket_pieces(True)),
    "⟩": ([(bracket(h, w, False), h) for h, w in ((900, 400), (1500, 500))], bracket_pieces(False)),
    "∑": ([(total(900, 800), 900), (total(1400, 1200), 1400)], []),
    "∫": ([(slanted(900, 500), 900), (slanted(1600, 700), 1600)], []),
}
ALONG: dict[str, tuple[list[tuple[Shape, int]], list[Piece]]] = {
    "⏞": ([(brace(600), 600), (brace(1200), 1200)], BRACE_PIECES),
    "→": ([(arrow(900), 900), (arrow(1500), 1500)], ARROW_PIECES),
}
# How far the top of a sign leans over its advance.
LEANS = {"∫": [150, 300]}


def form_name(char: str, form: int) -> str:
    name = f"uni{ord(char):04X}"
    return name if form == 0 else f"{name}.s{form}"


def piece_name(char: str, piece: int) -> str:
    return f"uni{ord(char):04X}.p{piece}"


def glyphs() -> dict[str, Shape]:
    """All glyphs of the signs by name."""
    shapes: dict[str, Shape] = {}
    for char, (forms, pieces) in {**ACROSS, **ALONG}.items():
        shapes |= {form_name(char, index): shape for index, (shape, _) in enumerate(forms)}
        shapes |= {piece_name(char, index): piece[0] for index, piece in enumerate(pieces)}
    return shapes


def outline(boxes: list[Box]) -> object:
    pen = TTGlyphPen(None)
    for left, low, right, high in boxes:
        pen.moveTo((left, low))
        for corner in ((left, high), (right, high), (right, low)):
            pen.lineTo(corner)
        pen.closePath()
    return pen.glyph()


def value_record(value: int) -> object:
    record = otTables.MathValueRecord()
    record.Value = value
    record.DeviceTable = None
    return record


def coverage(names: list[str]) -> object:
    covered = otTables.Coverage()
    covered.glyphs = names
    return covered


def construction(char: str, forms: list[tuple[Shape, int]], pieces: list[Piece], up: bool) -> object:
    made = otTables.MathGlyphConstruction()
    made.MathGlyphVariantRecord = []
    for index, (_, size) in enumerate(forms):
        record = otTables.MathGlyphVariantRecord()
        record.VariantGlyph = form_name(char, index)
        record.AdvanceMeasurement = size
        made.MathGlyphVariantRecord.append(record)
    made.VariantCount = len(forms)
    made.GlyphAssembly = assembly(char, pieces, up) if pieces else None
    return made


def assembly(char: str, pieces: list[Piece], up: bool) -> object:
    made = otTables.GlyphAssembly()
    made.ItalicsCorrection = value_record(0)
    made.PartRecords = []
    for index, ((advance, boxes), start, end, repeats) in enumerate(pieces):
        record = otTables.GlyphPartRecord()
        record.glyph = piece_name(char, index)
        record.StartConnectorLength = start
        record.EndConnectorLength = end
        record.FullAdvance = max(box[3] for box in boxes) if up else advance
        record.PartFlags = 1 if repeats else 0
        made.PartRecords.append(record)
    made.PartCount = len(pieces)
    return made


def variants() -> object:
    """The MathVariants table of the signs."""
    made = otTables.MathVariants()
    made.MinConnectorOverlap = LEAST_OVERLAP
    across = [construction(char, *sign, up=True) for char, sign in ACROSS.items()]
    along = [construction(char, *sign, up=False) for char, sign in ALONG.items()]
    made.VertGlyphCoverage = coverage([form_name(char, 0) for char in ACROSS])
    made.HorizGlyphCoverage = coverage([form_name(char, 0) for char in ALONG])
    made.VertGlyphCount, made.HorizGlyphCount = len(across), len(along)
    made.VertGlyphConstruction, made.HorizGlyphConstruction = across, along
    return made


def leans() -> object:
    """The italic corrections of the signs."""
    values = {form_name(c, i): lean for c, forms in LEANS.items() for i, lean in enumerate(forms)}
    made = otTables.MathItalicsCorrectionInfo()
    made.Coverage = coverage(list(values))
    made.ItalicsCorrection = [value_record(lean) for lean in values.values()]
    made.ItalicsCorrectionCount = len(values)
    return made
