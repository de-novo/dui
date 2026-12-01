"""Small PNG reader for the 8-bit RGB/RGBA non-interlaced screenshots written by simctl."""
import struct
import zlib

PNG = b"\x89PNG\r\n\x1a\n"

class PngError(ValueError):
    pass


def read_png(path):
    data = open(path, "rb").read()
    if not data.startswith(PNG):
        raise PngError(f"{path}: not a PNG")
    at = len(PNG)
    width = height = depth = color_type = interlace = None
    compressed = bytearray()
    while at + 12 <= len(data):
        size, kind = struct.unpack(">I4s", data[at:at + 8])
        payload = data[at + 8:at + 8 + size]
        at += 12 + size
        if kind == b"IHDR":
            width, height, depth, color_type, compression, png_filter, interlace = struct.unpack(">IIBBBBB", payload)
            if compression != 0 or png_filter != 0:
                raise PngError(f"{path}: unsupported PNG compression or filter method")
        elif kind == b"IDAT":
            compressed.extend(payload)
        elif kind == b"IEND":
            break
    if width is None or depth != 8 or color_type not in (2, 6) or interlace != 0:
        raise PngError(f"{path}: unsupported PNG format depth={depth} color={color_type} interlace={interlace}")
    channels = 4 if color_type == 6 else 3
    stride = width * channels
    raw = zlib.decompress(bytes(compressed))
    rows = []
    previous = bytearray(stride)
    pos = 0
    for _y in range(height):
        if pos >= len(raw):
            raise PngError(f"{path}: truncated pixel data")
        method = raw[pos]
        pos += 1
        row = bytearray(raw[pos:pos + stride])
        pos += stride
        if len(row) != stride:
            raise PngError(f"{path}: truncated row")
        if method == 1:  # Sub
            for i in range(channels, stride):
                row[i] = (row[i] + row[i - channels]) & 0xff
        elif method == 2:  # Up
            for i in range(stride):
                row[i] = (row[i] + previous[i]) & 0xff
        elif method == 3:  # Average
            for i in range(stride):
                left = row[i - channels] if i >= channels else 0
                row[i] = (row[i] + ((left + previous[i]) >> 1)) & 0xff
        elif method == 4:  # Paeth
            for i in range(stride):
                a = row[i - channels] if i >= channels else 0
                b = previous[i]
                c = previous[i - channels] if i >= channels else 0
                p = a + b - c
                pa = abs(p - a)
                pb = abs(p - b)
                pc = abs(p - c)
                predictor = a if pa <= pb and pa <= pc else b if pb <= pc else c
                row[i] = (row[i] + predictor) & 0xff
        elif method != 0:
            raise PngError(f"{path}: unsupported row filter {method}")
        rows.append(bytes(row))
        previous = row
    return width, height, channels, rows


def pixel(rows, channels, x, y):
    row = rows[y]
    at = x * channels
    return tuple(row[at:at + 3])
