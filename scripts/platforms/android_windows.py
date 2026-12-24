"""Writes rules/input/android-windows.v1.json from the resources of the Android platform that
layoutlib ships (scripts/platforms/android-host/setup.sh): the window animation styles that the
framework's themes name, the transition items of the themes and the transition resources, and the animation and animator resources those styles name, as elements
with their attributes for the motion converter. Run with the folder of the resources:

    python3 -I scripts/platforms/android_windows.py target/android-host/platform/res
"""
import json
import sys
from pathlib import Path
from xml.parsers import expat

THEMES = ["Theme", "Theme.Material", "Theme.Material.Light", "Theme.DeviceDefault", "Theme.DeviceDefault.Light", "Theme.InputMethod", "Theme.Material.InputMethod", "Theme.DeviceDefault.InputMethod"]
TRANSITION_ITEMS = ["windowActivityTransitions", "windowContentTransitions", "windowContentTransitionManager", "windowEnterTransition", "windowExitTransition", "windowReturnTransition", "windowReenterTransition", "windowSharedElementEnterTransition", "windowSharedElementExitTransition", "windowSharedElementReturnTransition", "windowSharedElementReenterTransition", "windowAllowEnterTransitionOverlap", "windowAllowReturnTransitionOverlap", "windowSharedElementsUseOverlay", "windowTransitionBackgroundFadeDuration", "imeExtractEnterAnimation", "imeExtractExitAnimation"]
POPUP_STYLES = ["popupWindowStyle", "listPopupWindowStyle", "popupMenuStyle", "contextPopupMenuStyle", "dropDownSpinnerStyle", "autoCompleteTextViewStyle"]
POPUP_ITEMS = ["popupEnterTransition", "popupExitTransition", "popupElevation", "popupAnimationStyle"]
STYLES = ["Animation.Activity", "Animation.Dialog", "Animation.Toast", "Animation.InputMethod", "Animation.Translucent", "Animation.DropDownDown", "Animation.DropDownUp"]
# The animation whose duration and interpolator the window manager takes to move a window whose
# frame moves (WindowState.MoveAnimationSpec).
MOVES = ["@android:anim/window_move_from_decor"]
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
    if raw.startswith(("@interpolator/", "@anim/", "@animator/", "@transition/")):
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
    if "class" in attributes:
        fact["class"] = attributes["class"]
    if children:
        fact["children"] = [effect(child, numbers) for child in children]
    return fact


def styles(res):
    """The items of the window animation styles."""
    _, _, children, _ = elements(res / "values/styles.xml")
    return {node[1]["name"]: {item[1]["name"]: value(item[3].strip(), {}) for item in node[2] if item[0] == "item"} for node in children if node[0] == "style" and node[1]["name"] in STYLES}


def themes(res):
    """The transition items of the framework's themes and the extract animations of its input
    method themes, with those of their parents: a theme without `parent` has the one its dotted
    name gives."""
    found = {}
    for path in sorted((res / "values").glob("themes*.xml")):
        for node in elements(path)[2]:
            if node[0] == "style":
                found[node[1]["name"]] = node

    def items(name):
        node = found[name]
        parent = node[1].get("parent", name.rpartition(".")[0])
        own = {item[1]["name"]: value(item[3].strip(), {}) for item in node[2] if item[0] == "item" and item[1]["name"] in TRANSITION_ITEMS}
        return {**(items(parent.removeprefix("@android:style/").removeprefix("@style/")) if parent else {}), **own}

    return {name: items(name) for name in THEMES}


def dimensions(res):
    """The dimensions of the platform in dp, by name."""
    found = {}
    for path in sorted((res / "values").glob("dimens*.xml")):
        for node in elements(path)[2]:
            if node[0] == "dimen" and node[3].strip().endswith(("dp", "dip")):
                number = float(node[3].strip().removesuffix("dip").removesuffix("dp"))
                found[node[1]["name"]] = int(number) if number.is_integer() else number
    return found


