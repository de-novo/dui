"""Declaration facts for explicitly delimited style surfaces. No code execution."""
import io
import json
import re
import tarfile

from . import fact, grammar, member


def css(data):
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as package:
        db = json.loads(member(package, "package/css.json"))
    props = {row["name"]: row for row in db["properties"]}
    if len(props) != len(db["properties"]):
        raise ValueError("Ambiguous Webref property definition")
    for name, item in props.items():
        target = item.get("legacyAliasOf")
        if target and (target not in props or "legacyAliasOf" in props[target]):
            raise ValueError("Invalid property alias " + name)
        fields = {key: item[key] for key in (
            "syntax", "initial", "inherited", "appliesTo", "percentages", "animationType",
            "computedValue", "canonicalOrder", "logicalPropertyGroup", "longhands", "styleDeclaration",
            "animatable", "animatableType", "usedValue",
            "resetLonghands", "legacyAliasOf", "media", "extended",
        ) if item.get(key) is not None and item[key] != []}
        fields.update(grammar.production(item))
        yield fact("css-property", name, item["href"], **fields)
    yield from grammar.definitions(db)
    for rule in db["atrules"]:
        for desc in rule.get("descriptors", []):
            yield fact("css-descriptor", rule["name"] + "/" + desc["name"],
                       desc.get("href", rule["href"]), **grammar.production(desc),
                       **{k: desc[k] for k in ("initial", "inherited", "percentages") if k in desc})
    # Keep conditions and generated parts separate from properties.
    for selector in db["selectors"]:
        yield fact("css-selector", selector["name"], selector["href"],
                   **{k: selector[k] for k in ("for", "syntax") if k in selector})


def gtk_sheet(data):
    path = "gtk-4.24.2/docs/reference/gtk/css-properties.md"
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:xz") as package:
        text = member(package, path).decode()
    section = None
    for index, line in enumerate(text.splitlines(), 1):
        if line.startswith("## "):
            section = {"## GTK CSS Properties": "gtk-css", "## Media Queries": "gtk-media"}.get(line)
        if not section or not line.startswith("|"):
            continue
        name, rest = line[1:].split("|", 1)
        name = name.strip()
        if name in ("Property", "Media feature") or name.startswith(":--"):
            continue
        if not re.fullmatch("[-a-z0-9]+", name):
            raise ValueError("Review new GTK CSS row at " + str(index))
        links = re.findall(r"\]\((https?://[^)]+)\)", rest)
        yield fact(section, "Gtk." + name, path + "#L" + str(index), references=links)


def gpui(data):
    text = data.decode()
    owners = {"Style", "TextStyle", "HighlightStyle", "BoxShadow", "GridTemplate",
              "UnderlineStyle", "StrikethroughStyle"}
    for owner in sorted(owners):
        starts = list(re.finditer(r"^pub struct " + owner + r" \{$", text, re.M))
        if len(starts) != 1:
            raise ValueError("Missing or ambiguous GPUI type " + owner)
        first = text.count("\n", 0, starts[0].end()) + 1
        body = text[starts[0].end():].split("\n}", 1)[0]
        guard = None
        for index, line in enumerate(body.splitlines(), first):
            if line.strip().startswith("#[cfg("):
                guard = line.strip()
            if not line.strip().startswith("pub "):
                continue
            match = re.fullmatch(r"    pub (\w+): (.+),", line)
            if not match:
                raise ValueError("Unknown field in GPUI " + owner)
            name, typ = match.groups()
            kind = ("gpui-field" if owner in ("Style", "TextStyle") else
                    "gpui-highlight" if owner == "HighlightStyle" else "gpui-component")
            fields = {"type": typ}
            if guard:
                fields["condition"] = guard
            yield fact(kind, owner + "." + name, "src/style.rs#L" + str(index), **fields)
            guard = None
    for match in re.finditer(r"^pub enum (\w+) \{(.*?)^\}", text, re.M | re.S):
        for variant in re.finditer(r"^    ([A-Z]\w*)\b", match[2], re.M):
            index = text.count("\n", 0, match.start(2) + variant.start()) + 1
            yield fact("gpui-variant", match[1] + "::" + variant[1], "src/style.rs#L" + str(index))


def _flow_members(text, path):
    # This is a syntax inventory of public keys. It does not infer a Flow type.
    block = r"^(?:export )?type (\w+Style\w*) = Readonly<\{(.*?)^\}>;"
    for match in re.finditer(block, text, re.M | re.S):
        owner, body = match.groups()
        if "DangerouslyImprecise" in owner:
            continue
        target = "TextStyle" if "TextStyle" in owner else "ImageStyle" if "ImageStyle" in owner else "ViewStyle"
        edges = re.findall(r"^  \.\.\.(?:\$Exact<)?(\w+)>?,", body, re.M)
        if edges:
            yield fact("rn-composition", target + "/" + owner, path + "#" + owner,
                       includes=edges)
        start = text.count("\n", 0, match.start(2)) + 1
        declarations = re.sub(r"/\*.*?\*/|//[^\n]*", lambda m: "\n" * m[0].count("\n"), body,
                              flags=re.S)
        seen = 0
        for item in re.finditer(r"^  (\w+)\?:([\s\S]*?),\s*?(?=\n  (?:\w+\?:|\.\.\.)|\s*\Z)", declarations, re.M):
            name, syntax = item.groups()
            index = start + declarations.count("\n", 0, item.start())
            if re.search(r"^  \w+\?:", syntax, re.M):
                raise ValueError("Undelimited Flow key in " + owner)
            seen += 1
            marker = body.splitlines()[:index - start]
            adjacent = "\n".join(marker)
            doc = re.search(r"/\*([^*]|\*(?!/))*\*/\s*\Z", adjacent)
            platforms = re.findall(r"@platform\s+(\w+)", doc[0]) if doc else []
            facts = {"syntax": " ".join(syntax.split()), "declaredBy": owner}
            if platforms:
                facts["platforms"] = platforms
            yield fact("rn-field", target + "." + name, path + "#L" + str(index), **facts)
        if seen != len(re.findall(r"^  (?:\+|-)?\w+\??:", declarations, re.M)):
            raise ValueError("Unparsed Flow key in " + owner)


def react_native(data):
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as package:
        root = "package/Libraries/StyleSheet/"
        for part in ("StyleSheetTypes.js", "private/_TransformStyle.js",
                     "private/_StyleSheetTypesOverrides.js"):
            path = root + part
            yield from _flow_members(member(package, path).decode(), path)
