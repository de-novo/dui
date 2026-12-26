"""Measure omissions separately from replacements that preserve an active shadow."""
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys

proof = Path(__file__).resolve().parent.parent / "ios-shadow-contracts"
sys.path.insert(0, str(proof))
from sheets import dp, raw, run, shadow

RETIRED = {("iOS/UIKit.UIShadowProperties."+k, "filter") for k in ("color", "offset", "opacity", "radius")}
root, frozen, out = map(Path, sys.argv[1:])
origin = dict(syntax="inline", text="test", location=dict(file="probe", line=1, column=1, start=0, end=4))


def links(matrix):
    return {(n, r["property"]) for r in matrix["modelProperties"]
            for platform, names in r["sourceInputs"].items() if platform != "Web" for n in names}


def probes():
    alternatives = dict(opacity=0.5, radius=1, color=[16, 32, 64, 255],
                        offset=dict(width=dp(-4), height=dp(9)), path={"data": "M0 0H24V12Z"})
    for col in range(2):
        prefix = "QuartzCore.CALayer.shadow" if col else "UIKit.UIShadowProperties."
        for row in [2, 3, 4]:
            parts = [*shadow(col, row, 112, 37),
                     dict(path=prefix+("Color" if col else "color"), value=[35, 92, 175, 211])]
            full = [dict(f, platform="iOS", **{"from": origin}) for f in parts]
            for at, f in enumerate(full):
                alt = alternatives[f["path"].removeprefix(prefix).lower()]
                changed = full.copy()
                changed[at] = dict(f, value=alt)
                yield ("iOS/"+f["path"], row+1, at), [full, full[:at]+full[at+1:], changed]


def values(result):
    assert not result["unresolvedStyle"]
    return {s["property"]: s["value"] for s in result["style"]}


def shadow_links(before, after):
    keys, batches = zip(*probes())
    data = raw([row for batch in batches for row in batch])
    results = run(root, root/"target", data)
    assert results == run(frozen, frozen/"target", data)
    names = {key[0] for key in keys}
    edges = {(n, p) for n, p in after if n in names}
    removed = {(n, p) for n, p in before-after if n in names}
    assert removed == RETIRED
    assert len(names) == 10 and len(edges) == 46
    seen, direct, written = set(), set(), set()
    lines = ["input\trow\tat\tchanges\n"]
    for (name, row, at), full, omit, alt in zip(keys, results[::3], results[1::3], results[2::3], strict=True):
        a, b, c = map(values, [full, omit, alt])
        if "shadowSpread" in a:
            assert a["shadowSpread"] == dict(kind="length", **dp(0))
        changed = sorted(k for k in a if a[k] != b.get(k))
        lines.append(f"{name}\t{row}\t{at}\t{','.join(changed) or '-'}\n")
        seen.update((name, k) for k in changed)
        written.update((name, k) for k in a)
        direct.update((name, k) for k in a.keys() & c.keys() if a[k] != c[k])
    assert "".join(lines) == (proof/"pairs.tsv").read_text()
    seen &= edges
    direct &= edges
    assert direct <= seen and edges <= written
    assert edges-seen == {tuple(line.split("\t")) for line in (proof/"shadow-residual.tsv").read_text().splitlines()}-removed
    counts = Counter()
    with (out/"routes.tsv").open("w") as stream:
        print("input", "property", "classification", sep="\t", file=stream)
        for edge in sorted(edges | removed):
            n, p = edge
            if edge in removed:
                label = "removed"
            elif edge in direct:
                label = "direct"
            elif edge in seen:
                assert n.lower().endswith("opacity")
                label = "activation"
            else:
                label = "constant" if p == "shadowSpread" else "companion"
            counts[label] += 1
            print(n, p, label, sep="\t", file=stream)
    print(len(keys), "triples identical", counts)
    assert counts == dict(direct=16, activation=8, companion=16, constant=6, removed=4)
    return edges, seen


