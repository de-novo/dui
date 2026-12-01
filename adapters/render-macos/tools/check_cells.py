#!/usr/bin/env python3
"""Run real on-screen macOS captures and evaluate backing-pixel assertions."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import hashlib

sys.path.insert(0, str(Path(__file__).resolve().parent))
from pngutil import close_rgb, parse_hex_color, read_bmp

ROOT = Path(__file__).resolve().parents[3]
ADAPTER = ROOT / "adapters/render-macos"
HOST = ADAPTER / ".build/debug/dui-mac-render"
MANIFEST = ADAPTER / "fixtures/cells/manifest.json"
SRGB_PROFILE = "/System/Library/ColorSync/Profiles/sRGB Profile.icc"
VIEWPORTS = ((390, 844), (1440, 920))


def run(command, **kwargs):
    return subprocess.run(command, text=True, capture_output=True, **kwargs)


def build_host() -> None:
    result = run(["swift", "build"], cwd=ADAPTER)
    if result.returncode != 0:
        raise SystemExit(f"swift build failed:\n{result.stderr}\n{result.stdout}")
    if not HOST.exists():
        raise SystemExit(f"missing render host {HOST}")


def convert_color(path: Path) -> None:
    result = run(["sips", "-m", SRGB_PROFILE, str(path)])
    if result.returncode != 0:
        raise RuntimeError(f"sips color conversion failed for {path}: {result.stderr.strip()}")


def check_assertion(capture: Path, assertion_path: Path, errors: list[str]) -> None:
    assertion = json.loads(assertion_path.read_text())
    try:
        image = read_bmp(str(capture))
    except Exception as error:
        errors.append(f"capture decode failed: {error}")
        return
    if image.width != assertion["width"] or image.height != assertion["height"]:
        errors.append(
            f"capture size {image.width}x{image.height}, expected {assertion['width']}x{assertion['height']}"
        )
        return
    for sample in assertion.get("samples", []):
        try:
            actual = image.pixel(int(sample["x"]), int(sample["y"]))
        except ValueError as error:
            errors.append(str(error))
            continue
        expected = parse_hex_color(sample["rgb"])
        tolerance = int(sample.get("tolerance", 2))
        if not close_rgb(actual, expected, tolerance):
            errors.append(
                f"pixel {sample['x']},{sample['y']}: got #{actual[0]:02x}{actual[1]:02x}{actual[2]:02x}, "
                f"expected {sample['rgb']} tolerance {tolerance}"
            )


def validate_fixtures(paths: list[Path]) -> None:
    validator = ADAPTER / "validator/target/debug/dui-render-macos-model-validator"
    if not validator.exists():
        result = run(["cargo", "build", "--locked"], cwd=ADAPTER / "validator")
        if result.returncode != 0:
            raise SystemExit(f"validator build failed:\n{result.stderr}")
    result = run([str(validator), *map(str, paths)], cwd=ROOT)
    if result.returncode != 0:
        raise SystemExit(f"fixture validation failed:\n{result.stderr[-8000:]}")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--renderer", choices=("swiftui", "appkit"), required=True)
    parser.add_argument("--cell", action="append", default=[])
    parser.add_argument("--offset", type=int, default=0)
    parser.add_argument("--limit", type=int)
    parser.add_argument("--no-build", action="store_true")
    parser.add_argument("--reuse-captures", action="store_true")
    args = parser.parse_args()

    manifest = json.loads(MANIFEST.read_text())
    rows = manifest["cells"]
    if args.cell:
        wanted = set(args.cell)
        rows = [row for row in rows if row["cell"] in wanted]
        missing = wanted - {row["cell"] for row in rows}
        if missing:
            raise SystemExit(f"unknown cells in fixture manifest: {sorted(missing)}")
    rows = rows[args.offset : None if args.limit is None else args.offset + args.limit]
    if not rows:
        raise SystemExit("no cells selected")

    if not args.no_build:
        build_host()
    fixture_paths = [ROOT / row["fixture"] for row in rows]
    validate_fixtures(fixture_paths)

    captures_dir = ADAPTER / "captures/cells" / args.renderer
    captures_dir.mkdir(parents=True, exist_ok=True)
    jobs = []
    for row in rows:
        safe = row["fixture"].rsplit("/", 1)[-1][:-5]
        for width, height in VIEWPORTS:
            key = f"{width}x{height}"
            if key not in row["checks"]:
                raise SystemExit(f"{row['cell']} lacks assertion for {key}")
            output = captures_dir / f"{safe}.{key}.png"
            jobs.append(
                {
                    "fixture": str(ROOT / row["fixture"]),
                    "width": width,
                    "height": height,
                    "output": str(output),
                    "input": {"fontScale": 1.0},
                }
            )
    missing_captures = [Path(job["output"]) for job in jobs if not Path(job["output"]).exists() or Path(job["output"]).stat().st_size == 0]
    if args.reuse_captures and not missing_captures:
        pass
    else:
        with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as temp:
            json.dump({"jobs": jobs}, temp)
            temp_path = temp.name
        try:
            result = run([str(HOST), "--renderer", args.renderer, "--manifest", temp_path], cwd=ADAPTER)
            if result.returncode != 0:
                for job in jobs:
                    output = Path(job["output"])
                    output.unlink(missing_ok=True)
                    output.with_suffix(".bmp").unlink(missing_ok=True)
                raise SystemExit(f"render host failed:\n{result.stderr}\n{result.stdout[-4000:]}")
        finally:
            os.unlink(temp_path)

    failures = []
    checked = 0
    for row in rows:
        safe = row["fixture"].rsplit("/", 1)[-1][:-5]
        errors = []
        proof = {}
        for width, height in VIEWPORTS:
            key = f"{width}x{height}"
            capture = captures_dir / f"{safe}.{key}.png"
            try:
                if not capture.exists() or capture.stat().st_size == 0:
                    errors.append(f"missing or empty capture {capture}")
                    continue
                data = capture.read_bytes()
                proof[key] = {"sha256": hashlib.sha256(data).hexdigest(), "bytes": len(data)}
                bmp_capture = capture.with_suffix(".bmp")
                try:
                    conversion = run(["sips", "-s", "format", "bmp", str(capture), "--out", str(bmp_capture)])
                    if conversion.returncode != 0:
                        errors.append(f"transient BMP conversion failed: {conversion.stderr.strip()}")
                    else:
                        check_assertion(bmp_capture, ROOT / row["checks"][key], errors)
                finally:
                    bmp_capture.unlink(missing_ok=True)
            finally:
                capture.unlink(missing_ok=True)
        if errors:
            failures.append({"cell": row["cell"], "errors": errors})
            print(json.dumps({"cell": row["cell"], "ok": False, "captures": proof, "errors": errors}, ensure_ascii=False))
        else:
            checked += 1
            print(json.dumps({"cell": row["cell"], "ok": True, "captures": proof}, ensure_ascii=False))
    summary = {"renderer": args.renderer, "checked": checked, "failed": len(failures), "selected": len(rows)}
    print(json.dumps(summary))
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
