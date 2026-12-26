"""Build an offline API inventory from explicit reference snapshots, never demo usage."""
import argparse
import csv
import hashlib
import html
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent

DART_LIBRARIES = {
    "widgets", "material", "cupertino", "rendering", "painting", "animation",
    "gestures", "services", "foundation", "scheduler", "semantics", "dart-ui", "physics",
}


def inherited_properties(name, text):
    # Dartdoc indexes the declaring class. Subclass pages link back to its declaration.
    owners = re.findall(r"<title>(\w+) class - (\w+) library - Dart API</title>", text)
    if len(owners) != 1 or name != f"flutter-{owners[0][0]}.html":
        raise ValueError("Unexpected Dart receiver in " + name)
    receiver, library = owners[0]
    pattern = (r'<dt id="(\w+)" class="property inherited">\s*'
               r'<span class="name"><a href="([^"]+)">\1</a>')
    for member, href in re.findall(pattern, text):
        if href.partition("/")[0] in DART_LIBRARIES:
            yield "Flutter", "dartdoc-inherited", f"{library}.{receiver}.{member}", href


def check_inheritance(rows):
    index, inherited, declared = {}, {}, set()
    for platform, kind, path, href, *_ in rows:
        if platform != "Flutter":
            continue
        if kind == "dartdoc-inherited":
            inherited.setdefault(path, set()).add(href)
        else:
            index.setdefault(href, set()).add((path, kind))
            declared.add(path)
    for path, links in inherited.items():
        owner, _, member = path.rpartition(".")
        page = owner.replace(".", "/") + "-class.html"
        if index.get(page) != {(owner, "dartdoc-3")} or len(links) != 1 or path in declared:
            raise ValueError("Missing receiver or ambiguous inheritance for " + path)
        href, = links
        declaration = href.removesuffix(".html").replace("/", ".")
        if (not declaration.endswith("." + member) or declaration == path or
                index.get(href) != {(declaration, "dartdoc-16")}):
            raise ValueError(f"Stale inherited property {path} -> {href}")


