"""Writes rules/input/android-windows.v1.json from the resources of the Android platform that
layoutlib ships (scripts/platforms/android-host/setup.sh): the window animation styles that the
framework's themes name, and the animation and animator resources those styles name, as elements
with their attributes for the motion converter. Run with the folder of the resources:

    python3 -I scripts/platforms/android_windows.py target/android-host/platform/res
"""
import json
import sys
from pathlib import Path
from xml.parsers import expat

STYLES = ["Animation.Activity", "Animation.Dialog", "Animation.Toast", "Animation.InputMethod", "Animation.Translucent"]
ANDROID = "{http://schemas.android.com/apk/res/android}"
OUT = Path(__file__).resolve().parents[2] / "rules/input/android-windows.v1.json"


def elements(path):
    """The tree of a file: [tag, attributes, children, text]."""
    root, stack = [], []
    parser = expat.ParserCreate(namespace_separator="}")

    def begin(tag, attributes):
        node = [tag, attributes, [], ""]
        (stack[-1][2] if stack else root).append(node)
        stack.append(node)

    def text(data):
        stack[-1][3] += data

    parser.StartElementHandler = begin
    parser.EndElementHandler = lambda _tag: stack.pop()
    parser.CharacterDataHandler = text
    parser.Parse(path.read_bytes(), True)
    return root[0]


def integers(res):
    """The integers of the platform's configuration, by name."""
    _, _, children, _ = elements(res / "values/config.xml")
    return {node[1]["name"]: node[3].strip() for node in children if node[0] == "integer"}


def value(raw, numbers):
    for prefix in ("@android:integer/", "@integer/"):
        if raw.startswith(prefix):
            return int(numbers[raw[len(prefix):]])
    if raw.startswith("@interpolator/") or raw.startswith("@anim/") or raw.startswith("@animator/"):
        return "@android:" + raw[1:]
    if raw in ("true", "false"):
        return raw == "true"
    try:
        number = float(raw)
    except ValueError:
        return raw
    return int(number) if number.is_integer() else number


def effect(node, numbers):
    tag, attributes, children, _ = node
    given = {name[len(ANDROID) - 1:]: value(raw, numbers) for name, raw in attributes.items() if name.startswith(ANDROID[1:])}
    fact = {"type": tag, "arguments": given}
    if children:
        fact["children"] = [effect(child, numbers) for child in children]
    return fact


def styles(res):
    """The items of the window animation styles."""
    _, _, children, _ = elements(res / "values/styles.xml")
    return {node[1]["name"]: {item[1]["name"]: value(item[3].strip(), {}) for item in node[2] if item[0] == "item"} for node in children if node[0] == "style" and node[1]["name"] in STYLES}


def main(res):
    res = Path(res)
    numbers = integers(res)
    named = styles(res)
    resources = {}
    for items in named.values():
        for resource in items.values():
            for folder in ("anim", "animator"):
                if isinstance(resource, str) and resource.startswith(f"@android:{folder}/"):
                    resources[resource] = effect(elements(res / folder / (resource.split("/")[1] + ".xml")), numbers)
    rules = {
        "schemaVersion": 1,
        "description": "The window animation styles of Android's themes and the animation and animator resources they name, as elements with their attributes: `effect` facts for view animations, and `objectAnimator` sets that the motion converter reads as animators. Written by scripts/platforms/android_windows.py from the platform resources that layoutlib ships.",
        "sources": {"styles": "https://android.googlesource.com/platform/frameworks/base/+/main/core/res/res/values/styles.xml", "anim": "https://android.googlesource.com/platform/frameworks/base/+/main/core/res/res/anim/"},
        "styles": named,
        "resources": resources,
    }
    lines = [f'    {json.dumps(name)}: {json.dumps(fact)}' for name, fact in resources.items()]
    head = json.dumps({key: rules[key] for key in ("schemaVersion", "description", "sources", "styles")}, indent=2)[:-2]
    OUT.write_text(head + ',\n  "resources": {\n' + ",\n".join(lines) + "\n  }\n}\n")


if __name__ == "__main__":
    main(sys.argv[1])
