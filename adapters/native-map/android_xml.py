"""Extract literal Android layout facts with byte-exact provenance. No resource lookup."""
import argparse
import json
import math
import re
import sys
from pathlib import Path
from xml.parsers import expat

ANDROID = "http://schemas.android.com/apk/res/android"
ATTRIBUTE = re.compile(rb"""([^\s=/>]+)\s*=\s*(?:"[^"]*"|'[^']*')""")
NUMBER = r"[+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)"


# A theme attribute: `?android:attr/colorAccent`, `?attr/colorPrimary` or `?colorPrimary`.
THEME = re.compile(r"\?(?:android:|[\w.]+:)?(?:attr/)?(\w+)")
# Kinds that read flag names, tags or feature strings as they are written.
TEXT_KINDS = {"family", "viewGravity", "layoutGravity", "inputType", "anyFlag", "orientation",
              "fontSettings", "composeLocale", "edgeLines"}
# The attributes that give a view its text. Only a `TextView` has them.
WORDS = {"text", "hint"}
# Kinds for which `@null` means that nothing is drawn.
EMPTY_KINDS = {"androidDrawable", "divider"}


def named(raw, writes):
    """A constant one of the writes lists. The order of flags such as `italic|bold` is free."""
    flags = sorted(raw.split("|"))
    for write in writes:
        for name in write.get("values", {}):
            if name == raw or (len(flags) > 1 and sorted(name.split("|")) == flags):
                return name
    return None


def definitions():
    """Attribute name to its registry entry, and the names whose raw text the caller keeps."""
    rules = Path(__file__).resolve().parents[2] / "rules/input"
    registry = json.loads((rules / "native.v1.json").read_text())
    prefix = "Android/R.attr."
    fields = {r["input"][len(prefix):]: r
              for r in registry["entries"] + registry.get("unconverted", [])
              if r["input"].startswith(prefix)}
    # ImageView still reads its own content even though bitmap resources
    # also use the same attribute as a drawable field.
    kept = {"src"}
    data = json.loads((rules / "native-inputs/android.v1.json").read_text())
    for group in data["platforms"]:
        if group["platform"] != "Android":
            continue
        for item in group["aliases"] + group["bundles"] + group["unconverted"]:
            for path in item["inputs"]:
                name = path.removeprefix("R.attr.")
                fields[name] = fields[item["as"].removeprefix("R.attr.")] if "as" in item else {}
                if "as" not in item:
                    kept.add(name)
    return fields, kept


def literal(raw):
    if re.fullmatch(r"#(?:[0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})", raw):
        digits = raw[1:]
        if len(digits) <= 4:
            digits = "".join(c * 2 for c in digits)
        rgba = digits[2:] + digits[:2] if len(digits) == 8 else digits + "ff"
        return {"value": list(bytes.fromhex(rgba))}
    if match := re.fullmatch(f"({NUMBER})(dp|dip|px|sp)?", raw):
        value = float(match[1])
        if not math.isfinite(value):
            return {}
        result = {"value": value}
        if match[2]:
            result["unit"] = "dp" if match[2] == "dip" else match[2]
        return result
    if raw in ("true", "false"):
        return {"value": raw == "true"}
    if match := THEME.fullmatch(raw):
        return {"value": {"api": "R.attr." + match[1]}}
    return {}


def parse(data, file):
    parser = expat.ParserCreate("utf-8", namespace_separator=" ")
    parser.ordered_attributes = True
    elements, stack = [], []

    def reject(*_):
        raise ValueError("DTD declarations are not supported")

    def begin(tag, attrs):
        index = parser.CurrentByteIndex
        cursor = re.compile(rb"<[^\s/>]+").match(data, index).end()
        location = dict(file=file, line=parser.CurrentLineNumber,
                        column=parser.CurrentColumnNumber + 1, start=index, end=cursor)
        # What the class itself says comes from the name of the element.
        opening = dict(syntax="inline", text=data[index:cursor].decode(), location=location)
        item = {"tag": tag, "parent": stack[-1] if stack else None, "facts": [], "attributes": {},
                "literals": {}, "opening": opening}
        stack.append(len(elements))
        elements.append(item)
        # Expat expands namespaces and entities but reports only the tag offset.
        # Pair parsed attributes in order with their exact source spans.
        for name, raw in zip(attrs[::2], attrs[1::2]):
            while True:
                cursor = re.compile(rb"\s*").match(data, cursor).end()
                attr = ATTRIBUTE.match(data, cursor)
                if not attr:
                    raise ValueError("Cannot locate attribute")
                cursor = attr.end()
                if attr[1] != b"xmlns" and not attr[1].startswith(b"xmlns:"):
                    break
            namespace, _, key = name.rpartition(" ")
            if namespace == ANDROID:
                # A framework indicator names a control variant. Keep its API name
                # separate from the drawable fact, whose theme value may be unresolved.
                if key == "checkMark" and raw.startswith("?android:attr/") and (match := THEME.fullmatch(raw)):
                    item["literals"][key] = "R.attr." + match[1]
                else:
                    item["literals"][key] = raw
            if namespace != ANDROID or key not in fields or key in kept:
                item["attributes"][name] = raw
            if namespace != ANDROID or not (key in fields or key in WORDS):
                continue
            prefix = data[index:attr.start()].decode().replace("\r\n", "\n").replace("\r", "\n")
            line = parser.CurrentLineNumber + prefix.count("\n")
            column = len(prefix.rsplit("\n", 1)[-1]) + 1
            if line == parser.CurrentLineNumber:
                column += parser.CurrentColumnNumber
            location = dict(file=file, line=line, column=column, start=attr.start(), end=cursor)
            origin = dict(syntax="inline", text=attr[0].decode(), location=location)
            if key in WORDS:
                item["words"] = origin
            if key not in fields:
                continue
            value = literal(raw)
            if tag == "inset" and key.startswith("inset") and re.fullmatch(f"{NUMBER}%", raw):
                amount = float(raw[:-1])
                if math.isfinite(amount):
                    value = {"value": amount, "unit": "percent"}
            # A registry entry, or each property it writes, lists its named constants.
            # An assessed gap has neither writes nor a kind; the converter reports its reason.
            writes = fields[key].get("writes", [fields[key]])
            kinds = {write.get("kind") for write in writes}
            inert = fields[key].get("noEffect", [])
            constant = named(raw, writes) or (raw if isinstance(inert, list) and raw in inert else None)
            if constant is not None:
                value = {"value": raw == "true" if raw in ("true", "false") else constant}
            elif raw == "@null" and kinds & EMPTY_KINDS:
                value = {"value": None}
            elif kinds & TEXT_KINDS and not raw.startswith(("@", "?")):
                value = {"value": raw}
            if fields[key].get("part") in ("x", "y", "blur"):
                # TextView.shadowDx/Dy/Radius use raw drawing coordinates.
                # XML dimension suffixes are invalid for these float fields.
                if "unit" in value or not isinstance(value.get("value"), float):
                    value = {}
                else:
                    value["unit"] = "px"
            # The owning tag decides SDK defaults that differ by class, such as the tint mode.
            item["facts"].append(dict(platform="Android", path="R.attr." + key, owner=tag,
                                      **value, **{"from": origin}))

    fields, kept = definitions()
    parser.StartDoctypeDeclHandler = reject
    parser.StartElementHandler = begin
    parser.EndElementHandler = lambda _: stack.pop()
    parser.Parse(data, True)
    return elements


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("file", help="Project-relative layout path for provenance")
    args = cli.parse_args()
    print(json.dumps(parse(sys.stdin.buffer.read(), args.file), allow_nan=False))