def extract(name, text):
    """Yield (platform, kind, qualified path, declaration identity)."""
    if name in ("html.json", "mathml-core.json"):
        for item in json.loads(text)["elements"]:
            yield "Web", "element", name[:-5] + "." + item["name"], item["href"]
    elif name == "svg.html":
        for url, tag in re.findall(r'class="element-name">‘<a href="([^"]+)"><span>([^<]+)</span>', text):
            yield "Web", "element", "svg." + tag, url
    elif name == "android.html":
        for attr in re.findall(r'<h3 class="api-name" id="(\w+)"', text):
            yield "Android", "attribute", "R.attr." + attr, ""
    elif name == "android-text-view.html":
        owners = re.findall(r'<meta itemprop="name" content="([\w.]+)"', text)
        if owners != ["android.widget.TextView"]:
            raise ValueError("Unexpected Android owner in " + name)
        for signature, method in re.findall(r'<h3 class="api-name" id="((\w+)\([^"]*\))"', text):
            yield "Android", "method", owners[0] + "." + method, signature
    elif name == "material3-accessors.csv":
        for owner, prop, getter in csv.reader(text.splitlines()):
            if getter != "get" + prop + "()" or not owner.endswith("Kt"):
                raise ValueError("Stale Kotlin accessor for " + owner + "." + prop)
            yield "Compose", "kotlin-property", owner + "." + prop, getter
    elif name == "widgets.html":
        for widget in re.findall(r'href="/reference/android/widget/(\w+)"', text):
            yield "Android", "type", "android.widget." + widget, ""
    elif name.startswith("compose"):
        package = owner = None
        for line in text.splitlines():
            if line.startswith("package "):
                package, owner = line.split()[-2], None
            if match := re.match(r"  \S.*?\b(?:class|interface|object|enum) ([\w.]+)", line):
                owner = package + "." + match[1]
                yield "Compose", "type", owner, ""
            elif owner and line.startswith("    property "):
                yield "Compose", "property", owner + "." + line.rstrip(";").split()[-1], ""
            elif owner and line.startswith(("    method ", "    ctor ", "    field ")):
                clean = re.sub(r"@[\w.]+(?:\([^)]*\))?", "", line)
                kind = line.split()[0]
                if kind == "field":
                    member = clean.split("=")[0].strip().rstrip(";").split()[-1]
                elif match := re.search(r" ([\w$.-]+)\(", clean):
                    member = match[1]
                else:
                    continue
                if "receiver androidx.compose.ui.Modifier" in line:
                    kind = "modifier"
                # Keep overloads distinct without distributing declarations.
                yield "Compose", kind, owner + "." + member, hashlib.sha256(line.encode()).hexdigest()
    elif name == "flutter.json":
        for item in json.loads(text):
            if item["href"].split("/")[0] in DART_LIBRARIES:
                yield "Flutter", "dartdoc-" + str(item["kind"]), item["qualifiedName"], item["href"]
    elif name.startswith("flutter-") and name.endswith(".html"):
        yield from inherited_properties(name, text)
    elif name == "gtk.json":
        for item in json.loads(text)["symbols"]:
            path = ".".join(filter(None, (item.get("type_name"), item["name"])))
            yield "GTK", item["type"], path, ""
    elif name == "gtk.html":
        for raw in re.findall(r"<tr>\s*<td[^>]*>(.*?)</td>", text, re.S):
            prop = html.unescape(re.sub("<[^>]+>", "", raw)).strip()
            if re.fullmatch("[-a-z0-9]+", prop):
                yield "GTK", "css", "Gtk." + prop, ""
    elif name in ("rn.js", "transform.js"):
        for owner, body in re.findall(r"type (\w+Style\w*) = Readonly<\{(.*?)^\}>;", text, re.M | re.S):
            if "DangerouslyImprecise" in owner:
                continue
            group = "TextStyle" if "TextStyle" in owner else "ImageStyle" if "ImageStyle" in owner else "ViewStyle"
            for field in re.findall(r"^  (\w+)\?:", body, re.M):
                yield "ReactNative", "field", group + "." + field, owner
    elif name == "style.rs":
        for owner in ("Style", "TextStyle"):
            body = text.split("pub struct " + owner + " {")[1].split("\n}")[0]
            for field in re.findall(r"^    pub (\w+):", body, re.M):
                yield "GPUI", "field", owner + "." + field, ""
    elif name == "qt.html":
        for tag in re.findall(r'href="qml-qtquick-[^"]+.html"[^>]*>(\w+)</a>', text):
            yield "Qt", "type", "QtQuick." + tag, ""
    elif name == "qt-item.html":
        for field in re.findall(r'id="([\w.]+)-prop"', text):
            yield "Qt", "property", "Item." + field, ""
    elif name in ("win.html", "win-element.html"):
        scope = "controls" if name == "win.html" else "uielement"
        pattern = rf'href="microsoft\.ui\.xaml\.{scope}\.([\w-]+)\?[^"]*"[^>]*>(\w+)</a>'
        for ident, label in re.findall(pattern, text):
            if label.lower() == ident:
                prefix = "Controls." if scope == "controls" else "UIElement."
                yield "WinUI", "type" if scope == "controls" else "member", prefix + label, ""
    elif name.endswith(".csv"):
        sdk, module = name[:-4].removesuffix("-symbols").split("-")
        if sdk not in ("macosx", "iphonesimulator"):
            raise ValueError("Unknown Apple SDK in " + name)
        for kind, path, usr in csv.reader(text.splitlines()):
            yield "iOS" if sdk == "iphonesimulator" else "macOS", kind, module + "." + path, usr
    else:
        raise ValueError(name)


def web_inputs():
    matrix = json.loads((ROOT / "rules/support-matrix.v1.json").read_text())
    css = json.loads((ROOT / "crates/dui-css/rules/css-property-values.v1.json").read_text())["properties"]
    measured = json.loads((ROOT / "rules/browser-chromium-support.v1.json").read_text())["properties"]
    index = {}
    for row in matrix["modelProperties"]:
        for name in row["effectiveChromeCssInputNames"]:
            index.setdefault(name, set()).add(row["property"])
    if measured.keys() - index.keys() != {g["cssProperty"] for g in matrix["styleGaps"]}:
        raise ValueError("Stale CSS support matrix")
    for name in css.keys() | measured.keys():
        source = "+".join(k for k, data in (("webref", css), ("chromium", measured)) if name in data)
        yield ("Web", "css", name, css.get(name, {}).get("href", ""), source,
               ",".join(sorted(index.get(name, []))) or ("unmapped" if name in measured else "unchecked"))


