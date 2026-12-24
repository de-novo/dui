"""What each style property of the model takes, asked of the model itself.

The validator beside this file links `dui-core`. The adapters' cell lists ask it instead of
reading the model's Rust source, whose files and layout may change at any time.
"""

import json
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
VALIDATOR = HERE / "target/debug/dui-render-web-model-validator"

# One value of each kind; a property takes the kind when it takes the value.
PROBES = {
    "length": [{"kind": "length", "value": 10, "unit": "px"}],
    # A share such as an opacity refuses 2, a count refuses 0.5.
    "number": [{"kind": "number", "value": 2}, {"kind": "number", "value": 0.5}],
    "color": [{"kind": "color", "value": "#112233"}],
    "text": [{"kind": "keyword", "value": "zz-free-text-probe"}],
    "tracks": [{"kind": "tracks", "tracks": [{"fr": 1}]}],
    "transforms": [{"kind": "transforms", "operations": [{"rotate": {"degrees": 10}}]}],
    "fillLayers": [
        {"kind": "fillLayers", "layers": [{"paint": {"kind": "solid", "color": "#112233"}}]}
    ],
}


def _ask(command: str, request: list) -> dict:
    subprocess.run(
        ["cargo", "build", "--quiet", "--locked", "--target-dir", "target"], cwd=HERE, check=True
    )
    answer = subprocess.run(
        [VALIDATOR, command], input=json.dumps(request), stdout=subprocess.PIPE, text=True
    )
    parsed = json.loads(answer.stdout)
    if not parsed["ok"]:
        raise RuntimeError(f"model validator {command} failed: {parsed}")
    return parsed


def keywords(properties: list[str]) -> list[list[str]]:
    """The words that the keyword values of each property are made of, without `inherit`."""
    return _ask("keywords", properties)["keywords"]


def probe(cases: list[dict]) -> list[bool]:
    """Whether the model accepts each `{"property", "value"}`."""
    return [result["valid"] for result in _ask("probe", cases)["results"]]


def value_kinds(properties: list[str]) -> dict[str, dict]:
    """For each property, whether it takes each kind of `PROBES`, and its `keywords`.

    A property that takes any text has no keywords of its own.
    """
    cases, keys = [], []
    for name, words in zip(properties, keywords(properties), strict=True):
        for kind, values in PROBES.items():
            for value in values:
                keys.append((name, kind, None))
                cases.append({"property": name, "value": value})
        for word in words:
            keys.append((name, "keywords", word))
            cases.append({"property": name, "value": {"kind": "keyword", "value": word}})
    found = {name: {**dict.fromkeys(PROBES, False), "keywords": []} for name in properties}
    for (name, kind, word), valid in zip(keys, probe(cases), strict=True):
        if valid and word is None:
            found[name][kind] = True
        elif valid:
            found[name][kind].append(word)
    for kinds in found.values():
        if kinds["text"]:
            kinds["keywords"] = []
    return found
