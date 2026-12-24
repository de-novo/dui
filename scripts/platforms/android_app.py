"""The resources of a small Android application as JSON: values, and files as trees of elements."""
import json
import sys
from pathlib import Path
from xml.etree import ElementTree

ANDROID = "{http://schemas.android.com/apk/res/android}"


def tree(element):
    attributes = {name.removeprefix(ANDROID): raw for name, raw in element.attrib.items()}
    return {"tag": element.tag, "attributes": attributes, "children": [tree(one) for one in element]}


def values(file):
    """`<color name="x">#fff</color>` and `<array name="x"><item>…</item></array>`."""
    for one in ElementTree.parse(file).getroot():
        items = [item.text for item in one]
        kind = "array" if one.tag.endswith("array") else one.tag
        yield f"{kind}/{one.attrib['name']}", items or one.text


def resources(root):
    found = {}
    for file in sorted(root.glob("*/*.xml")):
        kind = file.parent.name
        if kind == "values":
            found.update(values(file))
        elif kind != "layout":
            path = file.relative_to(root).as_posix()
            found[f"{kind}/{file.stem}"] = {"path": path, **tree(ElementTree.parse(file).getroot())}
    return found


if __name__ == "__main__":
    json.dump(resources(Path(sys.argv[1])), sys.stdout)