def properties(binding):
    """Explicit destinations in registry order, then the remaining matrix routes."""
    names = []
    for write in [*binding.get("writes", [binding]), *filter(None, [binding.get("list")])]:
        # A write whose property another input chooses, such as an extent along the scroll axis.
        chosen = [case for case in write.get("by", {}).get("cases", {}).values() if case]
        for form in chosen or [write]:
            name = form.get("property", write.get("property"))
            if name:
                names.append(name)
        # Properties that a group of parts sets besides the first one.
        names += write.get("also", [])
    return list(dict.fromkeys([*names, *binding.get("matrixProperties", [])]))


def linked_bindings(bindings, rows):
    """Use the Rust matrix for conditional, mirrored and spelling-specific writes."""
    routes = {name: [] for name in bindings}
    for row in rows:
        for platform, inputs in row["sourceInputs"].items():
            if platform != "Web":
                for name in inputs:
                    routes[name].append(row["property"])
    for name, binding in bindings.items():
        missing = set(properties(binding)) - set(routes[name])
        if missing:
            raise ValueError(f"Stale native support matrix for {name}: {sorted(missing)}")
    # Two aliases of the same definition may have different directAlso destinations.
    return {name: dict(binding, matrixProperties=routes[name]) for name, binding in bindings.items()}


INPUT_FILES = sorted((ROOT / "rules/input/native-inputs").glob("*.json"))


VALUE_FILES = sorted((ROOT / "rules/input/native-values").glob("*.json"))


def sdk_values():
    # Font traits and metrics are measurements, not API names. Still hash both files.
    measurements = {"apple-font-traits.v1.json", "apple-system-font.v1.json"}
    return native_values([json.loads(f.read_text()) for f in VALUE_FILES if f.name not in measurements])


def through_families(name, families, known):
    """The first known name of the same member among the types that share their members."""
    seen = [name]
    for candidate in seen:
        if known(candidate):
            return candidate
        seen += [home + "." + candidate[len(kind) + 1:] for kind, home in families
                 if candidate.startswith(kind + ".") and home + "." + candidate[len(kind) + 1:] not in seen]
    return name


def shared_types(files):
    """`(type, type that defines its members)`, the most specific type first."""
    pairs = [(kind, family["from"]) for file in files for family in file.get("families", [])
             for kind in family["types"]]
    return sorted(pairs, key=lambda pair: -len(pair[0]))


def native_values(files):
    """The names of SDK values that the converter resolves inside a fact."""
    names = set()
    for file in files:
        if isinstance(file["platforms"], dict):  # Values read from the running system.
            for platform, table in file["platforms"].items():
                names.update(platform + "/" + re.sub(r"\[\d+\]$", "", path)
                             for path in [*table["colors"], *(name for name, number in table["numbers"].items()
                                          # The other numbers stand for a platform choice.
                                          if 1e-6 < number < 1e6)])
            continue
        for group in file["platforms"]:
            if "platform" in group:  # Values listed under the input that takes them.
                names.update(group["platform"] + "/" + path for item in group["values"] for path in item["values"])
                names.update(group["platform"] + "/" + path for path in group.get("calls", {}))
                continue
            paths = [case["type"] + "." + name for case in group.get("cases", []) for name in case["names"]]
            for item in [*group.get("constants", []), *group.get("makers", [])]:
                paths += [*item.get("inputs", []), *item.get("values", {}), *item.get("each", {})]
            paths += group.get("same", {})
            names.update(platform + "/" + path for platform in group["platforms"] for path in paths)
    return names


def canonical(platform, path):
    """The declared name of an input. The Kotlin compiler adds a hash to a function that takes
    an inline class such as `Dp`, and `$default` to the one that fills in default arguments."""
    return re.sub(r"(-[A-Za-z0-9_-]{7})?(\$default)?$", "", path) if platform == "Compose" else path


def generic_inputs(registry, files):
    """Inputs marked `generic`: names of the documentation that the SDK data does not list."""
    names = {entry["input"] for entry in registry["entries"] if entry.get("generic")}
    for file in files:
        for group in file["platforms"]:
            for item in [*group.get("aliases", []), *group.get("bundles", [])]:
                if item.get("generic"):
                    names.update(group["platform"] + "/" + path for path in item["inputs"])
    return names