def popups(res):
    """The popup items of the styles that each theme names for its kinds of popup, with those of
    their parents: a style without `parent` has the one its dotted name gives."""
    found = {}
    for pattern in ("themes*.xml", "styles*.xml"):
        for path in sorted((res / "values").glob(pattern)):
            for node in elements(path)[2]:
                if node[0] == "style":
                    found[node[1]["name"]] = node
    sizes = dimensions(res)

    def items(name, keys):
        node = found[name]
        parent = node[1].get("parent", name.rpartition(".")[0]).removeprefix("@android:style/").removeprefix("@style/")
        own = {item[1]["name"]: item[3].strip() for item in node[2] if item[0] == "item" and item[1]["name"] in keys}
        return {**(items(parent, keys) if parent in found else {}), **own}

    def popup(theme, attribute):
        named = items(theme, POPUP_STYLES)
        raw = named.get(attribute)
        while raw and raw.startswith("?"):
            raw = named.get(raw.removeprefix("?android:").removeprefix("?").removeprefix("attr/"))
        if not raw:
            return None
        given = items(raw.removeprefix("@android:style/").removeprefix("@style/"), POPUP_ITEMS)
        return {key: sizes[raw.removeprefix("@dimen/")] if raw.startswith("@dimen/") else value(raw, {}) for key, raw in given.items()}

    return {theme: {attribute: style for attribute in POPUP_STYLES if (style := popup(theme, attribute)) is not None} for theme in THEMES}


def main(res):
    res = Path(res)
    numbers = integers(res)
    named = styles(res)
    resources = {}
    themed = themes(res)
    for items in [*named.values(), *themed.values(), dict(enumerate(MOVES))]:
        for resource in items.values():
            for folder in ("anim", "animator"):
                if isinstance(resource, str) and resource.startswith(f"@android:{folder}/"):
                    resources[resource] = effect(elements(res / folder / (resource.split("/")[1] + ".xml")), numbers)
    transitions = {f"@android:transition/{path.stem}": effect(elements(path), numbers) for path in sorted((res / "transition").glob("*.xml"))}
    rules = {
        "schemaVersion": 1,
        "description": "The window animation styles of Android's themes and the animation and animator resources they name (and the one that moves a window, `window_move_from_decor`), as elements with their attributes: `effect` facts for view animations, and `objectAnimator` sets that the motion converter reads as animators. `themes` has the transition items of the framework's themes and the extract animations of its input method themes, with those of their parents, `popups` the popup items of the styles that each theme names for its kinds of popup (elevations in dp), and `transitions` the transition resources. Written by scripts/platforms/android_windows.py from the platform resources that layoutlib ships.",
        "sources": {"styles": "https://android.googlesource.com/platform/frameworks/base/+/main/core/res/res/values/styles.xml", "anim": "https://android.googlesource.com/platform/frameworks/base/+/main/core/res/res/anim/", "themes": "https://android.googlesource.com/platform/frameworks/base/+/main/core/res/res/values/themes_material.xml", "popups": "https://android.googlesource.com/platform/frameworks/base/+/main/core/res/res/values/styles_material.xml", "transition": "https://android.googlesource.com/platform/frameworks/base/+/main/core/res/res/transition/"},
        "themes": themed,
        "popups": popups(res),
        "styles": named,
        "resources": resources,
        "transitions": transitions,
    }
    lines = [f'    {json.dumps(name)}: {json.dumps(fact)}' for name, fact in resources.items()]
    head = json.dumps({key: rules[key] for key in ("schemaVersion", "description", "sources", "themes", "popups", "styles")}, indent=2)[:-2]
    moves = [f'    {json.dumps(name)}: {json.dumps(fact)}' for name, fact in transitions.items()]
    OUT.write_text(head + ',\n  "resources": {\n' + ",\n".join(lines) + '\n  },\n  "transitions": {\n' + ",\n".join(moves) + "\n  }\n}\n")


if __name__ == "__main__":
    main(sys.argv[1])
