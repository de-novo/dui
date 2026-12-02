#!/usr/bin/env python3
"""Integration test for Android document color-scheme host resolution.

The host must choose explicit light/dark first, then the expanded model's proven
documentStyle.colorScheme or root colorScheme declaration, then a visibly unproven
light fallback. This is an explicit emulator opt-in, never a default-path behavior.
"""
import importlib.util
import json
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import check

_CAPTURE_SPEC = importlib.util.spec_from_file_location("capture_expanded", Path(__file__).with_name("capture-expanded.py"))
capture_expanded = importlib.util.module_from_spec(_CAPTURE_SPEC)
_CAPTURE_SPEC.loader.exec_module(capture_expanded)

ROOT = Path(__file__).resolve().parents[3]
BASE = ROOT / "adapters/render-android/fixtures/when.colorScheme.json"
BLUE = (0, 0, 255)
RED = (255, 0, 0)


def keyword(value):
    return {"kind": "keyword", "value": value}


def document_style(expanded=None, root_declaration=None):
    root = {"style": []}
    if root_declaration:
        root["style"].append({"property": "colorScheme", "value": keyword(root_declaration)})
    result = {"displayClasses": {}, "root": root, "body": {"style": []}}
    if expanded:
        result["colorScheme"] = expanded
    return result


def model_with_document(document):
    model = json.loads(BASE.read_text())
    model["documentStyle"] = document
    return model


def close(actual, expected):
    return all(abs(a - e) <= 2 for a, e in zip(actual, expected))


def probe(path):
    width, height, rows = check.parse_png(path.read_bytes())
    channels = 4 if len(rows[0]) == width * 4 else 3
    if (width, height) != (390, 844):
        raise AssertionError(f"{path}: got {width}x{height}, want exact logical capture 390x844")
    return check.pixel(rows, channels, 50, 120)


def main():
    cases = [
        ("expanded-document-dark", document_style(expanded="dark"), None, BLUE),
        ("root-declaration-dark", document_style(root_declaration="dark"), None, BLUE),
        ("explicit-light-overrides", document_style(expanded="dark"), "light", RED),
        ("unproven-light-fallback", document_style(), None, RED),
    ]
    with tempfile.TemporaryDirectory(prefix="dui-android-color-scheme-") as tmp:
        tmp_path = Path(tmp)
        jobs = []
        for name, document, explicit, _expected in cases:
            model_path = tmp_path / f"{name}.json"
            png_path = tmp_path / f"{name}.png"
            frames_path = tmp_path / f"{name}.frames.json"
            model_path.write_text(json.dumps(model_with_document(document)))
            job = {
                "name": name,
                "model": str(model_path),
                "component": "component",
                "png": str(png_path),
                "frames": str(frames_path),
                "unresolvedLabels": False,
            }
            if explicit:
                job["colorScheme"] = explicit
            jobs.append(job)
        capture_expanded.render_jobs(jobs)
        for name, _document, _explicit, expected in cases:
            actual = probe(tmp_path / f"{name}.png")
            if not close(actual, expected):
                raise AssertionError(f"{name}: got {actual}, want {expected}")
    print("Android document color-scheme host checks passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
