#!/usr/bin/env python3
"""Round-1 structural checks for the committed real-screen Android frame export.
These are renderer-geometry tests (not pixel similarity): wrapping, max-width/box sizing,
control boxes, selected option text, content-driven height, flex grow and inline link runs.
"""
import json, sys
from pathlib import Path

def box(frames, suffix):
    for row in frames:
        if row["id"].endswith("/" + suffix):
            return row
    raise AssertionError(f"missing frame ending /{suffix}")

def close(actual, expected, tolerance, label):
    if abs(actual - expected) > tolerance:
        raise AssertionError(f"{label}: got {actual}, want {expected}±{tolerance}")

def main():
    root = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[3] / "docs/evidence/real-screen/583"
    frames = json.loads((root / "obora-login-390x844-android-labels-on.frames.json").read_text())
    if isinstance(frames, dict):
        frames = frames["frames"]
    main_box = box(frames, "0")
    form = box(frames, "1")
    long_placeholder = box(frames, "6")
    divider = box(frames, "8")
    input_box = box(frames, "14")
    terms = box(frames, "18")
    separator = box(frames, "20")
    privacy = box(frames, "22")
    select = box(frames, "26")
    selected_text = box(frames, "28")

    close(main_box["width"], 390, 0.5, "mobile viewport width")
    if main_box["height"] >= 700:
        raise AssertionError(f"content-driven root height stretched to viewport: {main_box['height']}")
    close(form["x"], 13, 1, "form x")
    close(form["width"], 364, 2, "form maxWidth+padding outer width")
    if long_placeholder["width"] > form["width"] + 1 or long_placeholder["height"] < 30:
        raise AssertionError(f"placeholder did not wrap inside 390px layout: {long_placeholder}")
    if divider["width"] < 100:
        raise AssertionError(f"flex-grow divider did not receive free space: {divider}")
    close(input_box["width"], 312, 2, "input width")
    close(input_box["height"], 29.25, 2.5, "input rem height")
    close(select["height"], 29.25, 2.5, "select rem height")
    if not (select["x"] <= selected_text["x"] and selected_text["x"] + selected_text["width"] <= select["x"] + select["width"] + 1):
        raise AssertionError(f"selected option text is outside select box: {selected_text} vs {select}")
    if abs(terms["y"] - separator["y"]) > 0.75 or abs(terms["y"] - privacy["y"]) > 0.75:
        raise AssertionError(f"inline links are not on one baseline: {terms}, {separator}, {privacy}")
    if not (terms["x"] < separator["x"] < privacy["x"]):
        raise AssertionError(f"inline links are not ordered in one run: {terms}, {separator}, {privacy}")
    print("round1 real-screen frame checks passed")
    return 0

if __name__ == "__main__":
    sys.exit(main())
