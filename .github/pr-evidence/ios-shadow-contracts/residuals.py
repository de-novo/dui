"""Measure registered destinations. The normal gate checks each spelling."""
from pathlib import Path
import json
import os
import subprocess
import sys

from sheets import raw, run, shadow

root, out = map(Path, sys.argv[1:])
rows = json.loads((root/"rules/support-matrix.v1.json").read_bytes())["modelProperties"]
origin = dict(syntax="inline", text="test", location=dict(file="probe", line=1, column=1, start=0, end=4))
probes = []
keys = []
for col in range(2):
    for row in [2, 3, 4]:
        full = [dict(f, platform="iOS", **{"from":origin}) for f in shadow(col, row, 112, 37)]
        prefix = "QuartzCore.CALayer.shadowColor" if col else "UIKit.UIShadowProperties.color"
        full.append(dict(path=prefix, value=[35,92,175,211], platform="iOS", **{"from":origin}))
        for at, f in enumerate(full):
            keys.append(("iOS/"+f["path"], row, at))
            probes.extend([full, full[:at]+full[at+1:]])
results = run(root, root/"target", raw(probes))
edges = {(name, r["property"]) for name, _, _ in keys for r in rows
         if name in r["sourceInputs"].get("iOS", [])}
seen = set()
with (out/"pairs.tsv").open("w") as stream:
    print("input", "row", "at", "changes", sep="\t", file=stream)
    for (name, row, at), full, removed in zip(keys, results[::2], results[1::2], strict=True):
        def values(result):
            assert not result["unresolvedStyle"]
            return {s["property"]:s["value"] for s in result["style"]}
        a,b = values(full),values(removed)
        changed = sorted(k for k,v in a.items() if b.get(k)!=v)
        seen.update((name,k) for k in changed)
        print(name, row+1, at, ",".join(changed) or "-", sep="\t",file=stream)
assert len(edges) == 50
missing = edges - seen
print(len(keys), "shadow omissions", len(edges), "links", len(edges & seen), "observed", len(missing), "residual")
(out/"shadow-residual.tsv").write_text("".join(f"{n}\t{p}\n" for n,p in sorted(missing)))

# Use a throwaway source export to collect the exact per-case changes that
# the input-level gate already calculates. Keep all four negative controls.
temp = out/"audit"
temp.mkdir()
archive = subprocess.check_output(["git","archive","HEAD","Cargo.toml","Cargo.lock","crates","tools","rules"],cwd=root)
subprocess.run(["tar","xf","-","-C",temp],input=archive,check=True)
path = temp/"crates/dui-native-map/examples/native-input-coverage/main.rs"
source = path.read_text()
anchor = "missing.remove(&case.id);"
assert source.count(anchor) == 1
path.write_text(source.replace(anchor, 'for p in &changes { println!("{}\\t{p}", case.id); }\n            '+anchor))
text = subprocess.check_output(["cargo","run","--locked","--manifest-path",temp/"Cargo.toml",
    "-p","dui-native-map","--example","native-input-coverage","--","node"],cwd=root,
    env=dict(os.environ,CARGO_TARGET_DIR=str(root/"target")),text=True)
observed = {tuple(s.split("\t")) for s in text.splitlines() if "\t" in s}
all_links = {(n,row["property"]) for row in rows for platform,names in row["sourceInputs"].items()
             if platform != "Web" for n in names}
assert observed <= all_links
print(text.splitlines()[-1])
for label,used in [("standard",observed),("extended",observed | (edges & seen))]:
    residual = all_links-used
    print(label,len(all_links),"native links",len(used),"observed",len(residual),"residual")
    (out/(label+".tsv")).write_text("".join(f"{n}\t{p}\n" for n,p in sorted(residual)))
