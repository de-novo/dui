"""Create a local, hash-checked declaration inventory. This command has no network access."""
import argparse
import csv
from hashlib import sha256
import io
import json
from pathlib import Path
import shutil
import tarfile
from tempfile import TemporaryDirectory

import catalog
from . import Observation, android, compose, desktop, gir, member, sheets

HERE = Path(__file__).parent
PINS = HERE / "pins.json"


def dump(value):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"), sort_keys=True)


def checked(path, digest):
    data = path.read_bytes()
    if sha256(data).hexdigest() != digest:
        raise ValueError("Source digest changed: " + path.name)
    return data


def local_records(data):
    for line in data.splitlines():
        row = Observation(**json.loads(line))
        if not row.kind or not row.path or not row.identity or not isinstance(row.attributes, dict):
            raise ValueError("Invalid local SDK record")
        yield row


def gtk_metadata(data):
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as pkg:
        content = member(pkg, "gtk4/4.24.2/share/gir-1.0/Gtk-4.0.gir")
    yield from gir.gtk(content)


READERS = {
    "css": sheets.css, "gtk-css": sheets.gtk_sheet, "gpui": sheets.gpui,
    "gtk-gir": gtk_metadata, "flow": sheets.react_native, "winui": desktop.winui,
    "qml": desktop.qt, "swift": local_records, "dart": local_records,
}


def references(snapshots, supplements, javap, groups, compiler, stdlib):
    archives = []
    for group in groups:
        if group["platform"] == "Compose":
            for item in group["files"]:
                path = supplements / item["file"]
                checked(path, item["sha256"])
                archives.append(path)
    metadata = compose.metadata(javap.with_name("java"), compiler, stdlib, archives)
    seen = set()
    for group in groups:
        reader = group["reader"]
        for entry in group["files"]:
            name = entry["file"]
            if name != Path(name).name or name in seen:
                raise ValueError("Duplicate or invalid reference name: " + name)
            seen.add(name)
            path = (snapshots if reader == "gpui" else supplements) / name
            data = checked(path, entry["sha256"])
            facts = android.collect(data, name, javap) if reader == "jvm" else READERS[reader](data)
            if name in metadata:
                facts = compose.decorate(facts, metadata[name])
            keys = set()
            for obs in facts:
                key = (group["platform"], obs.kind, obs.path, obs.identity, name)
                uid = catalog.candidate_id(key)
                if uid in keys:
                    raise ValueError("Repeated declaration: " + name + " " + obs.path)
                keys.add(uid)
                yield dict(platform=group["platform"], source=name, id=uid, **vars(obs))
            if not keys:
                raise ValueError("Empty source: " + name)
            print(group["platform"], name, len(keys), flush=True)


def baseline(snapshots, output):
    # Use the exact registry and hashes that produced the existing candidate IDs.
    catalog.generate(snapshots, output)
    signatures = compose.catalog_attributes(snapshots)
    gtk = gir.catalog_attributes(snapshots)
    registry = json.loads((catalog.ROOT / "rules/input/native.v1.json").read_text())
    files = [json.loads(f.read_text()) for f in catalog.INPUT_FILES]
    bindings, _ = catalog.native_inputs(registry, files)
    matrix = json.loads((catalog.ROOT / "rules/support-matrix.v1.json").read_text())
    bindings = catalog.linked_bindings(bindings, matrix["modelProperties"])
    families = catalog.shared_types(files)
    with (output / "catalog.csv").open(encoding="utf-8-sig", newline="") as file:
        rows = csv.reader(file)
        if next(rows) != ["platform", "kind", "path", "identity", "source", "inputMapping"]:
            raise ValueError("Unknown catalog columns")
        for row in rows:
            platform, kind, path, identity, source, mapping = row
            candidate = dict(platform=platform, kind=kind, path=path, identity=identity, source=source,
                             id=catalog.candidate_id(row), mapping=mapping)
            shape = signatures.get((source, identity))
            if platform == "Compose" and shape is not None:
                candidate["attributes"] = shape
            if platform == "GTK" and source == "gtk.json":
                candidate["attributes"] = gtk[(kind, path)]
            if platform != "Web":
                index = platform + "/" + catalog.canonical(platform, path)
                name = catalog.through_families(index, families, bindings.__contains__)
                if name in bindings:
                    candidate["binding"] = name
            yield candidate
    with (output / "binding-details.json").open("w") as result:
        print(dump(bindings), file=result)


def write_lines(path, rows):
    with path.open("x", encoding="utf-8", newline="\n") as out:
        for row in rows:
            print(dump(row), file=out)


def build(snapshots, supplements, output, javap, compiler, stdlib):
    groups = json.loads(PINS.read_text())
    if output.exists():
        raise ValueError("Use a new destination for each inventory")
    output.parent.mkdir(exist_ok=True, parents=True)
    with TemporaryDirectory(dir=output.parent) as stage:
        root = Path(stage) / "facts"
        root.mkdir()
        write_lines(root / "candidates.jsonl", baseline(snapshots, root))
        write_lines(root / "references.jsonl", references(snapshots, supplements, javap, groups, compiler, stdlib))
        source, = [g["sourceLinks"] for g in groups if g["platform"] == "Android"]
        archive = supplements / source["file"]
        checked(archive, source["sha256"])
        write_lines(root / "android-tags.jsonl", android.source_links(javap.with_name("java"), archive))
        shutil.copyfile(PINS, root / "pins.json")
        hashes = {file.name: sha256(file.read_bytes()).hexdigest() for file in root.iterdir()}
        (root / "hashes.json").write_text(dump(hashes) + "\n")
        if output.exists():
            raise ValueError("Destination already present")
        root.rename(output)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("snapshots", type=Path)
    parser.add_argument("supplements", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--javap", type=Path, required=True)
    parser.add_argument("--kotlin-compiler", type=Path, required=True)
    parser.add_argument("--kotlin-stdlib", type=Path, required=True)
    args = parser.parse_args()
    build(args.snapshots, args.supplements, args.output, args.javap.resolve(strict=True),
          args.kotlin_compiler, args.kotlin_stdlib)
