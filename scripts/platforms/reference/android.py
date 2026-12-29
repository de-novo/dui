"""Read Android XML value domains and the public JVM surface of released artifacts."""
from collections import defaultdict
from io import BytesIO
from pathlib import Path
import re
import subprocess
import tempfile
from xml.etree import ElementTree as xml
from zipfile import ZipFile

from . import fact

DIMENSION = "https://developer.android.com/guide/topics/resources/more-resources#Dimension"
STYLE = "https://developer.android.com/reference/android/content/res/Resources.Theme#obtainStyledAttributes(android.util.AttributeSet,int[],int,int)"
SELECTOR = "https://developer.android.com/guide/topics/resources/color-list-resource"
VECTOR = "https://developer.android.com/reference/android/graphics/drawable/VectorDrawable"

# Class files are listed, never loaded into the project. javap is part of the JDK.
ANDROID_PACKAGES = r"android/(view|widget|graphics|animation|text|transition|content/res|window|app|drawable|util|hardware)/"


def selected(name, android):
    if not name.endswith(".class"):
        return False
    if android:
        return name == "android/R$attr.class" or re.match(ANDROID_PACKAGES, name)
    return (name.startswith("androidx/compose/") and name.count("$") <= 2
            and not re.search(r"\$(?:\d+|\$|inlined|lambda-|WhenMappings)", name))


def signatures(jar, android, javap, types=None, qualifiers=None):
    with ZipFile(BytesIO(jar)) as z:
        names = sorted(n[:-6].replace("/", ".") for n in z.namelist() if selected(n, android))
    if not names or len(names) != len(set(names)):
        raise ValueError("Missing or repeated JVM classes")
    with tempfile.TemporaryDirectory() as work:
        file = Path(work) / "sdk.jar"
        file.write_bytes(jar)
        for start in range(0, len(names), 500):
            batch = names[start:start + 500]
            out = subprocess.check_output([
                javap, "-J-Xmx220m", "-J-XX:ActiveProcessorCount=2", "-J-XX:+UseSerialGC",
                "-public", "-s", "-classpath", str(file), *batch,
            ], cwd=work, timeout=180, encoding="utf-8")
            yield from declarations(out, set(batch), types, qualifiers)


def declarations(text, expected, types=None, qualifiers=None):
    owner = None
    found = set()
    for line in text.splitlines():
        if line.endswith(" {") and not line.startswith(" "):
            owner = re.search(r"\b(?:class|interface|enum) ([\w.$-]+)", line)[1]
            if owner in found or owner not in expected:
                raise ValueError("Unknown or repeated class " + owner)
            found.add(owner)
            public = line.startswith("public ")
            if public and types is not None:
                # The signature is javap's declaration. Classes can be API
                # entries even when there are no public declared members.
                types[owner] = {"signature": line.removesuffix(" {")}
            signature = None
        elif line.startswith("  public "):
            if owner is None or signature is not None:
                raise ValueError("Unexpected SDK member " + line)
            head = line.partition("(")[0].rstrip(";").split()
            signature = head[-1]
            modifiers = sorted(set(head[:-1]) & {"abstract", "static", "final", "default", "native"})
        elif line.startswith("    descriptor: ") and signature:
            descriptor = line.split()[-1]
            if public:
                if qualifiers is not None:
                    qualifiers[owner, signature, descriptor] = modifiers
                yield owner, signature, descriptor
            signature = None
        elif line == "}":
            if signature is not None:
                raise ValueError("Missing member descriptor")
            owner = None
    if found != expected or owner:
        raise ValueError("Incomplete JVM output")


