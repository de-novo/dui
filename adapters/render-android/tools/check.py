#!/usr/bin/env python3
"""Android official-renderer proof harness for the dui 0.4 render column.

The structural phase is lightweight and validates the derived cell list, the column file and
fixture freshness. The proof phase intentionally refuses to start a large Android build or an
emulator when the boot volume has less than 20 GiB free.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
import time
import zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from cells import column_cell_errors, derive_cells, repo_root
from generate_fixtures import build as build_fixtures

MIN_FREE_BYTES = 20 * 1024**3
CHECK_COMMAND = "python3 adapters/render-android/tools/check.py"


def run(command: list[str], *, cwd: Path, env: dict[str, str] | None = None, capture: bool = True) -> subprocess.CompletedProcess:
    return subprocess.run(
        command,
        cwd=cwd,
        env=env,
        text=False,
        stdout=subprocess.PIPE if capture else None,
        stderr=subprocess.PIPE if capture else None,
        check=False,
    )


def validate_column_shape(column: dict) -> list[str]:
    """Validate the fixed rules/render/schema.json contract without external Python packages."""
    errors: list[str] = []
    root_keys = {"schemaVersion", "platform", "renderer", "sourceModelCommit", "cells"}
    unknown_root = set(column) - root_keys
    if unknown_root:
        errors.append(f"column has unknown root fields {sorted(unknown_root)}")
    for key in root_keys:
        if key not in column:
            errors.append(f"column missing required field {key}")
    if column.get("schemaVersion") != 1:
        errors.append("schemaVersion must be 1")
    platform = column.get("platform")
    if not isinstance(platform, str) or not platform or not platform[0].islower() or not all(c.islower() or c.isdigit() or c == "-" for c in platform):
        errors.append("platform must match ^[a-z][a-z0-9-]*$")
    elif platform != "android":
        errors.append("platform must be android")
    renderer = column.get("renderer")
    if not isinstance(renderer, dict):
        errors.append("renderer must be an object")
    else:
        if set(renderer) - {"name", "version", "environment"}:
            errors.append("renderer has unknown fields")
        for key in ("name", "version", "environment"):
            if not isinstance(renderer.get(key), str) or not renderer.get(key):
                errors.append(f"renderer.{key} must be a non-empty string")
    commit = column.get("sourceModelCommit", "")
    if not isinstance(commit, str) or len(commit) != 40 or any(c not in "0123456789abcdef" for c in commit):
        errors.append("sourceModelCommit must be a lowercase 40-character commit")
    cells = column.get("cells")
    if not isinstance(cells, list):
        return errors + ["cells must be an array"]
    allowed = {"cell", "status", "reason", "mapping", "fixture", "check"}
    reasons = {"not-implemented", "partial", "platform-lacks", "no-official-renderer-proof", "assertion-failed"}
    for index, item in enumerate(cells):
        if not isinstance(item, dict):
            errors.append(f"cells/{index} is not an object")
            continue
        unknown = set(item) - allowed
        if unknown:
            errors.append(f"cells/{index} has unknown fields {sorted(unknown)}")
        if not isinstance(item.get("cell"), str) or not item.get("cell"):
            errors.append(f"cells/{index} missing non-empty cell")
        for key in ("mapping", "fixture", "check"):
            if key in item and not isinstance(item[key], str):
                errors.append(f"cells/{index}.{key} must be a string")
        if item.get("status") not in ("supported", "unsupported"):
            errors.append(f"cells/{index} has invalid status")
            continue
        if item["status"] == "supported":
            for key in ("mapping", "fixture", "check"):
                if key not in item:
                    errors.append(f"cells/{index} supported without {key}")
            if "reason" in item:
                errors.append(f"cells/{index} supported with reason")
        else:
            if item.get("reason") not in reasons:
                errors.append(f"cells/{index} unsupported without a valid reason")
    return errors


def structural_check(root: Path) -> list[str]:
    errors: list[str] = []
    cells = derive_cells(root)
    if len(cells) != 1453:
        errors.append(f"expected 1453 derived cells for this schema revision, got {len(cells)}")
    column_path = root / "rules/render/android.json"
    if not column_path.exists():
        errors.append("missing rules/render/android.json")
    else:
        try:
            column = json.loads(column_path.read_text())
        except json.JSONDecodeError as error:
            errors.append(f"column JSON is invalid: {error}")
        else:
            errors.extend(validate_column_shape(column))
            errors.extend(column_cell_errors(column, root))
    model, manifest = build_fixtures()
    fixture_path = root / "adapters/render-android/fixtures/cells.json"
    expectations_path = root / "adapters/render-android/fixtures/expectations.json"
    compact_model = json.dumps(model, separators=(",", ":"), sort_keys=False) + "\n"
    compact_manifest = json.dumps(manifest, separators=(",", ":"), sort_keys=False) + "\n"
    if not fixture_path.exists() or fixture_path.read_text() != compact_model:
        errors.append("fixtures/cells.json is stale; run generate_fixtures.py")
    if not expectations_path.exists() or expectations_path.read_text() != compact_manifest:
        errors.append("fixtures/expectations.json is stale; run generate_fixtures.py")
    validator = os.environ.get("DUI_MODEL_VALIDATOR")
    default_validator = root / "adapters/render-android/tools/model-validator/target/debug/dui-render-android-model-validator"
    if validator is None and default_validator.exists():
        validator = str(default_validator)
    if validator is None:
        free = shutil.disk_usage("/").free
        if free < MIN_FREE_BYTES:
            errors.append(
                "the dui-core fixture validator is not built and / has "
                f"{free / 1024**3:.1f} GiB free; refusing a Rust build below the 20 GiB safety floor"
            )
        else:
            cargo = shutil.which("cargo")
            if cargo is None:
                errors.append("cargo is required to build the dui-core fixture validator")
            else:
                build = run(
                    [cargo, "build", "--locked", "--manifest-path", "adapters/render-android/tools/model-validator/Cargo.toml"],
                    cwd=root,
                )
                if build.returncode != 0:
                    errors.append("failed to build the dui-core fixture validator:\n" + (build.stderr or build.stdout).decode(errors="replace")[-4000:])
                elif default_validator.exists():
                    validator = str(default_validator)
    if validator and fixture_path.exists():
        result = run([validator, str(fixture_path)], cwd=root)
        if result.returncode != 0:
            errors.append("dui-core source-model validation failed:\n" + (result.stderr or result.stdout).decode(errors="replace")[:4000])
    return errors


def adb(serial: str, *args: str, binary: bool = False) -> subprocess.CompletedProcess:
    command = ["adb", "-s", serial, *args]
    return subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)


def adb_text(serial: str, *args: str) -> str:
    result = adb(serial, "shell", *args)
    return result.stdout.decode(errors="replace").strip()


def png_dimensions(data: bytes) -> tuple[int, int, int]:
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("not a PNG")
    if data[12:16] != b"IHDR":
        raise ValueError("PNG missing IHDR")
    width = int.from_bytes(data[16:20], "big")
    height = int.from_bytes(data[20:24], "big")
    color_type = data[25]
    return width, height, color_type


def parse_png(data: bytes):
    """Decode an RGBA/RGB PNG, preferring the platform ffmpeg binary for speed.

    Android screencap PNGs use predictive filters. A pure-Python fallback is retained, but the
    ffmpeg path avoids millions of interpreter-level byte operations in the full cell matrix.
    """
    width, height, color_type = png_dimensions(data)
    ffmpeg = shutil.which("ffmpeg")
    if ffmpeg:
        decoded = subprocess.run(
            [ffmpeg, "-v", "error", "-i", "pipe:0", "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1"],
            input=data,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            check=False,
        )
        stride = width * 4
        if decoded.returncode == 0 and len(decoded.stdout) == stride * height:
            view = memoryview(decoded.stdout)
            return width, height, [view[y * stride : (y + 1) * stride] for y in range(height)]

    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("not a PNG")
    offset = 8
    compressed = bytearray()
    bit_depth = None
    while offset < len(data):
        length = int.from_bytes(data[offset : offset + 4], "big")
        kind = data[offset + 4 : offset + 8]
        payload = data[offset + 8 : offset + 8 + length]
        offset += 12 + length
        if kind == b"IHDR":
            bit_depth = payload[8]
        elif kind == b"IDAT":
            compressed.extend(payload)
        elif kind == b"IEND":
            break
    if bit_depth != 8 or color_type not in (2, 6):
        raise ValueError(f"unsupported PNG format depth={bit_depth} type={color_type}")
    channels = 4 if color_type == 6 else 3
    stride = width * channels
    raw = zlib.decompress(bytes(compressed))
    rows = []
    previous = bytearray(stride)
    at = 0
    for _y in range(height):
        filter_type = raw[at]
        at += 1
        row = bytearray(raw[at : at + stride])
        at += stride
        if filter_type != 0:
            for x in range(stride):
                left = row[x - channels] if x >= channels else 0
                up = previous[x]
                upper_left = previous[x - channels] if x >= channels else 0
                if filter_type == 1:
                    row[x] = (row[x] + left) & 0xFF
                elif filter_type == 2:
                    row[x] = (row[x] + up) & 0xFF
                elif filter_type == 3:
                    row[x] = (row[x] + ((left + up) // 2)) & 0xFF
                elif filter_type == 4:
                    p = left + up - upper_left
                    pa, pb, pc = abs(p - left), abs(p - up), abs(p - upper_left)
                    predictor = left if pa <= pb and pa <= pc else up if pb <= pc else upper_left
                    row[x] = (row[x] + predictor) & 0xFF
                else:
                    raise ValueError(f"unsupported PNG filter {filter_type}")
        rows.append(row)
        previous = row
    return width, height, rows


def pixel(rows: list[bytearray], channels: int, x: int, y: int) -> tuple[int, int, int, int]:
    at = x * channels
    row = rows[y]
    return row[at], row[at + 1], row[at + 2], row[at + 3] if channels == 4 else 255


def rgb_close(actual: tuple[int, int, int, int], expected: str, tolerance: int = 2) -> bool:
    red = int(expected[1:3], 16)
    green = int(expected[3:5], 16)
    blue = int(expected[5:7], 16)
    return max(abs(actual[0] - red), abs(actual[1] - green), abs(actual[2] - blue)) <= tolerance


def contiguous_run(rows: list[bytearray], channels: int, width: int, height: int, color: str, *, horizontal: bool) -> int:
    """Measure an exact-colour run from the target's origin, using interior sample axes."""
    if horizontal:
        if height < 2:
            return 0
        y = 1
        count = 0
        while count < width and rgb_close(pixel(rows, channels, count, y), color):
            count += 1
        return count
    if width < 2:
        return 0
    x = 1
    count = 0
    while count < height and rgb_close(pixel(rows, channels, x, count), color):
        count += 1
    return count


