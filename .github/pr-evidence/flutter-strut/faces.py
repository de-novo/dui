"""Give the repository's test faces different line metrics, keeping their outlines."""
from pathlib import Path
from fontTools.ttLib import TTFont
import sys

root = Path('adapters/render-gpui/fixtures/page-fonts/fonts')
out = Path(sys.argv[1])
family = 'Dui Strut' if '--space' in sys.argv else 'DuiStrut'
out.mkdir(exist_ok=True, parents=True)
for face, above, below in [('Regular', 823, 207), ('Bold', 1007, 243), ('Italic', 837, 413)]:
    font = TTFont(root / f'DuiTestSans-{face}.ttf', recalcTimestamp=False)
    for line in font['name'].names:
        if line.nameID in (1, 3, 4, 6, 16):
            name = line.toUnicode().replace('Dui Test Sans',family).replace('DuiTestSans','DuiStrut')
            line.string = name.encode(line.getEncoding())
    for ids in [(1,0,0), (3,1,0x409)]:
        full = family + ' ' + face
        postscript = 'DuiStrut-' + face
        for key, value in [(3, postscript), (4, full), (5,'Version 1.00'), (6,postscript)]:
            font['name'].setName(value, key, *ids)
    h, os = font['hhea'], font['OS/2']
    h.ascent = os.sTypoAscender = os.usWinAscent = above
    h.descent = os.sTypoDescender = -below
    os.usWinDescent = below
    font.save(out / f'DuiStrut-{face}.ttf')