def native_inputs(registry, files):
    """Every native input with its defining entry, and every assessed gap with its reason.

    An alias converts by the entry it names. A bundle is a value object whose members are
    inputs of their own, so it writes no property itself.
    """
    bindings = {}
    assessed = {}

    def add(target, name, value):
        if name in bindings or name in assessed:
            raise ValueError("Duplicate native input " + name)
        target[name] = value

    for entry in registry["entries"]:
        add(bindings, entry["input"], entry)
    for entry in registry.get("unconverted", []):
        add(assessed, entry["input"], entry["reason"])
    for file in files:
        for group in file["platforms"]:
            platform = group["platform"] + "/"
            for alias in group.get("aliases", []):
                home = alias.get("from", group["platform"]) + "/" + alias["as"]
                defining = bindings.get(home)
                if defining is None or defining.get("input") != home:
                    raise ValueError("Unknown defining input " + alias["as"])
                for path in alias["inputs"]:
                    add(bindings, platform + path, defining)
            for bundle in group.get("bundles", []):
                for path in bundle["inputs"]:
                    add(bindings, platform + path, {"bundle": bundle["of"], "writes": []})
            for gap in group.get("unconverted", []):
                for path in gap["inputs"]:
                    add(assessed, platform + path, gap["reason"])
    return bindings, assessed


def build(directory, sources, bindings, assessed=None, values=(), families=()):
    rows = set(web_inputs())
    hashes = {}
    kotlin_sources = set()
    for name in sources:
        data = (directory / name).read_bytes()
        hashes[name] = hashlib.sha256(data).hexdigest()
        if name == "material3.html":
            # Package docs tie Kotlin names to source files, not JVM class names.
            kotlin_sources = set(re.findall(r'href="https://cs\.android\.com/search\?q=file:([\w/]+)\.kt\+symbol:(\w+)"',
                                             data.decode()))
            if not kotlin_sources:
                raise ValueError("Missing Kotlin source links")
            continue
        found = False
        for platform, kind, path, identity in extract(name, data.decode()):
            found = True
            full = platform + "/" + canonical(platform, path)
            known = through_families(full, families, lambda n: n in bindings or n in (assessed or {}))
            binding = bindings.get(known)
            reason = (assessed or {}).get(known)
            value = through_families(full, families, lambda n: n in values) in values
            # An entry may only accept constants that draw nothing, such as a rectangle shape.
            status = (("converter:" + ",".join(properties(binding)) if properties(binding)
                       else "converter-bundle" if "bundle" in binding else "converter-inert") if binding
                      else "converter-value" if value
                      else "unconverted:" + reason if reason else "unchecked")
            rows.add((platform, kind, path, identity, name, status))
        if not found:
            raise ValueError("No API records in " + name)
    check_inheritance(rows)
    for _, kind, path, *_ in rows:
        if kind == "kotlin-property":
            facade, _, prop = path.rpartition(".")
            if (facade.removesuffix("Kt").replace(".", "/"), prop) not in kotlin_sources:
                raise ValueError("No matching documented Kotlin source for " + path)
    return sorted(rows), hashes


def candidate_id(row):
    key = json.dumps(row[:5], ensure_ascii=False).encode()
    return "api-" + hashlib.sha256(key).hexdigest()[:20]