def colour_present(rows: list[bytearray], channels: int, width: int, height: int, color: str, max_x: int, max_y: int) -> bool:
    for y in range(min(height, max_y)):
        for x in range(min(width, max_x)):
            if rgb_close(pixel(rows, channels, x, y), color):
                return True
    return False


def fixture_length_amount(unit: str, property_name: str | None = None) -> float:
    if property_name and ((property_name.startswith("border") and property_name.endswith("Width")) or property_name == "borderWidth"):
        amounts = {"px": 6.0, "dp": 6.0, "rem": 0.25, "em": 0.25, "pt": 3.0, "sp": 10.0, "percent": 5.0}
        viewport_units = {"vw", "vh", "svw", "svh", "lvw", "lvh", "dvw", "dvh", "vmin", "vmax"}
        return amounts.get(unit, 10.0 if unit in viewport_units else 6.0)
    amounts = {"percent": 50.0, "pt": 18.0, "rem": 1.0, "em": 1.0}
    viewport_units = {"vw", "vh", "svw", "svh", "lvw", "lvh", "dvw", "dvh", "vmin", "vmax"}
    return amounts.get(unit, 50.0 if unit in viewport_units else 20.0)


def resolve_fixture_length(unit: str, property_name: str, viewport_width: int, viewport_height: int, font_scale: float) -> float:
    amount = fixture_length_amount(unit, property_name)
    if unit in ("px", "dp"):
        return amount
    if unit == "sp":
        return amount * font_scale
    if unit == "pt":
        return amount * 96.0 / 72.0
    if unit in ("rem", "em"):
        return amount * 16.0
    if unit == "percent":
        return (180.0 if property_name == "height" else 320.0) * amount / 100.0
    if unit in ("vw", "svw", "lvw", "dvw"):
        return viewport_width * amount / 100.0
    if unit in ("vh", "svh", "lvh", "dvh"):
        return viewport_height * amount / 100.0
    if unit == "vmin":
        return min(viewport_width, viewport_height) * amount / 100.0
    if unit == "vmax":
        return max(viewport_width, viewport_height) * amount / 100.0
    raise ValueError(unit)


