#!/usr/bin/env python3
"""Compare matched PNG crops. Stdlib only. Sentinel is rgb(180, 35, 24)."""

import json
import struct
import sys
import zlib

SENTINEL = (180, 35, 24)
ORIGINAL = (244, 244, 246)


def read_png(path):
    data = open(path, "rb").read()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise SystemExit(f"{path} is not a png")
    pos = 8
    width = height = color_type = None
    idat = []
    while pos + 8 <= len(data):
        length = struct.unpack(">I", data[pos : pos + 4])[0]
        kind = data[pos + 4 : pos + 8]
        chunk = data[pos + 8 : pos + 8 + length]
        pos += 12 + length
        if kind == b"IHDR":
            width, height, bit_depth, color_type = struct.unpack(">IIBB", chunk[:10])
            if bit_depth != 8 or color_type not in (2, 6):
                raise SystemExit(f"{path} is not 8-bit RGB or RGBA ({bit_depth}, {color_type})")
        elif kind == b"IDAT":
            idat.append(chunk)
        elif kind == b"IEND":
            break
    channels = 4 if color_type == 6 else 3
    raw = zlib.decompress(b"".join(idat))
    stride = width * channels
    rows = []
    index = 0
    previous = bytearray(stride)

    def paeth(a, b, c):
        estimate = a + b - c
        da, db, dc = abs(estimate - a), abs(estimate - b), abs(estimate - c)
        if da <= db and da <= dc:
            return a
        if db <= dc:
            return b
        return c

    for _y in range(height):
        filter_type = raw[index]
        index += 1
        row = bytearray(raw[index : index + stride])
        index += stride
        for x in range(stride):
            left = row[x - channels] if x >= channels else 0
            up = previous[x]
            up_left = previous[x - channels] if x >= channels else 0
            if filter_type == 0:
                value = row[x]
            elif filter_type == 1:
                value = row[x] + left
            elif filter_type == 2:
                value = row[x] + up
            elif filter_type == 3:
                value = row[x] + ((left + up) // 2)
            elif filter_type == 4:
                value = row[x] + paeth(left, up, up_left)
            else:
                raise SystemExit(f"unsupported png filter {filter_type}")
            row[x] = value & 255
        previous = row
        rows.append((bytes(row), channels))
    return width, height, rows


def pixels(rows):
    out = []
    for row, channels in rows:
        step = channels
        for index in range(0, len(row), step):
            out.append((row[index], row[index + 1], row[index + 2]))
    return out


def dist(a, b):
    return max(abs(a[0] - b[0]), abs(a[1] - b[1]), abs(a[2] - b[2]))


def mean(samples):
    count = len(samples) or 1
    return [round(sum(pixel[channel] for pixel in samples) / count, 3) for channel in range(3)]


def summarize(before_path, after_path):
    bw, bh, brows = read_png(before_path)
    aw, ah, arows = read_png(after_path)
    if (bw, bh) != (aw, ah):
        raise SystemExit(f"crop size {bw}x{bh} != {aw}x{ah}")
    before = pixels(brows)
    after = pixels(arows)
    changed = 0
    exact = 0
    near = 0
    redder = 0
    deltas = [0, 0, 0]
    for left, right in zip(before, after):
        delta = [abs(right[channel] - left[channel]) for channel in range(3)]
        if max(delta) > 8:
            changed += 1
        for channel in range(3):
            deltas[channel] += delta[channel]
        if right == SENTINEL:
            exact += 1
        if dist(right, SENTINEL) <= 48 and right[0] > right[1] + 30 and right[0] > right[2] + 30:
            near += 1
        if right[0] > left[0] + 20 and right[1] < left[1] - 20 and right[2] < left[2] - 20:
            redder += 1
    count = len(before) or 1
    return {
        "width": bw,
        "height": bh,
        "pixels": len(before),
        "beforeMean": mean(before),
        "afterMean": mean(after),
        "meanAbsDelta": [round(channel / count, 3) for channel in deltas],
        "changedGt8": changed,
        "exactSentinel": exact,
        "nearSentinel": near,
        "shiftedTowardSentinel": redder,
        "sentinel": list(SENTINEL),
        "originalForeground": list(ORIGINAL),
    }


def main():
    before, after = sys.argv[1], sys.argv[2]
    print(json.dumps(summarize(before, after)))


if __name__ == "__main__":
    main()
