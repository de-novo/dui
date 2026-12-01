#!/usr/bin/env python3
"""Integration test for iOS document color-scheme host resolution.

The host must choose explicit light/dark first, then the expanded model's proven
documentStyle.colorScheme or root colorScheme declaration, then a visibly unproven
light fallback. This test is an explicit simulator opt-in; it is never on the default path.
"""
import json
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import importlib.util

_CAPTURE_SPEC = importlib.util.spec_from_file_location("capture_expanded", Path(__file__).with_name("capture-expanded.py"))
capture_expanded = importlib.util.module_from_spec(_CAPTURE_SPEC)
_CAPTURE_SPEC.loader.exec_module(capture_expanded)
import png

ROOT = Path(__file__).resolve().parents[3]
BASE = ROOT / "adapters/render-ios/fixtures/when.colorScheme.json"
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
    width, height, channels, rows = png.read_png(path)
    if (width, height) != (1170, 2532):
        raise AssertionError(f"{path}: got {width}x{height}, want exact iPhone 14 capture 1170x2532")
    # Logical (50,120) is inside the conditional target and away from fallback outlines.
    return png.pixel(rows, channels, 150, 360)


def main():
    cases = [
        ("expanded-document-dark", document_style(expanded="dark"), None, BLUE),
        ("root-declaration-dark", document_style(root_declaration="dark"), None, BLUE),
        ("explicit-light-overrides", document_style(expanded="dark"), "light", RED),
        ("unproven-light-fallback", document_style(), None, RED),
    ]
    with tempfile.TemporaryDirectory(prefix="dui-ios-color-scheme-") as tmp:
        tmp_path = Path(tmp)
        jobs = []
        for index, (name, document, explicit, _expected) in enumerate(cases):
            model_path = tmp_path / f"{name}.json"
            png_path = tmp_path / f"{name}.png"
            frames_path = tmp_path / f"{name}.frames.json"
            model_path.write_text(json.dumps(model_with_document(document)))
            job = {
                "name": name,
                "model": str(model_path),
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
    print("iOS document color-scheme host checks passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
