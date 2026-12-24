"""Opt-in acquisition. Offline catalog generation never downloads or starts SDK tools."""
import argparse
import csv
import json
import os
import re
import shutil
import subprocess
import tempfile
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


def apple(sdk, module):
    def info(flag):
        return subprocess.check_output(["xcrun", "--sdk", sdk, flag], text=True).strip()
    if info("--show-sdk-version") != "26.5":
        raise ValueError("SDK version differs from sources.json")
    root = Path(info("--show-sdk-path"))
    if sdk == "macosx":
        yield from mac_declarations(root, module)
        return
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run(["xcrun", "swift-symbolgraph-extract", "-module-name", module,
                        "-target", "arm64-apple-ios26.5-simulator", "-sdk", str(root),
                        "-output-dir", tmp, "-skip-inherited-docs", "-skip-synthesized-members"], check=True)
        for file in sorted(Path(tmp).glob("*.json")):
            for symbol in json.loads(file.read_text())["symbols"]:
                yield symbol["kind"]["identifier"], ".".join(symbol["pathComponents"]), symbol["identifier"]["precise"]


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
            if not temp.stat().st_size:
                raise ValueError("Missing snapshot " + name)
            temp.replace(path)
        finally:
            temp.unlink(missing_ok=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    acquire(parser.parse_args().directory)
