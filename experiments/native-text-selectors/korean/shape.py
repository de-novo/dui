from pathlib import Path
import uharfbuzz as hb


def shape(text, size, kern=True):
    font = hb.Font(hb.Face(Path("Korean.ttf").read_bytes()))
    font.scale = (size * 64, size * 64)
    buf = hb.Buffer()
    buf.add_str(text)
    buf.guess_segment_properties()
    hb.shape(font, buf, {"kern": kern})
    return [
        (i.codepoint, p.x_advance / 64, p.x_offset / 64, p.y_offset / 64)
        for i, p in zip(buf.glyph_infos, buf.glyph_positions)
    ]