def has_semantic_probe(cell: str) -> bool:
    if cell.startswith("style.width=") or cell.startswith("style.height="):
        return True
    if (
        cell.startswith("style.justifyContent=")
        or cell.startswith("style.justifyItems=")
        or cell.startswith("style.justifySelf=")
        or cell.startswith("style.alignItems=")
        or cell.startswith("style.alignSelf=")
        or cell.startswith("style.alignContent=")
        or cell.startswith("style.columnGap=")
        or cell.startswith("style.rowGap=")
        or cell.startswith("style.gap=")
        or cell.startswith("style.wrap=")
        or cell.startswith("style.padding")
        or cell.startswith("style.margin")
    ):
        return True
    if cell.startswith("style.display=") or cell.startswith("when."):
        return True
    if cell == "node.layer" or cell.startswith("style.color="):
        return True
    if cell.startswith("style.border"):
        return True
    return cell in {
        "style.background=color", "style.background=token", "style.background=inherit",
        "style.display=none",
        "style.direction=row", "style.direction=column", "style.direction=overlay", "style.direction=token",
        "style.opacity=number", "style.opacity=token",
    }


def semantic_assertion(item: dict, capture: dict, png: bytes) -> tuple[str, str]:
    """Evaluate implemented meaning-sentence probes.

    Returns (outcome, detail), where outcome is supported, assertion-failed or not-implemented.
    These probes are intentionally independent pixel measurements of the solid fixture geometry;
    capture existence or renderer-reported layout is never accepted as evidence.
    """
    cell = item["cell"]
    width = int(capture["width"])
    height = int(capture["height"])
    font_scale = float(capture["fontScale"])
    png_width, png_height, rows = parse_png(png)
    channels = len(rows[0]) // png_width

    if cell in ("style.background=color", "style.background=token"):
        expected = "#7a3e9d" if cell.endswith("=color") else "#336699"
        actual = pixel(rows, channels, 5, 5)
        if rgb_close(actual, expected):
            return "supported", f"target centre pixel is {expected} within RGB tolerance 2"
        return "assertion-failed", f"target centre pixel {actual[:3]} is not {expected}"

    if cell == "style.background=inherit":
        actual = pixel(rows, channels, 5, 5)
        if rgb_close(actual, "#ffffff"):
            return "supported", "target inherits the white root background within RGB tolerance 2"
        return "assertion-failed", f"inherited background pixel {actual[:3]} is not #ffffff"

    if cell.startswith("style.color="):
        if cell == "style.color=color":
            expected_text = "#7a3e9d"
        elif cell == "style.color=token":
            expected_text = "#336699"
        else:
            return "not-implemented", "no semantic probe is implemented for this value"
        hits = 0
        grey_present = False
        for yy in range(0, min(80, png_height)):
            for xx in range(0, min(160, png_width)):
                sample = pixel(rows, channels, xx, yy)
                if rgb_close(sample, expected_text):
                    hits += 1
                if rgb_close(sample, "#e0e0e0"):
                    grey_present = True
        if hits >= 10 and grey_present:
            return "supported", "text pixels use the resolved foreground color while the target background remains grey"
        return "assertion-failed", f"foreground color hits={hits}, grey background present={grey_present}"

    if cell.startswith("when."):
        active = {
            "when.minWidth": width >= 300,
            "when.maxWidth": width <= 500,
            "when.interaction": True,
            "when.colorScheme": True,
            "when.expr": True,
        }.get(cell)
        if active is None:
            return "not-implemented", "no semantic probe is implemented for this condition"
        expected = "#123456" if active else "#e0e0e0"
        actual = pixel(rows, channels, 5, 5)
        state = "active" if active else "inactive"
        if rgb_close(actual, expected):
            return "supported", f"conditional background matches the {state} condition at {width}px viewport"
        return "assertion-failed", f"{state} conditional pixel {actual[:3]} is not {expected} at {width}px viewport"

    if cell == "node.layer":
        points = ((1, 1, "#33cc33"), (21, 1, "#cc3333"), (31, 1, "#204060"))
        failures = []
        for x, y, expected in points:
            actual = pixel(rows, channels, x, y)
            if not rgb_close(actual, expected):
                failures.append(f"({x},{y})={actual[:3]} expected {expected}")
        if failures:
            return "assertion-failed", "; ".join(failures)
        return "supported", "nested layer padding and paint order match within RGB tolerance 2"

    if cell == "style.display=none":
        present = any(colour_present(rows, channels, png_width, png_height, color, 330, 190) for color in ("#e0e0e0", "#2050a0", "#3c8c3c"))
        if not present:
            return "supported", "display:none target and descendants paint no pixels"
        return "assertion-failed", "display:none target or descendants remain visible"

    if cell.startswith("style.display="):
        value = cell.split("=", 1)[1]
        blue = "#2050a0"
        green = "#3c8c3c"

        def display_points(points):
            failures = []
            for x, y, expected in points:
                actual = pixel(rows, channels, x, y)
                if not rgb_close(actual, expected):
                    failures.append(f"({x},{y})={actual[:3]} expected {expected}")
            if failures:
                return "assertion-failed", "; ".join(failures)
            return "supported", "display-specific painted child order matches within RGB tolerance 2"

        return "not-implemented", "the current display fixture does not isolate display-specific layout"

    direction_expectations = {
        "style.direction=row": ((1, 1, "#2050a0"), (33, 1, "#3c8c3c"), (1, 25, "#e0e0e0")),
        "style.direction=token": ((1, 1, "#2050a0"), (33, 1, "#3c8c3c"), (1, 25, "#e0e0e0")),
        "style.direction=column": ((1, 1, "#2050a0"), (33, 1, "#e0e0e0"), (1, 25, "#3c8c3c")),
        "style.direction=overlay": ((1, 1, "#3c8c3c"), (33, 1, "#e0e0e0"), (1, 25, "#e0e0e0")),
    }
    if cell in direction_expectations:
        failures = []
        for x, y, expected in direction_expectations[cell]:
            actual = pixel(rows, channels, x, y)
            if not rgb_close(actual, expected):
                failures.append(f"({x},{y})={actual[:3]} expected {expected}")
        if not failures:
            return "supported", "child boxes have the direction-specific painted order and positions"
        return "assertion-failed", "; ".join(failures)

    if cell in ("style.opacity=number", "style.opacity=token"):
        actual = pixel(rows, channels, 5, 5)
        if rgb_close(actual, "#efefef"):
            return "supported", "half-opacity grey target is composited over the white root within RGB tolerance 2"
        return "assertion-failed", f"half-opacity composite {actual[:3]} is not #efefef"

    def check_points(points) -> tuple[str, str]:
        failures = []
        for x, y, expected in points:
            if x < 0 or y < 0 or x >= png_width or y >= png_height:
                failures.append(f"({x},{y}) outside capture")
                continue
            actual = pixel(rows, channels, x, y)
            if not rgb_close(actual, expected):
                failures.append(f"({x},{y})={actual[:3]} expected {expected}")
        if failures:
            return "assertion-failed", "; ".join(failures)
        return "supported", "child-box paint positions match the flex meaning within RGB tolerance 2"

    blue = "#2050a0"
    green = "#3c8c3c"
    grey = "#e0e0e0"
    if cell.startswith("style.justifyContent="):
        value = cell.split("=", 1)[1]
        positions = {
            "start": (0, 32),
            "center": (48, 80),
            "end": (96, 128),
            "spaceBetween": (0, 128),
            "spaceAround": (24, 104),
            "spaceEvenly": (32, 96),
        }
        if value == "token":
            value = "start"
        if value not in positions:
            return "not-implemented", "no semantic probe is implemented for this value"
        first, second = positions[value]
        return check_points(((first + 1, 1, blue), (second + 1, 1, green)))

    if cell.startswith("style.alignItems="):
        value = cell.split("=", 1)[1]
        if value == "token":
            value = "start"
        if value == "start":
            return check_points(((1, 1, blue), (33, 1, green), (1, 24, grey)))
        if value == "center":
            return check_points(((1, 29, blue), (33, 29, green), (1, 52, grey)))
        if value == "end":
            return check_points(((1, 57, blue), (33, 57, green), (1, 55, grey)))
        if value == "stretch":
            return "not-implemented", "the fixture children have explicit cross-axis sizes, so stretch is indistinguishable"
        return "not-implemented", "no semantic probe is implemented for this value"

    if cell.startswith("style.justifyItems="):
        value = cell.split("=", 1)[1]
        if value == "token":
            value = "start"
        if value == "baseline":
            return "platform-lacks", "inline-axis baseline alignment is not supported by dui-layout or Compose"
        if value == "start":
            return check_points(((1, 1, blue), (80, 1, grey), (158, 1, grey)))
        if value == "center":
            return check_points(((1, 1, grey), (80, 1, blue), (158, 1, grey)))
        if value == "end":
            return check_points(((1, 1, grey), (80, 1, grey), (144, 1, blue)))
        if value == "stretch":
            return check_points(((1, 1, blue), (80, 1, blue), (158, 1, blue), (1, 25, grey)))
        return "not-implemented", "no semantic probe is implemented for this value"

    if cell.startswith("style.justifySelf="):
        value = cell.split("=", 1)[1]
        if value == "token":
            value = "auto"
        if value == "baseline":
            return "platform-lacks", "inline-axis baseline alignment is not supported by dui-layout or Compose"
        if value == "auto":
            return check_points(((1, 1, grey), (80, 1, grey), (144, 1, blue)))
        if value == "start":
            return check_points(((1, 1, blue), (80, 1, grey), (144, 1, grey)))
        if value == "center":
            return check_points(((1, 1, grey), (80, 1, blue), (144, 1, grey)))
        if value == "end":
            return check_points(((1, 1, grey), (80, 1, grey), (144, 1, blue)))
        if value == "stretch":
            return check_points(((1, 1, blue), (80, 1, blue), (158, 1, blue), (1, 25, grey)))
        return "not-implemented", "no semantic probe is implemented for this value"

    if cell.startswith("style.alignSelf="):
        value = cell.split("=", 1)[1]
        if value == "token":
            value = "auto"
        if value == "baseline":
            return "platform-lacks", "general cross-axis box baseline alignment is not supported by Compose"
        if value == "auto":
            return check_points(((1, 1, grey), (1, 40, grey), (1, 68, blue)))
        if value == "start":
            return check_points(((1, 1, blue), (1, 40, grey), (1, 68, grey)))
        if value == "center":
            return check_points(((1, 1, grey), (1, 40, blue), (1, 68, grey)))
        if value == "end":
            return check_points(((1, 1, grey), (1, 40, grey), (1, 68, blue)))
        if value == "stretch":
            return check_points(((1, 1, blue), (1, 40, blue), (1, 78, blue), (33, 1, grey)))
        return "not-implemented", "no semantic probe is implemented for this value"

    if cell.startswith("style.alignContent="):
        value = cell.split("=", 1)[1]
        if value == "token":
            value = "start"
        if value == "baseline":
            return "platform-lacks", "baseline line distribution for alignContent is not supported by dui-layout or Compose"
        if value == "start":
            return check_points(((1, 12, blue), (1, 36, green), (1, 96, grey)))
        if value == "center":
            return check_points(((1, 12, grey), (1, 48, blue), (1, 72, green), (1, 108, grey)))
        if value == "end":
            return check_points(((1, 12, grey), (1, 84, blue), (1, 108, green)))
        if value == "stretch":
            return check_points(((1, 1, blue), (1, 58, blue), (1, 61, green), (1, 118, green), (101, 1, grey)))
        if value == "spaceBetween":
            return check_points(((1, 12, blue), (1, 60, grey), (1, 108, green)))
        if value == "spaceAround":
            return check_points(((1, 8, grey), (1, 30, blue), (1, 60, grey), (1, 90, green), (1, 112, grey)))
        if value == "spaceEvenly":
            return check_points(((1, 12, grey), (1, 36, blue), (1, 60, grey), (1, 84, green), (1, 108, grey)))
        return "not-implemented", "no semantic probe is implemented for this value"

    if cell.startswith("style.wrap="):
        value = cell.split("=", 1)[1]
        if value == "token":
            value = "wrap"
        if value == "wrap":
            return check_points(((1, 1, blue), (1, 25, green), (101, 1, grey)))
        if value == "nowrap":
            return check_points(((1, 1, blue), (101, 1, green), (1, 25, grey)))
        return "not-implemented", "no semantic probe is implemented for this value"

    if cell.startswith("style.columnGap="):
        value = cell.split("=", 1)[1]
        gap = None
        if value.startswith("length:"):
            unit = value.split(":", 1)[1]
            gap = resolve_fixture_length(unit, "columnGap", width, height, font_scale)
            if unit == "percent":
                gap = 160.0 * fixture_length_amount(unit, "columnGap") / 100.0
        elif value in ("clamp", "token"):
            gap = 20.0
        elif value == "inherit":
            return "not-implemented", "the fixture parent has no nonzero columnGap, so inherit cannot be distinguished"
        if gap is None:
            return "not-implemented", "no semantic probe is implemented for this value"
        second_x = int(round(32.0 + gap))
        return check_points(((1, 1, blue), (second_x + 1, 1, green)))

    if cell.startswith("style.rowGap=") or cell.startswith("style.gap="):
        property_name, value = cell[len("style."):].split("=", 1)
        gap = None
        if value.startswith("length:"):
            unit = value.split(":", 1)[1]
            viewport_units = {"vw", "vh", "svw", "svh", "lvw", "lvh", "dvw", "dvh", "vmin", "vmax"}
            if unit in viewport_units or unit == "percent":
                return "not-implemented", "no exact wrapping probe is implemented for this gap unit"
            gap = resolve_fixture_length(unit, property_name, width, height, font_scale)
        elif value in ("clamp", "token"):
            gap = 20.0
        elif value == "inherit":
            return "not-implemented", "the fixture parent has no nonzero gap, so inherit cannot be distinguished"
        if gap is None:
            return "not-implemented", "no semantic probe is implemented for this gap value"
        g = int(round(gap))
        if abs(gap - g) > 0.01:
            return "not-implemented", "gap does not rasterize to exact integer geometry"
        second_y = 24 + g + 1
        if property_name == "rowGap":
            return check_points(((1, 1, blue), (1, second_y, green), (1, second_y - 2, grey)))
        red = "#cc3333"
        second_x = 56 + g + 1
        return check_points(((1, 1, blue), (second_x, 1, green), (1, second_y, red), (1, second_y - 2, grey)))

    if cell.startswith("style.padding"):
        property_name, value_name = cell[len("style.padding"):].split("=", 1)
        property_name = "padding" + property_name
        if value_name.startswith("length:"):
            unit = value_name.split(":", 1)[1]
            viewport_units = {"vw", "vh", "svw", "svh", "lvw", "lvh", "dvw", "dvh", "vmin", "vmax"}
            if unit in viewport_units:
                return "not-implemented", "no exact visible overflow probe is implemented for this padding viewport unit"
            amount = resolve_fixture_length(unit, property_name, width, height, font_scale)
        elif value_name in ("clamp", "token"):
            amount = 20.0
        else:
            return "not-implemented", "no semantic probe is implemented for this padding value"
        pad = int(round(amount))
        if abs(amount - pad) > 0.01:
            return "not-implemented", "padding does not rasterize to exact integer geometry"
        outer_width = 160 + (pad if property_name in ("paddingStart", "paddingEnd") else 0)
        outer_height = 80 + (pad if property_name in ("paddingTop", "paddingBottom") else 0)
        if property_name == "paddingStart":
            points = ((max(pad - 1, 0), 5, grey), (pad + 1, 5, blue), (outer_width - 1, 5, grey))
        elif property_name == "paddingEnd":
            points = ((1, 5, blue), (outer_width - pad + 1 if pad > 1 else outer_width - 1, 5, grey), (outer_width - 1, 5, grey))
        elif property_name == "paddingTop":
            points = ((1, max(pad - 1, 0), grey), (1, pad + 5, blue), (1, outer_height - 1, grey))
        else:
            points = ((1, 5, blue), (1, 80 + 1 if pad > 1 else 79, grey), (1, outer_height - 1, grey))
        return check_points(points)

    if cell.startswith("style.margin"):
        property_name, value_name = cell[len("style.margin"):].split("=", 1)
        property_name = "margin" + property_name
        if property_name not in ("marginStart", "marginTop"):
            return "not-implemented", "no following-sibling margin probe is implemented for this edge"
        if value_name.startswith("length:"):
            unit = value_name.split(":", 1)[1]
            viewport_units = {"vw", "vh", "svw", "svh", "lvw", "lvh", "dvw", "dvh", "vmin", "vmax"}
            if unit in viewport_units:
                return "not-implemented", "no exact visible overflow probe is implemented for this margin viewport unit"
            amount = resolve_fixture_length(unit, property_name, width, height, font_scale)
        elif value_name in ("clamp", "token"):
            amount = 20.0
        else:
            return "not-implemented", "no semantic probe is implemented for this margin value"
        margin = int(round(amount))
        if abs(amount - margin) > 0.01:
            return "not-implemented", "margin does not rasterize to exact integer geometry"
        if property_name == "marginStart":
            points = ((margin - 1, 5, "#ffffff"), (margin, 5, grey), (margin + 159, 5, grey), (margin + 160, 5, "#ffffff"))
        else:
            points = ((1, margin - 1, "#ffffff"), (1, margin, grey), (1, margin + 79, grey), (1, margin + 80, "#ffffff"))
        return check_points(points)

    if cell.startswith("style.border"):
        property_name, value_name = cell[len("style.border"):].split("=", 1)
        property_name = "border" + property_name
        black = "#000000"

        def check_exact(points, message):
            failures = []
            for x, y, expected in points:
                if x < 0 or y < 0 or x >= png_width or y >= png_height:
                    failures.append(f"({x},{y}) outside capture")
                    continue
                actual = pixel(rows, channels, x, y)
                if not rgb_close(actual, expected):
                    failures.append(f"({x},{y})={actual[:3]} expected {expected}")
            if failures:
                return "assertion-failed", "; ".join(failures)
            return "supported", message

        def border_geometry(edge: str, border_width: float, color: str):
            w = int(round(border_width))
            if abs(border_width - w) > 0.01:
                return None
            if edge == "uniform":
                outer_w = 160 + 2 * w
                outer_h = 80 + 2 * w
                cx = outer_w // 2
                cy = outer_h // 2
                return (
                    (cx, w - 1, color), (cx, w, "#e0e0e0"),
                    (w - 1, cy, color), (w, cy, "#e0e0e0"),
                    (outer_w - 1, cy, color), (outer_w, cy, "#ffffff"),
                    (cx, outer_h - 1, color), (cx, outer_h, "#ffffff"),
                )
            if edge == "Top":
                outer_h = 80 + w
                cx = 80
                return (
                    (cx, w - 1, color), (cx, w, "#e0e0e0"),
                    (0, w + 4, "#e0e0e0"), (cx, outer_h, "#ffffff"),
                )
            if edge == "Right":
                outer_w = 160 + w
                cy = 40 + w // 2
                return (
                    (159, cy, "#e0e0e0"), (160, cy, color),
                    (outer_w - 1, cy, color), (outer_w, cy, "#ffffff"),
                )
            if edge == "Bottom":
                outer_h = 80 + w
                cx = 80
                return (
                    (cx, outer_h - w - 1, "#e0e0e0"), (cx, outer_h - w, color),
                    (cx, outer_h - 1, color), (cx, outer_h, "#ffffff"),
                )
            if edge == "Left":
                cy = 40 + w // 2
                return (
                    (w - 1, cy, color), (w, cy, "#e0e0e0"),
                    (0, cy, color), (160 + w, cy, "#ffffff"),
                )
            return None

        def width_probe(edge: str):
            if value_name.startswith("length:"):
                unit = value_name.split(":", 1)[1]
                if unit not in ("px", "rem", "em", "pt", "dp", "sp"):
                    return "not-implemented", "no exact integer-geometry probe is implemented for this border-length unit"
                border_width = resolve_fixture_length(unit, property_name, width, height, font_scale)
            elif value_name in ("clamp", "token"):
                border_width = 20.0
            else:
                return "not-implemented", "no semantic probe is implemented for this border-width value"
            points = border_geometry(edge, border_width, black)
            if points is None:
                return "not-implemented", "border width does not rasterize to exact integer geometry"
            return check_exact(points, "border width, edge geometry and color match within RGB tolerance 2")

        def edge_from_property(prefix: str, suffix: str):
            if property_name == prefix:
                return "uniform"
            if property_name.startswith("border") and property_name.endswith(suffix):
                return property_name[len("border"):-len(suffix)]
            return None

        width_edge = edge_from_property("borderWidth", "Width")
        if width_edge is not None and property_name.endswith("Width"):
            return width_probe(width_edge)

        color_edge = edge_from_property("borderColor", "Color")
        if color_edge is not None and property_name.endswith("Color"):
            if value_name == "color":
                expected_color = "#7a3e9d"
            elif value_name == "token":
                expected_color = "#336699"
            else:
                return "not-implemented", "no semantic probe is implemented for this border-color value"
            points = border_geometry(color_edge, 6.0, expected_color)
            return check_exact(points, "border color and six-pixel edge geometry match within RGB tolerance 2")

        style_edge = edge_from_property("borderStyle", "Style")
        if style_edge is not None and property_name.endswith("Style"):
            if value_name != "solid":
                return "not-implemented", "no semantic probe is implemented for this border-style value"
            points = border_geometry(style_edge, 6.0, black)
            return check_exact(points, "solid border edge geometry and color match within RGB tolerance 2")

        return "not-implemented", "no semantic probe is implemented for this border cell"

    if not cell.startswith("style.width=") and not cell.startswith("style.height="):
        return "not-implemented", "no semantic probe is implemented for this cell"
    property_name = "width" if cell.startswith("style.width=") else "height"
    value_name = cell.split("=", 1)[1]
    expected: float | None = None
    if value_name.startswith("length:"):
        expected = resolve_fixture_length(value_name.split(":", 1)[1], property_name, width, height, font_scale)
    elif value_name == "clamp" or value_name == "token":
        expected = 20.0
    elif value_name == "inherit":
        expected = 320.0 if property_name == "width" else 180.0
    elif property_name == "width" and value_name in ("auto", "fill"):
        expected = 320.0
    elif property_name == "height" and value_name == "fill":
        expected = 180.0
    elif value_name in ("auto", "fit") and property_name == "height":
        expected = 0.0
    elif property_name == "width" and value_name == "fit":
        expected = 0.0
    if expected is None:
        return "not-implemented", "no semantic probe is implemented for this value"

    color = "#e0e0e0"
    if expected == 0:
        if colour_present(rows, channels, png_width, png_height, color, 330, 190):
            return "assertion-failed", f"expected zero-sized target, but {color} is present"
        return "supported", "zero-sized target paints no target-coloured pixels"
    visible_expected = min(expected, float(width if property_name == "width" else height))
    measured = contiguous_run(rows, channels, png_width, png_height, color, horizontal=(property_name == "width"))
    if abs(measured - visible_expected) < 0.01:
        return "supported", f"measured {property_name} {measured}px at capture scale"
    return "assertion-failed", f"measured {property_name} {measured}px, expected {visible_expected}px"


