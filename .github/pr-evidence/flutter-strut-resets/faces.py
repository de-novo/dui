"""Complete the test fonts' missing PostScript names for Core Text.

Use exactly the same files for Flutter and GPUI. Do not change advances,
outlines, ascents, descents, or any other metrics in the visible faces.
"""
from pathlib import Path
import sys
from fontTools.ttLib import TTFont

source = Path('adapters/render-gpui/fixtures/page-fonts/fonts')
out = Path(sys.argv[1])
out.mkdir(exist_ok=True, parents=True)
for face in ('Regular', 'Italic'):
    file = f'DuiTestSans-{face}.ttf'
    original = TTFont(source / file, recalcTimestamp=False)
    font = TTFont(source / file, recalcTimestamp=False)
    for platform in [(1, 0, 0), (3, 1, 0x409)]:
        font['name'].setName(f'DuiTestSans-{face}', 6, *platform)
        font['name'].setName(f'Dui Test Sans {face}', 4, *platform)
        font['name'].setName(f'DuiTestSans-{face}', 3, *platform)
    font.save(out / file)
    actual = TTFont(out / file)
    for table in original.reader.keys():
        if table not in ('name', 'head'):
            assert actual.reader[table] == original.reader[table], (file, table)
    # The font checksum in 'head' necessarily changes.
    assert actual.reader['head'][:8] == original.reader['head'][:8]
    assert actual.reader['head'][12:] == original.reader['head'][12:]
