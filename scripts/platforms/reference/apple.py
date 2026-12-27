"""Opt-in extraction of public API facts. Xcode provides all declaration identities."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile

from . import fact
from snapshot import apple_symbol


MODULES = ("SwiftUI", "SwiftUICore", "QuartzCore", "CoreGraphics", "CoreText", "CoreImage", "Foundation")
SDKS = {
    "iOS": ("iphonesimulator", "ios26.5-simulator", "UIKit"),
    "macOS": ("macosx", "macosx26.5", "AppKit"),
}


def facts(graph, module, platform):
    relations = {}
    for rel in graph["relationships"]:
        if rel["kind"] in ("memberOf", "inheritsFrom", "requirementOf", "optionalRequirementOf"):
            relations.setdefault(rel["source"], set()).add((rel["kind"], rel["target"]))
    for symbol in graph["symbols"]:
        row = apple_symbol(symbol, platform)
        fields = {"available": bool(row)}
        kind = symbol["kind"]["identifier"]
        path = ".".join([module, *symbol["pathComponents"]])
        uid = symbol["identifier"]["precise"]
        # Extension members and overloads can share a spelling. Never join them by suffix.
        if uid in relations:
            fields["owners"] = sorted(relations[uid])
        for attr, output in (("typeIdentifier", "types"), ("externalParam", "labels")):
            names = [item["spelling"] for item in symbol.get("declarationFragments", [])
                     if item["kind"] == attr]
            if names:
                fields[output] = names
        constraints = [{k: v for k, v in item.items() if k in (
            "domain", "introduced", "deprecated", "obsoleted",
            "isUnconditionallyUnavailable", "isUnconditionallyDeprecated",
        )} for item in symbol.get("availability", []) if item.get("domain") in (platform, "*", None)]
        if constraints:
            fields["availability"] = constraints
        yield fact(kind, path, uid, **fields)


def export(directory, platform):
    sdk, target, kit = SDKS[platform]

    def info(flag):
        return subprocess.check_output(["xcrun", "--sdk", sdk, flag], text=True).strip()

    if info("--show-sdk-version") != "26.5":
        raise ValueError("Expected Xcode SDK 26.5")
    root = info("--show-sdk-path")
    directory.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as cache:
        for module in (kit, *MODULES):
            dest = directory / (sdk + "-" + module + ".jsonl")
            if dest.exists():
                continue
            with tempfile.TemporaryDirectory() as out:
                subprocess.run([
                    "xcrun", "swift-symbolgraph-extract", "-module-name", module, "-target",
                    "arm64-apple-" + target, "-sdk", root, "-module-cache-path", cache,
                    "-output-dir", out, "-skip-inherited-docs", "-skip-synthesized-members",
                    "-minimum-access-level", "public",
                ], check=True, timeout=360)
                rows = set()
                for path in sorted(Path(out).glob("*.json")):
                    with path.open() as file:
                        for item in facts(json.load(file), module, platform):
                            rows.add(json.dumps(vars(item), sort_keys=True, separators=(",", ":")))
                if not rows:
                    raise ValueError("Missing graph " + module)
                with dest.open("x") as file:
                    for line in sorted(rows):
                        print(line, file=file)
                print(platform, module, len(rows), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("platform", choices=SDKS)
    args = parser.parse_args()
    export(args.directory, args.platform)