def write_crosswalk(output, rows, concepts, bindings, families=()):
    """Preserve many-to-many edges separately from the per-concept overview."""
    platforms = sorted({r[0] for r in rows})
    renderers = sorted({k for c in concepts.values() for k in c["renderers"]})
    inputs = {name: {} for name in concepts}
    edges = []
    for row in rows:
        platform, kind, path, identity, source, mapping = row
        if mapping in ("unchecked", "unmapped", "converter-inert", "converter-bundle", "converter-value") or mapping.startswith("unconverted:"):
            continue
        for name in mapping.removeprefix("converter:").split(","):
            if platform == "Web":
                direct = path in concepts[name]["directChromeCssInputNames"]
                relation, grammar = ("direct" if direct else "effective"), ""
            else:
                binding = bindings[through_families(platform + "/" + canonical(platform, path), families, bindings.__contains__)]
                if name not in properties(binding):
                    raise ValueError("Stale binding for " + path)
                relation, grammar = "offline-converter", binding.get("kind", "compound")
            edges.append([name, platform, path, relation, grammar, kind, identity, source,
                          candidate_id(row)])
            inputs[name].setdefault(platform, set()).add(path)
    with (output / "concept-inputs.csv").open("w", newline="", encoding="utf-8-sig") as file:
        writer = csv.writer(file)
        writer.writerow(["property", "platform", "path", "relation", "valueKind", "kind",
                         "identity", "source", "candidateId"])
        writer.writerows(sorted(edges))
    with (output / "concepts.csv").open("w", newline="", encoding="utf-8-sig") as file:
        writer = csv.writer(file)
        writer.writerow(["property", *["input/" + p for p in platforms],
                         *["renderer/" + r for r in renderers]])
        for name, concept in concepts.items():
            cells = []
            for renderer in renderers:
                proofs = concept["renderers"].get(renderer)
                cells.append(f"{proofs['supported']}/{proofs['total']}"
                             if proofs and proofs["total"] else "")
            writer.writerow([name, *["\n".join(sorted(inputs[name].get(p, ())))
                                     for p in platforms], *cells])


def generate(snapshots, output):
    sources = json.loads((HERE / "sources.json").read_text())
    registry = json.loads((ROOT / "rules/input/native.v1.json").read_text())
    inputs = [json.loads(f.read_text()) for f in INPUT_FILES]
    bindings, assessed = native_inputs(registry, inputs)
    matrix = json.loads((ROOT / "rules/support-matrix.v1.json").read_text())
    bindings = linked_bindings(bindings, matrix["modelProperties"])
    families = shared_types(inputs)
    values = sdk_values()
    rows, hashes = build(snapshots, sources, bindings, assessed, values, families)
    missing = (bindings.keys() | assessed.keys()) - {r[0] + "/" + canonical(r[0], r[2]) for r in rows}
    missing -= generic_inputs(registry, inputs)
    # Keep diagnostic files out of the normal output when the SDK index is incomplete.
    if missing:
        output = output / "incomplete"
    output.mkdir(parents=True, exist_ok=True)
    concepts = {row["property"]: row for row in matrix["modelProperties"]}
    write_crosswalk(output, rows, concepts, bindings, families)
    with (output / "catalog.csv").open("w", newline="", encoding="utf-8-sig") as file:
        writer = csv.writer(file)
        writer.writerow(["platform", "kind", "path", "identity", "source", "inputMapping"])
        writer.writerows(rows)
    with (output / "bindings.csv").open("w", newline="", encoding="utf-8-sig") as file:
        writer = csv.writer(file)
        platforms = sorted({p for row in concepts.values() for p in row["renderers"]})
        writer.writerow(["input", "valueKind", "property", "affectsGeometry", *platforms])
        for name, binding in sorted(bindings.items()):
            for prop in properties(binding):
                row = concepts[prop]
                renderers = row["renderers"]
                cells = []
                for platform in platforms:
                    cell = renderers.get(platform)
                    cells.append(f"{cell['supported']}/{cell['total']}" if cell and cell["total"] else "")
                writer.writerow([name, binding.get("kind", "compound"), prop, row["affectsGeometry"],
                                 *cells])
    for file in ("rules/input/native.v1.json",
                 *(str(f.relative_to(ROOT)) for f in [*INPUT_FILES, *VALUE_FILES]), "rules/support-matrix.v1.json",
                 "rules/browser-chromium-support.v1.json", "crates/dui-css/rules/css-property-values.v1.json"):
        sources[file] = "repo:" + file
        hashes[file] = hashlib.sha256((ROOT / file).read_bytes()).hexdigest()
    (output / "sources.json").write_text(json.dumps({
        name: {"source": sources[name], "sha256": digest} for name, digest in hashes.items()
    }, indent=2, sort_keys=True) + "\n")
    if missing:
        (output / "missing.txt").write_text("".join(name + "\n" for name in sorted(missing)))
        raise ValueError("Bindings missing from SDK snapshots: " + str(sorted(missing)))
    print(len(rows), "records,", len(bindings), "native bindings,", len(assessed), "assessed gaps")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("snapshots", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    generate(args.snapshots, args.output)
