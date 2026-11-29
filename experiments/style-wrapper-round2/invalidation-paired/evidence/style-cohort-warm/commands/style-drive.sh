#!/bin/sh
# Style controls only. Scratch stays under /home/user/h3-style-cohort-warm.
# The historical paired evidence tree is not a write target.
set -eu
ROOT=/home/user/h3-style-cohort-warm
EXP=$ROOT/experiment
BIN=/home/user/h3-invalidation-paired/target/release/dui
PROJECT=/home/user/h3-invalidation-paired/checkout/site
OUT=$ROOT/evidence
NODE_PATH=/home/user/phase/node_modules
export NODE_PATH BIN PROJECT
mkdir -p "$OUT" "$ROOT/site-backup"
cp -a "$PROJECT/index.html" "$PROJECT/style.css" "$PROJECT/examples.html" "$ROOT/site-backup/"
ln -sfn /home/user/phase/node_modules "$EXP/node_modules"
python3 - <<'PY' > "$OUT/site-before.json"
import hashlib, json, pathlib
project = pathlib.Path("/home/user/h3-invalidation-paired/checkout/site")
backup = pathlib.Path("/home/user/h3-style-cohort-warm/site-backup")
files = ["index.html", "style.css", "examples.html"]
rows = []
for name in files:
    raw = (project / name).read_bytes()
    rows.append({
        "file": name,
        "sha256": hashlib.sha256(raw).hexdigest(),
        "bytes": len(raw),
        "backupAgrees": raw == (backup / name).read_bytes(),
    })
print(json.dumps({"files": rows}, indent=2))
PY
node "$EXP/probe-self-test.mjs" > "$OUT/probe-self-test.txt"
node --input-type=module - "$EXP/run.mjs" "$OUT/style-edits.json" <<'JS'
import { pathToFileURL } from "node:url";
import fs from "node:fs";
const { styleControlDocument } = await import(pathToFileURL(process.argv[2]).href);
fs.writeFileSync(process.argv[3], JSON.stringify(styleControlDocument()));
JS
for lane in full route neutral; do
  dest=$OUT/style/$lane
  mkdir -p "$dest"
  node - "$OUT/style-edits.json" "$dest" "$lane" <<'JS'
import fs from "node:fs";
const spec = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const dest = process.argv[3];
const lane = process.argv[4];
const config = {
  ...spec,
  lane,
  binary: process.env.BIN,
  project: process.env.PROJECT,
  out: dest,
  widths: [1440, 390],
};
fs.writeFileSync(dest + "/config.json", JSON.stringify(config, null, 2));
JS
  node "$EXP/run.mjs" "$dest/config.json" > "$dest/run.log"
  python3 - "$lane" <<'PY'
import hashlib, json, pathlib, sys
lane = sys.argv[1]
project = pathlib.Path("/home/user/h3-invalidation-paired/checkout/site")
backup = pathlib.Path("/home/user/h3-style-cohort-warm/site-backup")
bad = []
for name in ("index.html", "style.css", "examples.html"):
    if (project / name).read_bytes() != (backup / name).read_bytes():
        bad.append(name)
        (project / name).write_bytes((backup / name).read_bytes())
out = pathlib.Path(f"/home/user/h3-style-cohort-warm/evidence/style/{lane}/site-restore.json")
out.write_text(json.dumps({"lane": lane, "restored": bad, "sha256": {
    name: hashlib.sha256((project / name).read_bytes()).hexdigest()
    for name in ("index.html", "style.css", "examples.html")
}}, indent=2) + "\n")
if bad:
    raise SystemExit(f"site bytes differed after {lane}: {bad}")
PY
done
python3 "$EXP/score.py" "$OUT/style" > "$OUT/score.log"
echo "drive-complete $OUT"