def xml_domain(name, rows):
    # An untyped occurrence in a styleable often references a declaration
    # elsewhere. Retain all definition sites rather than choosing whichever
    # type appeared first. An enum has one choice, flags compose by OR.
    sites = []
    applicable = []
    for index, row in enumerate(rows):
        if row["owner"]:
            applicable.append(index)
        formats = row.get("format", "").split("|")
        if not row.get("format") and not row.get("enum") and not row.get("flag"):
            continue
        site = {"declaration": index}
        if "dimension" in formats:
            site["dimension"] = {"units": ["dp", "sp", "pt", "px", "mm", "in"],
                                 "source": DIMENSION}
        if row.get("enum"):
            site["enumSelection"] = "one"
        if row.get("flag"):
            site["flagSelection"] = "bitwise-or"
        sites.append(site)
    # These are conditional references. The XML declaration does not show
    # which themed getter a project invokes or which resource it selected.
    rules = []
    if any(not v["source"].endswith("attrs_manifest.xml") for v in rows):
        rules.append({"when": "Theme.obtainStyledAttributes(AttributeSet,int[],int,int)",
                      "order": ["explicit-attribute", "explicit-style",
                                "defStyleAttr-else-defStyleRes", "theme"],
                      "source": STYLE})
    for i in applicable:
        owner = rows[i]["owner"]
        if owner == "ColorStateListItem" or owner in ("ViewDrawableStates", "DrawableStates"):
            rules.append({"when": "color-state-list", "declaration": i,
                          "order": "first-matching-item", "source": SELECTOR})
        if ((owner == "VectorDrawableGroup" and name in ("pivotX", "pivotY", "translateX", "translateY"))
                or (owner == "VectorDrawablePath" and name in ("pathData", "strokeWidth"))):
            rules.append({"when": "vector-drawable", "declaration": i,
                          "coordinates": "viewport", "source": VECTOR})
    return {"definitions": sites, "uses": applicable, "rules": rules}


def attributes(archive, root, public):
    docs = defaultdict(list)
    for file in ("attrs", "attrs_manifest", "attrs_car"):
        path = f"{root}/data/res/values/{file}.xml"
        doc = xml.fromstring(archive.read(path))
        for parent in doc.iter():
            for attr in parent.findall("attr"):
                name = attr.attrib["name"]
                entry = {"source": path, "owner": parent.get("name")}
                entry.update({key: value for key, value in attr.items() if key != "name"})
                for kind in ("enum", "flag"):
                    choices = {item.attrib["name"]: item.attrib["value"] for item in attr.findall(kind)}
                    if choices:
                        entry[kind] = choices
                docs[name].append(entry)
    missing = public - docs.keys()
    if missing:
        raise ValueError(f"R.attr names without declarations: {sorted(missing)}")
    for name in sorted(public):
        rows = docs[name]
        kind = "android-manifest" if all(r["source"].endswith("attrs_manifest.xml") for r in rows) else "android-attr"
        yield fact(kind, "R.attr." + name, "android.R$attr#" + name, declarations=rows, **xml_domain(name, rows))


def collect(data, file, javap):
    android = file == "android.zip"
    with ZipFile(BytesIO(data)) as archive:
        if android:
            root, = [n.removesuffix("/android.jar") for n in archive.namelist() if n.endswith("/android.jar")]
            jar = archive.read(root + "/android.jar")
        else:
            jar = archive.read("classes.jar")
        public = set()
        types, qualifiers = {}, {}
        for owner, key, desc in signatures(jar, android, javap, types, qualifiers):
            modifiers = qualifiers.pop((owner, key, desc))
            if owner == "android.R$attr":
                if key == owner and desc == "()V":
                    continue
                if desc != "I" or key in public:
                    raise ValueError("Unexpected R.attr entry " + key)
                public.add(key)
                continue
            kind = "method" if desc.startswith("(") else "field"
            if key == owner:
                key = "<init>"
                kind = "ctor"
            path = owner.replace("$", ".") + "." + key
            yield fact(("android-" if android else "compose-") + kind, path,
                       owner + "#" + key + ":" + desc, descriptor=desc, modifiers=modifiers)
        for owner, details in sorted(types.items()):
            yield fact("android-type" if android else "compose-type",
                       owner.replace("$", "."), owner, **details)
        if android:
            yield from attributes(archive, root, public)



def tags(raw):
    for line in raw.splitlines():
        path, number, kind, owner, name, types, tag = line.split("\t")
        if (not path.startswith("src/android/") or not path.endswith(".java")
                or kind not in ("method", "type", "field") or int(number) <= 0
                or not owner or (kind == "type") != (not name)):
            raise ValueError("Unexpected Java documentation site")
        yield dict(file=path, line=int(number), kind=kind, owner=owner, name=name,
                   parameters=types.split("|") if types else [], styleable=tag)


def source_links(java, archive):
    helper = Path(__file__).with_name("AndroidLinks.java")
    raw = subprocess.check_output([java, "-Xmx270m", "-XX:ActiveProcessorCount=2",
                                   "-XX:+UseSerialGC", helper, archive],
                                  timeout=240, encoding="utf-8")
    if not raw:
        raise ValueError("No Android XML references")
    yield from tags(raw)
