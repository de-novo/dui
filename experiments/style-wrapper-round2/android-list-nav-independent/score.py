#!/usr/bin/env python3
"""Verify frame hashes, compare baseline crops with the prior run, and write plates."""

import hashlib
import json
import struct
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent
EVIDENCE = ROOT / "evidence"
PRIOR = ROOT.parent / "android-list-navigation" / "evidence"
FRAMES = EVIDENCE / "frames"


def read_png(path):
    data = Path(path).read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise SystemExit(f"not a png: {path}")
    pos = 8
    width = height = color = None
    idat = b""
    while pos < len(data):
        length, kind = struct.unpack(">I4s", data[pos : pos + 8])
        chunk = data[pos + 8 : pos + 8 + length]
        pos += 12 + length
        if kind == b"IHDR":
            width, height, bit, color, comp, filt, inter = struct.unpack(">IIBBBBB", chunk)
            if bit != 8 or inter != 0 or color not in (2, 6):
                raise SystemExit(f"unsupported png {path}")
        elif kind == b"IDAT":
            idat += chunk
        elif kind == b"IEND":
            break
    raw = zlib.decompress(idat)
    bpp = 4 if color == 6 else 3
    stride = width * bpp
    rows = []
    index = 0
    prev = bytearray(stride)
    for _y in range(height):
        filt = raw[index]
        index += 1
        row = bytearray(raw[index : index + stride])
        index += stride

        def left(x, row=row, bpp=bpp):
            return row[x - bpp] if x >= bpp else 0

        def up(x, prev=prev):
            return prev[x]

        def ul(x, prev=prev, bpp=bpp):
            return prev[x - bpp] if x >= bpp else 0

        if filt == 1:
            for x in range(stride):
                row[x] = (row[x] + left(x)) & 255
        elif filt == 2:
            for x in range(stride):
                row[x] = (row[x] + up(x)) & 255
        elif filt == 3:
            for x in range(stride):
                row[x] = (row[x] + ((left(x) + up(x)) // 2)) & 255
        elif filt == 4:
            for x in range(stride):
                a, b, c = left(x), up(x), ul(x)
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pred = a if pa <= pb and pa <= pc else b if pb <= pc else c
                row[x] = (row[x] + pred) & 255
        elif filt != 0:
            raise SystemExit(f"filter {filt} in {path}")
        prev = bytearray(row)
        rows.append(bytes(row))
    return {"width": width, "height": height, "bpp": bpp, "rows": rows}


def pixel(image, x, y):
    i = x * image["bpp"]
    row = image["rows"][y]
    return row[i], row[i + 1], row[i + 2]


def write_png(path, width, height, rows):
    raw = b""
    for row in rows:
        raw += b"\x00" + bytes(row)
    def chunk(kind, payload):
        return struct.pack(">I", len(payload)) + kind + payload + struct.pack(">I", zlib.crc32(kind + payload) & 0xFFFFFFFF)
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_bytes(png)


def rgba(image):
    rows = []
    for row in image["rows"]:
        if image["bpp"] == 4:
            rows.append(bytearray(row))
        else:
            out = bytearray()
            for i in range(0, len(row), 3):
                out.extend(row[i : i + 3])
                out.append(255)
            rows.append(out)
    return {"width": image["width"], "height": image["height"], "bpp": 4, "rows": [bytes(row) for row in rows]}


def diff(left, right):
    width = min(left["width"], right["width"])
    height = min(left["height"], right["height"])
    any_delta = over20 = max_delta = 0
    min_x, min_y, max_x, max_y = width, height, -1, -1
    for y in range(height):
        for x in range(width):
            a = pixel(left, x, y)
            b = pixel(right, x, y)
            delta = max(abs(a[i] - b[i]) for i in range(3))
            if delta:
                any_delta += 1
                min_x, min_y = min(min_x, x), min(min_y, y)
                max_x, max_y = max(max_x, x), max(max_y, y)
            if delta > 20:
                over20 += 1
            max_delta = max(max_delta, delta)
    box = [min_x, min_y, max_x, max_y] if any_delta else None
    return {"pixels": width * height, "deltaOver0": any_delta, "deltaOver20": over20, "maxDelta": max_delta, "box": box}


def scale(image, factor):
    image = rgba(image)
    width, height = image["width"] * factor, image["height"] * factor
    rows = []
    for y in range(height):
        src = image["rows"][y // factor]
        row = bytearray()
        for x in range(width):
            i = (x // factor) * 4
            row.extend(src[i : i + 4])
        rows.append(bytes(row))
    return {"width": width, "height": height, "bpp": 4, "rows": rows}


def blank(width, height, color=(255, 255, 255, 255)):
    pixel_bytes = bytes(color)
    return {"width": width, "height": height, "bpp": 4, "rows": [pixel_bytes * width for _ in range(height)]}


def paste(canvas, image, left, top):
    image = rgba(image)
    for y in range(image["height"]):
        if top + y >= canvas["height"]:
            break
        row = bytearray(canvas["rows"][top + y])
        src = image["rows"][y]
        start = left * 4
        row[start : start + len(src)] = src
        canvas["rows"][top + y] = bytes(row)


def strip(paths, factor, gap=8):
    images = [scale(read_png(path), factor) for path in paths]
    height = max(image["height"] for image in images)
    width = sum(image["width"] for image in images) + gap * (len(images) - 1)
    canvas = blank(width, height)
    x = 0
    for image in images:
        paste(canvas, image, x, 0)
        x += image["width"] + gap
    return canvas


def wrong_arm(compose, view, path):
    compose, view = rgba(read_png(compose)), rgba(read_png(view))
    width, height = compose["width"], compose["height"]
    rows = []
    for y in range(height):
        row = bytearray(compose["rows"][y])
        for x in range(width):
            a = pixel(compose, x, y)
            b = pixel(view, x, y)
            if max(abs(a[i] - b[i]) for i in range(3)) > 20:
                i = x * 4
                row[i : i + 4] = bytes((255, 0, 0, 255))
        rows.append(bytes(row))
    write_png(path, width, height, rows)


def sha256(path):
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for block in iter(lambda: handle.read(1 << 16), b""):
            digest.update(block)
    return digest.hexdigest()


def main():
    results = json.loads((EVIDENCE / "results.json").read_text())
    mismatches = []
    files = 0
    for section in ("list", "navigation"):
        for viewport in results[section]["viewports"]:
            for arm_name, arm in viewport.items():
                if not isinstance(arm, dict) or "compose" not in arm:
                    continue
                for engine in ("compose", "view"):
                    phases = arm[engine].get("phases", {})
                    for phase in phases.values():
                        for part in ("whole", "crop"):
                            node = phase.get(part)
                            if not isinstance(node, dict) or "sha256" not in node:
                                continue
                            path = EVIDENCE / node["file"]
                            files += 1
                            if not path.exists() or sha256(path) != node["sha256"]:
                                mismatches.append(node["file"])
    prior = {}
    pairs = []
    for width in (390, 1440):
        for phase, prior_phase in (
            ("before", "before"),
            ("repeat", "repeat"),
            ("scrolled", "scrolled"),
            ("inserted", "inserted"),
            ("insertedScrolled", "insertedScrolled"),
        ):
            for engine in ("compose", "view"):
                pairs.append((
                    f"list-{engine}-{width}-{phase}",
                    FRAMES / f"list-baseline-{engine}-{width}-{phase}-crop.png",
                    PRIOR / f"list-{engine}-{width}-{prior_phase}.png",
                ))
        for phase, prior_phase in (("initial", "initial"), ("push", "navigated"), ("pop", "popped"), ("repeat", "repeat")):
            for engine in ("compose", "view"):
                pairs.append((
                    f"nav-{engine}-{width}-{phase}",
                    FRAMES / f"nav-baseline-{engine}-{width}-{phase}-crop.png",
                    PRIOR / f"nav-{engine}-{width}-{prior_phase}.png",
                ))
        for engine in ("compose", "view"):
            pairs.append((
                f"nav-{engine}-{width}-other",
                FRAMES / f"nav-paint-probe-{engine}-{width}-push-crop.png",
                PRIOR / f"nav-{engine}-{width}-alternate.png",
            ))
    for name, left, right in pairs:
        if left.exists() and right.exists():
            prior[name] = diff(read_png(left), read_png(right))
        else:
            prior[name] = {"missing": True, "left": left.exists(), "right": right.exists()}

    plates = {}
    for width in (390, 1440):
        list_paths = []
        for mutation in ("baseline", "plan-keys"):
            for phase in ("before", "scrolled", "inserted"):
                for engine in ("compose", "view"):
                    list_paths.append(FRAMES / f"list-{mutation}-{engine}-{width}-{phase}-crop.png")
        nav_paths = []
        for mutation, phase in (
            ("baseline", "initial"),
            ("baseline", "push"),
            ("baseline", "pop"),
            ("plan-destination", "push"),
            ("paint-probe", "push"),
        ):
            for engine in ("compose", "view"):
                nav_paths.append(FRAMES / f"nav-{mutation}-{engine}-{width}-{phase}-crop.png")
        if all(path.exists() for path in list_paths):
            plate = EVIDENCE / f"plate-list-{width}.png"
            image = strip(list_paths, 4)
            write_png(plate, image["width"], image["height"], image["rows"])
            plates[plate.name] = {"width": image["width"], "height": image["height"], "sha256": sha256(plate)}
        if all(path.exists() for path in nav_paths):
            plate = EVIDENCE / f"plate-nav-{width}.png"
            image = strip(nav_paths, 2)
            write_png(plate, image["width"], image["height"], image["rows"])
            plates[plate.name] = {"width": image["width"], "height": image["height"], "sha256": sha256(plate)}
        marker_paths = [
            FRAMES / f"nav-baseline-compose-{width}-initial-crop.png",
            FRAMES / f"nav-baseline-view-{width}-initial-crop.png",
            FRAMES / f"nav-baseline-compose-{width}-push-crop.png",
            FRAMES / f"nav-baseline-view-{width}-push-crop.png",
            FRAMES / f"nav-paint-probe-compose-{width}-push-crop.png",
            FRAMES / f"nav-paint-probe-view-{width}-push-crop.png",
        ]
        if all(path.exists() for path in marker_paths):
            plate = EVIDENCE / f"plate-marker-{width}.png"
            image = strip(marker_paths, 2)
            write_png(plate, image["width"], image["height"], image["rows"])
            plates[plate.name] = {"width": image["width"], "height": image["height"], "sha256": sha256(plate)}

    wrong = EVIDENCE / "wrong-arm"
    wrong.mkdir(exist_ok=True)
    wrong_files = []
    for width in (390, 1440):
        for name, compose, view in (
            ("list-baseline-before", f"list-baseline-compose-{width}-before", f"list-baseline-view-{width}-before"),
            ("list-plan-keys-before", f"list-plan-keys-compose-{width}-before", f"list-plan-keys-view-{width}-before"),
            ("nav-baseline-push", f"nav-baseline-compose-{width}-push", f"nav-baseline-view-{width}-push"),
            ("nav-plan-destination-push", f"nav-plan-destination-compose-{width}-push", f"nav-plan-destination-view-{width}-push"),
        ):
            for suffix in ("", "-crop"):
                left = FRAMES / f"{compose}{suffix}.png"
                right = FRAMES / f"{view}{suffix}.png"
                if left.exists() and right.exists():
                    dest = wrong / f"{name}-{width}{suffix or '-whole'}.png"
                    wrong_arm(left, right, dest)
                    wrong_files.append(str(dest.relative_to(EVIDENCE)))

    host = (EVIDENCE / "host.txt").read_text() if (EVIDENCE / "host.txt").exists() else ""
    checks = []
    for section in ("list", "navigation"):
        for viewport in results[section]["viewports"]:
            checks.append({"section": section, "width": viewport.get("width"), "checks": viewport.get("checks")})
    stats = {
        "status": results.get("status"),
        "coverage": results.get("pins", {}).get("coverage"),
        "nativeEquivalent": results.get("nativeEquivalent"),
        "lock": results.get("lock"),
        "syntheticOracle": results.get("syntheticOracle"),
        "classpath": results.get("classpath"),
        "checks": checks,
        "marker": results.get("marker"),
        "frameFiles": files,
        "shaMismatches": mismatches,
        "priorCrop": prior,
        "plates": plates,
        "wrongArm": wrong_files,
        "host": host,
    }
    (EVIDENCE / "stats.json").write_text(json.dumps(stats, indent=2) + "\n")
    print(f"status={results.get('status')} frames={files} shaMismatches={len(mismatches)} plates={len(plates)}")
    if mismatches:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