def proof_check(root: Path, selected_cell: str | None) -> int:
    free = shutil.disk_usage("/").free
    if free < MIN_FREE_BYTES:
        print(
            f"no-official-renderer-proof: / has {free / 1024**3:.1f} GiB free; "
            "the Android build and emulator proof require at least 20 GiB free",
            file=sys.stderr,
        )
        return 4

    gradle = shutil.which("gradle")
    adb_path = shutil.which("adb")
    if gradle is None or adb_path is None:
        print("no-official-renderer-proof: gradle and adb must both be on PATH", file=sys.stderr)
        return 4
    build = run([gradle, "--no-daemon", "assembleDebug"], cwd=root / "adapters/render-android/app")
    if build.returncode != 0:
        print((build.stderr or build.stdout).decode(errors="replace")[-4000:], file=sys.stderr)
        return 4

    devices = subprocess.run(["adb", "devices"], stdout=subprocess.PIPE, text=True, check=False).stdout
    serials = [line.split()[0] for line in devices.splitlines()[1:] if line.strip().endswith("\tdevice")]
    if not serials:
        print("no-official-renderer-proof: no booted Android emulator is attached", file=sys.stderr)
        return 4
    serial = os.environ.get("ANDROID_SERIAL", serials[0])
    apk = next((root / "adapters/render-android/app/build/outputs/apk/debug").glob("*.apk"))
    install = adb(serial, "install", "-r", str(apk))
    if install.returncode != 0:
        print(install.stderr.decode(errors="replace"), file=sys.stderr)
        return 4

    remote_model = "/data/local/tmp/dui-render-cells.json"
    push = subprocess.run(["adb", "-s", serial, "push", str(root / "adapters/render-android/fixtures/cells.json"), remote_model], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if push.returncode != 0:
        print(push.stderr.decode(errors="replace"), file=sys.stderr)
        return 4

    expectations = json.loads((root / "adapters/render-android/fixtures/expectations.json").read_text())["expectations"]
    if selected_cell:
        selected = set(selected_cell.split(","))
        expectations = [item for item in expectations if item["cell"] in selected]
    report = []
    captures = root / "adapters/render-android/build/captures"
    captures.mkdir(parents=True, exist_ok=True)
    original_font_scale = adb_text(serial, "settings", "get", "system", "font_scale")

    def restore_display() -> None:
        adb(serial, "shell", "wm", "size", "reset")
        adb(serial, "shell", "wm", "density", "reset")
        if original_font_scale and original_font_scale != "null":
            adb(serial, "shell", "settings", "put", "system", "font_scale", original_font_scale)
        adb(serial, "shell", "am", "force-stop", "sh.dui.render")

    adb(serial, "shell", "am", "force-stop", "sh.dui.render")
    time.sleep(1.0)

    # Group by display configuration. Changing the emulator viewport for every capture left
    # resize transitions in the pixels; grouping also avoids thousands of redundant adb writes.
    configs = []
    for item in expectations:
        for capture in item["captures"]:
            key = (int(capture["width"]), int(capture["height"]), str(capture["fontScale"]))
            if key not in configs:
                configs.append(key)
    records_by_cell: dict[str, list[dict[str, object]]] = {item["cell"]: [] for item in expectations}

    try:
        active_font_scale = None
        for width, height, font_scale in configs:
            adb(serial, "shell", "wm", "size", f"{width}x{height}")
            adb(serial, "shell", "wm", "density", "160")
            adb(serial, "shell", "settings", "put", "secure", "immersive_mode_confirmations", "confirmed")
            adb(serial, "shell", "settings", "put", "global", "window_animation_scale", "0")
            adb(serial, "shell", "settings", "put", "global", "transition_animation_scale", "0")
            adb(serial, "shell", "settings", "put", "global", "animator_duration_scale", "0")
            adb(serial, "shell", "settings", "put", "system", "font_scale", font_scale)
            if font_scale != active_font_scale:
                adb(serial, "shell", "am", "force-stop", "sh.dui.render")
                active_font_scale = font_scale
                time.sleep(0.8)
            else:
                time.sleep(0.3)
            for item in expectations:
                matching = [capture for capture in item["captures"] if int(capture["width"]) == width and int(capture["height"]) == height and str(capture["fontScale"]) == font_scale]
                if not matching:
                    continue
                capture = matching[0]
                capture_records = records_by_cell[item["cell"]]
                launch = [
                    "am", "start", "-W", "-n", "sh.dui.render/.MainActivity",
                    "--es", "model", remote_model,
                    "--es", "component", item["component"],
                    "--ez", "triggerActive", "true",
                    "--es", "unresolvedLabels", "false",
                    "--es", "viewportWidth", str(width),
                    "--es", "viewportHeight", str(height),
                    "--ef", "motionTimeMs", "200",
                    "--ef", "motionProgress", "0.5",
                ]
                if item["cell"] == "when.interaction":
                    launch.extend(["--es", "interaction", "pressed"])
                if item["cell"] == "when.colorScheme":
                    launch.extend(["--es", "colorScheme", "dark"])
                adb(serial, "shell", "run-as", "sh.dui.render", "rm", "-f", "files/render-ready", "files/render-ready.json")
                started = adb(serial, "shell", *launch)
                if started.returncode != 0:
                    capture_records.append({"capture": capture, "error": started.stderr.decode(errors="replace")[-1000:]})
                    continue
                ready = False
                for _attempt in range(20):
                    marker = adb_text(serial, "run-as", "sh.dui.render", "cat", "files/render-ready")
                    if marker == item["component"]:
                        ready = True
                        break
                    time.sleep(0.03)
                if not ready:
                    capture_records.append({"capture": capture, "error": "compose render readiness marker was not written"})
                    continue
                name = f"{item['component']}-{width}x{height}-font{font_scale.replace('.', '_')}.png"
                output = captures / name
                screenshot = subprocess.run(
                    ["adb", "-s", serial, "exec-out", "screencap", "-p"],
                    stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE,
                    check=False,
                )
                if screenshot.returncode != 0 or not screenshot.stdout:
                    capture_records.append({"capture": capture, "error": screenshot.stderr.decode(errors="replace")[-1000:] or "empty screencap"})
                    continue
                output.write_bytes(screenshot.stdout)
                record: dict[str, object] = {"capture": capture, "file": str(output.relative_to(root))}
                try:
                    png_width, png_height, _color_type = png_dimensions(screenshot.stdout)
                    record["png"] = {"width": png_width, "height": png_height}
                    if (png_width, png_height) != (width, height):
                        record["error"] = f"capture dimensions {png_width}x{png_height}, expected {width}x{height}"
                    elif has_semantic_probe(item["cell"]):
                        outcome, detail = semantic_assertion(item, capture, screenshot.stdout)
                        record["assertion"] = {"outcome": outcome, "detail": detail}
                    else:
                        record["assertion"] = {"outcome": "not-implemented", "detail": "no semantic probe is implemented for this cell"}
                except ValueError as error:
                    record["error"] = str(error)
                capture_records.append(record)
    finally:
        restore_display()

    report = []
    for item in expectations:
        capture_records = records_by_cell[item["cell"]]
        outcomes = [
            record.get("assertion", {}).get("outcome")
            for record in capture_records
            if isinstance(record, dict)
        ]
        if outcomes and all(outcome == "supported" for outcome in outcomes) and len(outcomes) == len(item["captures"]):
            report.append({
                "cell": item["cell"],
                "status": "supported",
                "detail": "all capture assertions passed",
                "captures": capture_records,
            })
        else:
            if any(outcome == "assertion-failed" for outcome in outcomes) or any("error" in record for record in capture_records):
                reason = "assertion-failed"
                detail = "one or more capture assertions failed"
            elif any(outcome == "platform-lacks" for outcome in outcomes):
                reason = "platform-lacks"
                detail = "platform or shared layout lacks this value"
            else:
                reason = "not-implemented"
                detail = "no complete semantic probe is implemented"
            report.append({
                "cell": item["cell"],
                "status": "unsupported",
                "reason": reason,
                "detail": detail,
                "captures": capture_records,
            })

    proof_path = captures / "proof-report.json"
    proof_path.write_text(json.dumps(report, indent=2) + "\n")
    supported_count = sum(1 for entry in report if entry["status"] == "supported")
    print(f"proof: {supported_count}/{len(expectations)} cells supported; see {proof_path}")
    return 0 if supported_count == len(expectations) else 5


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--structure-only", action="store_true")
    parser.add_argument("--cell", help="proof one cell instead of the full matrix")
    args = parser.parse_args()
    root = repo_root()
    errors = structural_check(root)
    if errors:
        for error in errors:
            print(f"structure: {error}", file=sys.stderr)
        return 2
    print(f"structure: valid column and fixtures for {len(derive_cells(root))} cells")
    if args.structure_only:
        return 0
    return proof_check(root, args.cell)


if __name__ == "__main__":
    raise SystemExit(main())
