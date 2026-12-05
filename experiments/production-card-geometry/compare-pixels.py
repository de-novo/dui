#!/usr/bin/env python3
"""Count exact, >2, and >20 channel differences between two PNGs.

No third-party decoder. Both images must be 8-bit RGB or RGBA and the same size.
"""
import struct
import sys
import zlib
from pathlib import Path


def decode(path: Path):
    data = path.read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise SystemExit(f"not a png: {path}")
    pos = 8
    width = height = color = None
    idat = bytearray()
    while pos < len(data):
        length, kind = struct.unpack(">I4s", data[pos : pos + 8])
        chunk = data[pos + 8 : pos + 8 + length]
        pos += 12 + length
        if kind == b"IHDR":
            width, height, bit, color, comp, filt, inter = struct.unpack(">IIBBBBB", chunk)
            if bit != 8 or color not in (2, 6) or comp or filt or inter:
                raise SystemExit(f"unsupported png {path}: bit={bit} color={color} inter={inter}")
        elif kind == b"IDAT":
            idat.extend(chunk)
        elif kind == b"IEND":
            break
    channels = 4 if color == 6 else 3
    raw = zlib.decompress(bytes(idat))
    stride = width * channels
    rows = []
    i = 0
    prev = bytearray(stride)
    for _ in range(height):
        filt = raw[i]
        i += 1
        row = bytearray(raw[i : i + stride])
        i += stride
        if filt == 0:
            pass
        elif filt == 1:
            for x in range(stride):
                left = row[x - channels] if x >= channels else 0
                row[x] = (row[x] + left) & 255
        elif filt == 2:
            for x in range(stride):
                row[x] = (row[x] + prev[x]) & 255
        elif filt == 3:
            for x in range(stride):
                left = row[x - channels] if x >= channels else 0
                row[x] = (row[x] + ((left + prev[x]) // 2)) & 255
        elif filt == 4:
            for x in range(stride):
                left = row[x - channels] if x >= channels else 0
                up = prev[x]
                ul = prev[x - channels] if x >= channels else 0
                p = left + up - ul
                pa, pb, pc = abs(p - left), abs(p - up), abs(p - ul)
                pred = left if pa <= pb and pa <= pc else up if pb <= pc else ul
                row[x] = (row[x] + pred) & 255
        else:
            raise SystemExit(f"bad filter {filt} in {path}")
        rows.append(bytes(row))
        prev = row
    return width, height, channels, rows


def compare(a: Path, b: Path):
    aw, ah, ac, ar = decode(a)
    bw, bh, bc, br = decode(b)
    if (aw, ah) != (bw, bh):
        return {"a": [aw, ah], "b": [bw, bh], "error": "size mismatch"}
    channels = min(ac, bc)
    pixels = aw * ah
    exact = over2 = over20 = 0
    for y in range(ah):
        ra, rb = ar[y], br[y]
        for x in range(aw):
            ia, ib = x * ac, x * bc
            delta = max(abs(ra[ia + c] - rb[ib + c]) for c in range(channels))
            if delta == 0:
                exact += 1
            if delta > 2:
                over2 += 1
            if delta > 20:
                over20 += 1
    return {
        "width": aw,
        "height": ah,
        "pixels": pixels,
        "exact": exact,
        "gt2": over2,
        "gt20": over20,
        "gt2Rate": over2 / pixels,
    }


def main():
    left, right = Path(sys.argv[1]), Path(sys.argv[2])
    result = compare(left, right)
    result["left"] = str(left)
    result["right"] = str(right)
    print(result)


if __name__ == "__main__":
    main()
