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
    if len(cells) != 1382:
        errors.append(f"expected 1382 derived cells for this schema revision, got {len(cells)}")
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


def parse_png(data: bytes) -> tuple[int, int, list[bytearray]]:
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("not a PNG")
    offset = 8
    width = height = 0
    bit_depth = color_type = None
    compressed = bytearray()
    while offset < len(data):
        length = int.from_bytes(data[offset : offset + 4], "big")
        kind = data[offset + 4 : offset + 8]
        payload = data[offset + 8 : offset + 8 + length]
        offset += 12 + length
        if kind == b"IHDR":
            width = int.from_bytes(payload[0:4], "big")
            height = int.from_bytes(payload[4:8], "big")
            bit_depth = payload[8]
            color_type = payload[9]
        elif kind == b"IDAT":
            compressed.extend(payload)
        elif kind == b"IEND":
            break
    if bit_depth != 8 or color_type not in (2, 6):
        raise ValueError(f"unsupported PNG format depth={bit_depth} type={color_type}")
    channels = 4 if color_type == 6 else 3
    stride = width * channels
    raw = zlib.decompress(bytes(compressed))
    rows: list[bytearray] = []
    previous = bytearray(stride)
    at = 0
    for _y in range(height):
        filter_type = raw[at]
        at += 1
        row = bytearray(raw[at : at + stride])
        at += stride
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
            elif filter_type != 0:
                raise ValueError(f"unsupported PNG filter {filter_type}")
        rows.append(row)
        previous = row
    return width, height, rows


def pixel(rows: list[bytearray], channels: int, x: int, y: int) -> tuple[int, int, int, int]:
    at = x * channels
    row = rows[y]
    return row[at], row[at + 1], row[at + 2], row[at + 3] if channels == 4 else 255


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
        expectations = [item for item in expectations if item["cell"] == selected_cell]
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

    try:
        for item in expectations:
            capture_records = []
            for capture in item["captures"]:
                width = int(capture["width"])
                height = int(capture["height"])
                font_scale = str(capture["fontScale"])
                adb(serial, "shell", "wm", "size", f"{width}x{height}")
                adb(serial, "shell", "settings", "put", "system", "font_scale", font_scale)
                adb(serial, "shell", "am", "force-stop", "sh.dui.render")
                launch = [
                    "am", "start", "-W", "-n", "sh.dui.render/.MainActivity",
                    "--es", "model", remote_model,
                    "--es", "component", item["component"],
                    "--ez", "triggerActive", "true",
                    "--ef", "motionTimeMs", "200",
                    "--ef", "motionProgress", "0.5",
                ]
                if item["cell"] == "when.interaction":
                    launch.extend(["--es", "interaction", "pressed"])
                if item["cell"] == "when.colorScheme":
                    launch.extend(["--es", "colorScheme", "dark"])
                started = adb(serial, "shell", *launch)
                if started.returncode != 0:
                    capture_records.append({"capture": capture, "error": started.stderr.decode(errors="replace")[-1000:]})
                    continue
                time.sleep(0.8)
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
                    png_width, png_height, _rows = parse_png(screenshot.stdout)
                    record["png"] = {"width": png_width, "height": png_height}
                    if (png_width, png_height) != (width, height):
                        record["error"] = f"capture dimensions {png_width}x{png_height}, expected {width}x{height}"
                except ValueError as error:
                    record["error"] = str(error)
                capture_records.append(record)

            # The manifest deliberately carries a semantic scene contract rather than a raw-pixel
            # oracle. Until each contract has probe geometry implemented, no cell can be counted as
            # supported. Capture files are diagnostic artifacts only; their existence is never evidence.
            report.append({
                "cell": item["cell"],
                "status": "unsupported",
                "reason": "assertion-failed",
                "detail": "semantic probes are not implemented",
                "captures": capture_records,
            })
    finally:
        restore_display()

    proof_path = captures / "proof-report.json"
    proof_path.write_text(json.dumps(report, indent=2) + "\n")
    print(f"proof incomplete: 0/{len(expectations)} cells supported; see {proof_path}")
    return 5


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
