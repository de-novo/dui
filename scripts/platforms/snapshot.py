"""Opt-in acquisition. Offline catalog generation never downloads or starts SDK tools."""
import argparse
import csv
import json
import os
import re
import shutil
import subprocess
import tempfile
import zipfile
from pathlib import Path
from urllib.request import urlopen


def mac_declarations(sdk, module):
    root = sdk / "System/Library/Frameworks" / (module + ".framework")
    for file in sorted((root / "Modules").glob("*.swiftmodule/arm64e-apple-macos.swiftinterface")):
        owner = ""
        for index, line in enumerate(file.read_text().splitlines(), 1):
            if line and not line.startswith(" "):
                owner = ""
                if match := re.search(r"\b(?:extension|struct|class|protocol|enum) ([\w.]+)", line):
                    owner = match[1].removeprefix(module + ".") + "."
            match = re.search(r"\b(?:public|open)\s+(?:\w+\s+)*?(struct|class(?!\s+(?:func|var|let|subscript)\b)|protocol|enum|var|func|let|typealias)\s+(\w+)", line)
            if not match or match[2].startswith("_"):
                continue
            member = match[2]
            if match[1] == "func" and "(" in line[match.end():]:
                params = line[match.end():].split("(", 1)[1].split(")", 1)[0]
                labels = re.findall(r"(?:^|,)\s*(\w+)(?:\s+\w+)?\s*:", params)
                member += "(" + "".join(label + ":" for label in labels) + ")"
            path = (owner if line.startswith(" ") else "") + member
            yield match[1], path, f"{file.name}#L{index}"
    for file in sorted((root / "Headers").glob("*.h")):
        owner = ""
        for index, line in enumerate(file.read_text().splitlines(), 1):
            if match := re.search(r"@(interface|protocol)\s+(\w+)", line):
                owner = match[2]
                yield match[1], owner, f"{file.name}#L{index}"
            elif match := re.search(r"@property\b[^;{]*?\b(\w+)\s*(?:API_|NS_|;)", line):
                yield "property", owner + "." + match[1], f"{file.name}#L{index}"


def apple_symbol(symbol, platform):
    if any(item.get("isUnconditionallyUnavailable") and item.get("domain") in (platform, "*", None)
           for item in symbol.get("availability", [])):
        return None
    return symbol["kind"]["identifier"], ".".join(symbol["pathComponents"]), symbol["identifier"]["precise"]


def apple(sdk, module, mode=None):
    if sdk not in ("macosx", "iphonesimulator") or mode not in (None, "symbols"):
        raise ValueError(f"Unexpected Apple snapshot {sdk}/{module}/{mode}")

    def info(flag):
        return subprocess.check_output(["xcrun", "--sdk", sdk, flag], text=True).strip()
    if info("--show-sdk-version") != "26.5":
        raise ValueError("SDK version differs from sources.json")
    root = Path(info("--show-sdk-path"))
    if sdk == "macosx" and mode is None:
        yield from mac_declarations(root, module)
        return
    target = "macosx26.5" if sdk == "macosx" else "ios26.5-simulator"
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run(["xcrun", "swift-symbolgraph-extract", "-module-name", module,
                        "-target", "arm64-apple-" + target, "-sdk", str(root),
                        "-output-dir", tmp, "-skip-inherited-docs", "-skip-synthesized-members"], check=True)
        for file in sorted(Path(tmp).glob("*.json")):
            for symbol in json.loads(file.read_text())["symbols"]:
                if row := apple_symbol(symbol, "macOS" if sdk == "macosx" else "iOS"):
                    yield row


def public_getters(owner, metadata):
    """Only public getters of top-level properties named by the Kotlin facade."""
    source = owner.rpartition(".")[2].removesuffix("Kt") + ".kt"
    if (re.findall(r'^  Compiled from "([^"]+)"$', metadata, re.M) != [source] or
            re.findall(r"^public final class ([\w.]+)$", metadata, re.M) != [owner]):
        raise ValueError("Unexpected Kotlin facade for " + owner)
    kotlin = metadata.partition("kotlin.Metadata(")[2]
    names = re.search(r"^\s*d2=(\[.*\])$", kotlin, re.M)
    if not names or not re.search(r"^\s*k=2$", kotlin, re.M):
        raise ValueError("Missing Kotlin file facade metadata for " + owner)
    strings = set(json.loads(names[1]))
    getters = re.findall(r"^  public static (?:final )?[^\n]+ (get[A-Z]\w*)\(\);$", metadata, re.M)
    if len(getters) != len(set(getters)):
        raise ValueError("Ambiguous Kotlin getter in " + owner)
    for method in getters:
        # Compose composition locals have upper-case source names. Keep the exact spelling.
        if method in strings and method[3:] in strings:
            yield owner, method[3:], method + "()"


def gradle_getters(source):
    coordinate, owner = source.split("#")
    cache = Path(os.environ.get("GRADLE_USER_HOME", Path.home() / ".gradle"))
    folder = cache.joinpath("caches/modules-2/files-2.1", *coordinate.split(":"))
    archives = list(folder.glob("*/*.aar"))
    if len(archives) != 1:
        raise ValueError(f"Expected one cached Android archive for {coordinate} in {folder}")
    with tempfile.TemporaryDirectory() as tmp, zipfile.ZipFile(archives[0]) as archive:
        jar = archive.extract("classes.jar", tmp)
        metadata = subprocess.check_output(["javap", "-public", "-v", "-classpath", jar, owner], text=True)
        yield from public_getters(owner, metadata)


def acquire(directory):
    directory.mkdir(parents=True, exist_ok=True)
    for name, url in json.loads(Path(__file__).with_name("sources.json").read_text()).items():
        path = directory / name
        if path.exists():
            continue
        with tempfile.NamedTemporaryFile(dir=directory, delete=False) as file:
            temp = Path(file.name)
        try:
            if url.startswith("https://"):
                with urlopen(url, timeout=60) as response, temp.open("wb") as output:
                    shutil.copyfileobj(response, output)
            elif url.startswith("cargo:"):
                cargo = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
                src = next((cargo / "registry/src").glob("*/" + url[6:]))
                shutil.copyfile(src, temp)
            elif url.startswith("sdk:"):
                with temp.open("w", newline="") as output:
                    csv.writer(output).writerows(sorted(apple(*path.stem.split("-"))))
            elif url.startswith("gradle:"):
                with temp.open("w", newline="") as output:
                    csv.writer(output).writerows(sorted(gradle_getters(url[7:])))
            if not temp.stat().st_size:
                raise ValueError("Missing snapshot " + name)
            temp.replace(path)
        finally:
            temp.unlink(missing_ok=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    acquire(parser.parse_args().directory)
