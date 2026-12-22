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
            if item["href"].split("/")[0] in {
                "widgets", "material", "cupertino", "rendering", "painting", "animation",
                "gestures", "services", "foundation", "scheduler", "semantics", "dart-ui", "physics",
            }:
                yield "Flutter", "dartdoc-" + str(item["kind"]), item["qualifiedName"], item["href"]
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
        sdk, module = name[:-4].split("-")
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
    """The model properties one registry entry can write, in registry order."""
    if "writes" not in binding:
        return [binding["property"]]
    return list(dict.fromkeys(write["property"] for write in binding["writes"]))


def build(directory, sources, bindings, assessed=None):
    rows = set(web_inputs())
    hashes = {}
    for name in sources:
        data = (directory / name).read_bytes()
        hashes[name] = hashlib.sha256(data).hexdigest()
        found = False
        for platform, kind, path, identity in extract(name, data.decode()):
            found = True
            binding = bindings.get(platform + "/" + path)
            reason = (assessed or {}).get(platform + "/" + path)
            # An entry may only accept constants that draw nothing, such as a rectangle shape.
            status = (("converter:" + ",".join(properties(binding)) if properties(binding)
                       else "converter-inert") if binding
                      else "unconverted:" + reason if reason else "unchecked")
            rows.add((platform, kind, path, identity, name, status))
        if not found:
            raise ValueError("No API records in " + name)
    return sorted(rows), hashes


def candidate_id(row):
    key = json.dumps(row[:5], ensure_ascii=False).encode()
    return "api-" + hashlib.sha256(key).hexdigest()[:20]


def write_crosswalk(output, rows, concepts, bindings):
    """Preserve many-to-many edges separately from the per-concept overview."""
    platforms = sorted({r[0] for r in rows})
    renderers = sorted({k for c in concepts.values() for k in c["renderers"]})
    inputs = {name: {} for name in concepts}
    edges = []
    for row in rows:
        platform, kind, path, identity, source, mapping = row
        if mapping in ("unchecked", "unmapped", "converter-inert") or mapping.startswith("unconverted:"):
            continue
        for name in mapping.removeprefix("converter:").split(","):
            if platform == "Web":
                direct = path in concepts[name]["directChromeCssInputNames"]
                relation, grammar = ("direct" if direct else "effective"), ""
            else:
                binding = bindings[platform + "/" + path]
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


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("snapshots", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    sources = json.loads((HERE / "sources.json").read_text())
    registry = json.loads((ROOT / "rules/input/native.v1.json").read_text())
    bindings = {entry["input"]: entry for entry in registry["entries"]}
    assessed = {entry["input"]: entry["reason"] for entry in registry.get("unconverted", [])}
    rows, hashes = build(args.snapshots, sources, bindings, assessed)
    missing = (bindings.keys() | assessed.keys()) - {r[0] + "/" + r[2] for r in rows}
    if missing:
        raise ValueError("Bindings missing from SDK snapshots: " + str(sorted(missing)))
    matrix = json.loads((ROOT / "rules/support-matrix.v1.json").read_text())
    concepts = {row["property"]: row for row in matrix["modelProperties"]}
    if len(bindings) != len(registry["entries"]):
        raise ValueError("Duplicate native bindings")
    args.output.mkdir(parents=True, exist_ok=True)
    write_crosswalk(args.output, rows, concepts, bindings)
    with (args.output / "catalog.csv").open("w", newline="", encoding="utf-8-sig") as file:
        writer = csv.writer(file)
        writer.writerow(["platform", "kind", "path", "identity", "source", "inputMapping"])
        writer.writerows(rows)
    with (args.output / "bindings.csv").open("w", newline="", encoding="utf-8-sig") as file:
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
    for file in ("rules/input/native.v1.json", "rules/support-matrix.v1.json",
                 "rules/browser-chromium-support.v1.json", "crates/dui-css/rules/css-property-values.v1.json"):
        sources[file] = "repo:" + file
        hashes[file] = hashlib.sha256((ROOT / file).read_bytes()).hexdigest()
    (args.output / "sources.json").write_text(json.dumps({
        name: {"source": sources[name], "sha256": digest} for name, digest in hashes.items()
    }, indent=2, sort_keys=True) + "\n")
    print(len(rows), "records,", len(bindings), "native bindings,", len(assessed), "assessed gaps")
