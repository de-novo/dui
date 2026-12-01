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
from pngutil import close_rgb, parse_hex_color

ROOT = Path(__file__).resolve().parents[3]
ADAPTER = ROOT / "adapters/render-macos"
HOST = ADAPTER / ".build/debug/dui-mac-render"
MANIFEST = ADAPTER / "fixtures/cells/manifest.json"
SRGB_PROFILE = "/System/Library/ColorSync/Profiles/sRGB Profile.icc"
VIEWPORTS = ((390, 844), (1440, 920))


def run(command, **kwargs):
    return subprocess.run(command, text=True, capture_output=True, **kwargs)


class RawImage:
    def __init__(self, width: int, height: int, pixels: bytes):
        self.width = width
        self.height = height
        self.pixels = pixels

    def pixel(self, x: int, y: int):
        if x < 0 or y < 0 or x >= self.width or y >= self.height:
            raise ValueError(f"pixel outside image: {x},{y} in {self.width}x{self.height}")
        index = (y * self.width + x) * 4
        return tuple(self.pixels[index : index + 4])


def read_capture_rgba(path: Path) -> RawImage:
    data = path.read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"not a PNG: {path}")
    width = int.from_bytes(data[16:20], "big")
    height = int.from_bytes(data[20:24], "big")
    result = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", str(path), "-f", "rawvideo", "-pix_fmt", "rgba", "-"],
        capture_output=True,
    )
    if result.returncode == 0 and len(result.stdout) == width * height * 4:
        return RawImage(width, height, result.stdout)
    # Slow standard-library fallback; correctness matters more than speed here.
    from pngutil import read_png
    image = read_png(str(path))
    if image.channels == 4:
        return RawImage(image.width, image.height, image.pixels)
    rgba = bytearray()
    for index in range(0, len(image.pixels), 3):
        rgba.extend(image.pixels[index : index + 3])
        rgba.append(255)
    return RawImage(image.width, image.height, bytes(rgba))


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
        image = read_capture_rgba(capture)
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
    parser.add_argument("--chunk-size", type=int, default=50)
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
        chunk_size = max(1, args.chunk_size)
        render_jobs = [job for job in jobs if Path(job["output"]) in missing_captures] if args.reuse_captures else jobs
        for chunk_start in range(0, len(render_jobs), chunk_size):
            chunk = render_jobs[chunk_start : chunk_start + chunk_size]
            with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as temp:
                json.dump({"jobs": chunk}, temp)
                temp_path = temp.name
            try:
                result = run([str(HOST), "--renderer", args.renderer, "--manifest", temp_path], cwd=ADAPTER)
                if result.returncode != 0:
                    for job in jobs:
                        output = Path(job["output"])
                        output.unlink(missing_ok=True)
                        output.with_suffix(".bmp").unlink(missing_ok=True)
                    raise SystemExit(f"render host failed in jobs {chunk_start}-{chunk_start + len(chunk) - 1}:\n{result.stderr}\n{result.stdout[-4000:]}")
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
                check_assertion(capture, ROOT / row["checks"][key], errors)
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
