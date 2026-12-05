"""Small PNG reader used by the macOS renderer assertions.

The checker intentionally uses only the Python standard library. Captures produced by
screencapture on the current macOS versions are 8-bit RGBA PNG files; the reader also
handles truecolor RGB because sips may normalize to that form.
"""

import struct
import zlib
from dataclasses import dataclass


@dataclass
class PngImage:
    width: int
    height: int
    pixels: bytes
    channels: int = 4
    decoded_height: int | None = None

    def pixel(self, x: int, y: int) -> tuple[int, int, int, int]:
        available = self.decoded_height if self.decoded_height is not None else self.height
        if x < 0 or y < 0 or x >= self.width or y >= available:
            raise ValueError(f"pixel outside decoded image: {x},{y} in {self.width}x{available}")
        index = (y * self.width + x) * self.channels
        if self.channels == 4:
            return tuple(self.pixels[index : index + 4])
        if self.channels == 3:
            return tuple(self.pixels[index : index + 3]) + (255,)
        raise ValueError(f"unsupported channel count {self.channels}")


def _paeth(a: int, b: int, c: int) -> int:
    p = a + b - c
    pa = abs(p - a)
    pb = abs(p - b)
    pc = abs(p - c)
    if pa <= pb and pa <= pc:
        return a
    if pb <= pc:
        return b
    return c


def read_png(path: str, max_y: int | None = None) -> PngImage:
    data = open(path, "rb").read()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"not a PNG: {path}")
    pos = 8
    idat = []
    width = height = bit_depth = color_type = interlace = None
    while pos < len(data):
        length = int.from_bytes(data[pos : pos + 4], "big")
        kind = data[pos + 4 : pos + 8]
        body = data[pos + 8 : pos + 8 + length]
        pos += 12 + length
        if kind == b"IHDR":
            width, height, bit_depth, color_type, _compression, _filter, interlace = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            idat.append(body)
        elif kind == b"IEND":
            break
    if bit_depth != 8 or color_type not in (2, 6) or interlace != 0:
        raise ValueError(f"unsupported PNG encoding bitDepth={bit_depth} colorType={color_type} interlace={interlace}")
    channels = 4 if color_type == 6 else 3
    stride = width * channels
    compressed = zlib.decompress(b"".join(idat))
    expected = (stride + 1) * height
    if len(compressed) != expected:
        raise ValueError(f"unexpected PNG raster length {len(compressed)}, expected {expected}")
    rows_to_decode = height if max_y is None else min(height, max_y + 1)
    out = bytearray(rows_to_decode * stride)
    previous = bytearray(stride)
    offset = 0
    for y in range(rows_to_decode):
        filter_kind = compressed[offset]
        offset += 1
        row = bytearray(compressed[offset : offset + stride])
        offset += stride
        for x in range(stride):
            left = row[x - channels] if x >= channels else 0
            up = previous[x]
            up_left = previous[x - channels] if x >= channels else 0
            if filter_kind == 0:
                pass
            elif filter_kind == 1:
                row[x] = (row[x] + left) & 0xFF
            elif filter_kind == 2:
                row[x] = (row[x] + up) & 0xFF
            elif filter_kind == 3:
                row[x] = (row[x] + ((left + up) // 2)) & 0xFF
            elif filter_kind == 4:
                row[x] = (row[x] + _paeth(left, up, up_left)) & 0xFF
            else:
                raise ValueError(f"unsupported PNG filter {filter_kind}")
        out[y * stride : (y + 1) * stride] = row
        previous = row
    return PngImage(width=width, height=height, pixels=bytes(out), channels=channels, decoded_height=rows_to_decode)


def close_rgb(actual: tuple[int, int, int, int], expected: tuple[int, int, int], tolerance: int = 2) -> bool:
    return all(abs(actual[index] - expected[index]) <= tolerance for index in range(3))


class BmpImage:
    """32-bit BMP image produced by sips (BGRA memory order)."""

    def __init__(self, path: str):
        import struct

        self.data = open(path, "rb").read()
        if self.data[:2] != b"BM":
            raise ValueError(f"not a BMP: {path}")
        self.offset = struct.unpack("<I", self.data[10:14])[0]
        header_size = struct.unpack("<I", self.data[14:18])[0]
        if header_size < 40:
            raise ValueError(f"unsupported BMP header {header_size}")
        self.width = struct.unpack("<i", self.data[18:22])[0]
        signed_height = struct.unpack("<i", self.data[22:26])[0]
        self.height = abs(signed_height)
        self.top_down = signed_height < 0
        bits = struct.unpack("<H", self.data[28:30])[0]
        compression = struct.unpack("<I", self.data[30:34])[0]
        if bits != 32 or compression not in (0, 3):
            raise ValueError(f"unsupported BMP encoding bits={bits} compression={compression}")

    def pixel(self, x: int, y: int) -> tuple[int, int, int, int]:
        if x < 0 or y < 0 or x >= self.width or y >= self.height:
            raise ValueError(f"pixel outside image: {x},{y} in {self.width}x{self.height}")
        row = y if self.top_down else self.height - 1 - y
        index = self.offset + (row * self.width + x) * 4
        blue, green, red, alpha = self.data[index : index + 4]
        return (red, green, blue, alpha)


def read_bmp(path: str) -> BmpImage:
    return BmpImage(path)


def parse_hex_color(value: str) -> tuple[int, int, int]:
    if not value.startswith("#") or len(value) not in (7, 9):
        raise ValueError(f"not a lowercase hex color: {value}")
    return (int(value[1:3], 16), int(value[3:5], 16), int(value[5:7], 16))


def color_bounds(image: PngImage, expected: tuple[int, int, int], tolerance: int = 2):
    xmin = ymin = None
    xmax = ymax = -1
    count = 0
    step = image.channels
    for y in range(image.height):
        row = y * image.width * step
        for x in range(image.width):
            index = row + x * step
            actual = image.pixels[index : index + 3]
            if all(abs(actual[channel] - expected[channel]) <= tolerance for channel in range(3)):
                count += 1
                if xmin is None or x < xmin:
                    xmin = x
                if ymin is None or y < ymin:
                    ymin = y
                xmax = max(xmax, x)
                ymax = max(ymax, y)
    if count == 0:
        return None
    return (xmin, ymin, xmax, ymax, count)
