"""Public documentation and QML tooling metadata. No import of installed toolkits."""
from collections import Counter
import io
import re
from xml.etree import ElementTree as xml
from zipfile import ZipFile

from . import fact


def winui(data):
    with ZipFile(io.BytesIO(data)) as archive:
        name, = [p for p in archive.namelist() if p.endswith("/Microsoft.WinUI.xml")]
        root = xml.fromstring(archive.read(name))
    members = {item.attrib["name"]: item for item in root.findall("members/member")}
    if len(members) != len(root.findall("members/member")):
        raise ValueError("Ambiguous WinUI documentation member")
    for member, item in members.items():
        code, path = member.split(":", 1)
        if not path.startswith(("Microsoft.UI.Xaml.", "Microsoft.UI.Text.")):
            continue
        kind = {"P": "property", "T": "type", "E": "event", "M": "method", "F": "field"}[code]
        details = {}
        if code == "P":
            summary = "".join(item.findtext("summary", "").split()).lower()
            # Record what the docs confirm. No setter claim from a "Gets" sentence.
            if summary.startswith(("getsorsets", "setsorgets")):
                details["access"] = "get/set"
            descriptions = item.findall("returns//see")
            details["typeLinks"] = [d.get("cref") for d in descriptions if d.get("cref")]
            # A suffix alone does not establish a dependency property. Some
            # members have a corresponding name but no useful XML documentation.
            description = " ".join("".join(item.itertext()).lower().split())
            if path.endswith("Property") and member[:-8] in members:
                if re.search(r"\b(?:identifies|identifier)\b", description):
                    kind = "identifier"
                    details["pairedProperty"] = path[:-8]
                else:
                    details["unverifiedPair"] = path[:-8]
        # Preserve the signature when methods are overloaded. The SDK's XML ID is stable.
        yield fact("winui-" + kind, path.partition("(")[0], name + "#" + member, **details)


def qml_scalar(block, name):
    match = re.search(r'\b' + name + r':\s*(?:"([^"\n]*)"|(\d+|true|false)\b)', block)
    return (match[1] or match[2]) if match else None


def qml_array(block, name):
    matched = re.search(r"\b" + name + r":\s*\[([^\]]+)\]", block)
    return re.findall(r'"([^"]+)"', matched[1]) if matched else []


def qml_file(path, content):
    # qmltyperegistrar emits children indented by four spaces per level.
    # The strict totals below catch edits to the generator's record layout.
    seen = Counter()
    for component in re.finditer(r"^    Component \{([^{}\n]*|.*?^    )\}$", content, re.S | re.M):
        seen["Component"] += 1
        preamble = re.split(r"^        \w+ \{", component[1], maxsplit=1, flags=re.M)[0]
        owner = qml_scalar(preamble, "name")
        if not owner:
            raise ValueError("Missing QML type in " + path)
        exports = qml_array(preamble, "exports")
        attrs = {"exports": exports, "prototype": qml_scalar(preamble, "prototype"),
                 "attachedType": qml_scalar(preamble, "attachedType")}
        pos = content.count("\n", 0, component.start()) + 1
        yield fact("qml-type", owner, f"{path}#L{pos}", **attrs)
        for child in re.finditer(r"^        (Enum|Property) \{([^{}]*)\}", component[1], re.S | re.M):
            seen[child[1]] += 1
            line = pos + component[1].count("\n", 0, child.start())
            raw = child[2]
            name = qml_scalar(raw, "name")
            if not name:
                raise ValueError(f"Missing QML member at {path}#L{line}")
            details = {key: v for key in (
                "type", "revision", "isReadonly", "isList", "isPointer", "read", "write", "reset",
                "isRequired", "isFinal", "isFlag", "alias", "index",
            ) if (v := qml_scalar(raw, key)) is not None}
            if child[1] == "Enum":
                details["values"] = qml_array(raw, "values")
            else:
                details["receivers"] = sorted({e.partition(" ")[0] for e in exports})
            yield fact("qml-" + child[1].lower(), f"{owner}.{name}", f"{path}#L{line}", **details)
    expected = Counter(re.findall(r"^\s*(Component|Property|Enum)\s*\{", content, re.M))
    if expected != seen:
        raise ValueError(f"Unparsed QML data in {path}: {expected - seen}")


def qt(data):
    with ZipFile(io.BytesIO(data)) as archive:
        for path in sorted(archive.namelist()):
            if path.startswith("PySide6/Qt/qml/QtQuick/") and path.endswith(".qmltypes"):
                yield from qml_file(path, archive.read(path).decode())


def gtk(data):
    ns = "{http://www.gtk.org/introspection/core/1.0}"
    namespace = xml.fromstring(data).find(ns + "namespace")
    if namespace is None or namespace.get("name") != "Gtk" or namespace.get("version") != "4.0":
        raise ValueError("Unexpected GTK namespace")
    for t in namespace:
        category = t.tag.removeprefix(ns)
        if category not in ("class", "interface", "enumeration", "bitfield"):
            continue
        owner = t.attrib["name"]
        for member in t:
            kind = member.tag.removeprefix(ns)
            if kind not in ("member", "property"):
                continue
            name = owner + "." + member.attrib["name"]
            fields = {key: member.attrib[key] for key in (
                "readable", "writable", "construct", "construct-only", "version", "deprecated",
                "value", "setter", "getter", "default-value", "introspectable",
            ) if key in member.attrib}
            value = member.find(ns + "type")
            if value is not None and value.get("name"):
                fields["type"] = value.get("name")
            if t.get("parent"):
                fields["prototype"] = t.get("parent")
            yield fact("gir-" + kind, name, category + "/" + name, **fields)