def alias_controls():
    # The former aliases also generated four mixed-owner templates. Repeat
    # them as negative controls, separately from both coverage counts.
    source = root/"crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl"
    layer, = [json.loads(line) for line in source.read_text().splitlines()
              if line.startswith('[{"input":"iOS/QuartzCore.CALayer.shadowColor"')]
    facts = [dict(platform="iOS", path=f["input"][4:], **{"from": origin},
                  **{k:v for k,v in f.items() if k != "input"}) for f in layer]
    cases = []
    for i, f in enumerate(facts):
        group = facts.copy()
        part = f["path"].removeprefix("QuartzCore.CALayer.shadow").lower()
        group[i] = dict(f, path="UIKit.UIShadowProperties."+part)
        cases.append(group)
    assert len(cases) == 4
    for repo in [frozen, root]:
        for r in run(repo, repo/"target", raw(cases)):
            assert not r["style"] and len(r["unresolvedStyle"]) == 4
    print("4 former alias controls still diagnosed")


def standard():
    # Instrument a disposable source export. Preserve the existing comparator,
    # its controls and companion checks. No proof probe earns coverage here.
    temp = out/"audit"
    temp.mkdir()
    archive = subprocess.check_output(["git", "archive", "HEAD", "Cargo.toml", "Cargo.lock", "crates", "tools", "rules"], cwd=root)
    subprocess.run(["tar", "xf", "-", "-C", temp], input=archive, check=True)
    path = temp/"crates/dui-native-map/examples/native-input-coverage/main.rs"
    source = path.read_text()
    anchor = "missing.remove(&case.id);"
    assert source.count(anchor) == 1
    path.write_text(source.replace(anchor, 'for p in &changes { println!("{}\\t{p}", case.id); }\n            '+anchor))
    # Cargo builds the logger outside the checkout target. The Node child
    # still locates the ordinary Wasm converter through CARGO_TARGET_DIR.
    text = subprocess.check_output(["cargo", "run", "--locked", "--manifest-path", temp/"Cargo.toml",
        "--target-dir", out/"audit-target",
        "-p", "dui-native-map", "--example", "native-input-coverage", "--", "node"], cwd=root,
        env=dict(os.environ, CARGO_TARGET_DIR=str(root/"target")), text=True)
    print(text.splitlines()[-1])
    return {tuple(s.split("\t")) for s in text.splitlines() if "\t" in s}


def check_routes(before, merged, after):
    # Keep every historical obligation and every destination of the ten
    # probed spellings. Later, unrelated routes belong to the live gate only.
    names = {key[0] for key, _ in probes()}
    scoped = {edge for edge in after if edge in merged or edge[0] in names}
    assert len(merged-before) == 3 and not before-merged
    assert merged-scoped == RETIRED and not scoped-merged
    assert len({n for n, _ in before}) == len({n for n, _ in scoped}) == 5725


matrix = "rules/support-matrix.v1.json"
before = links(json.loads((frozen/matrix).read_bytes()))
merged = links(json.loads(subprocess.check_output(["git", "show", "43d35ae040ec551af16bdd788492bd88e391ec6b:"+matrix], cwd=root)))
after = links(json.loads((root/matrix).read_bytes()))
check_routes(before, merged, after)
print("frozen, merged, current native routes", len(before), len(merged), len(after))
edges, seen = shadow_links(before, after)
alias_controls()
observed = standard()
assert observed <= after
for label, used in [("standard", observed), ("extended", observed | seen)]:
    missing = after-used
    print(label, len(used), "observed", len(missing), "residual", len(edges-used), "shadow residual")
    def table(rows):
        return "".join(f"{n}\t{p}\n" for n, p in sorted(rows)).encode()
    (out/(label+".tsv")).write_bytes(table(missing))
    # Compare the full residual set on shared routes to the pinned digest.
    # Only the three additions from main and four retired routes may differ.
    prior = (missing & before) | (before-after)
    assert f"{sha256(table(prior)).hexdigest()}  {label}.tsv" in (proof/"replay.sha256").read_text()
