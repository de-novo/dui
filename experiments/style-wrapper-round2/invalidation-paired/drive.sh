#!/bin/sh
# Run on the research VM. The product checkout is a pin archive, not the donor worktree.
set -eu
ROOT=${1:?workspace}
EXP=$ROOT/experiment
BIN=$ROOT/target/release/dui
PROJECT=$ROOT/checkout/site
OUT=$ROOT/evidence
NODE_PATH=/home/user/phase/node_modules
export NODE_PATH BIN PROJECT
ln -sfn /home/user/phase/node_modules "$EXP/node_modules"
mkdir -p "$OUT"
python3 - > "$OUT/text-edits.json" <<'PY'
import json, sys
json.dump({
  "population": "historical-text",
  "deadline": 7000,
  "screen": "route:/",
  "edits": [{
    "id": f"{index:02d}",
    "file": "index.html",
    "needle": "Make the code the single source of truth for development and UI.",
    "display": "Make the code the single source of truth for development and UI.",
    "trace": True,
  } for index in range(1, 11)],
}, sys.stdout)
PY
python3 - "$EXP/probes.json" "$OUT/style-edits.json" <<'PY'
import json, sys
probes = json.load(open(sys.argv[1]))
edits = []
for probe in probes["probes"]:
    edit = {
        "id": probe["id"],
        "file": probe["file"],
        "needle": probe["needle"],
        "replacement": probe["replacement"],
    }
    if probe["id"] != "unrelated":
        edit["color"] = probe["sentinel"]
    edits.append(edit)
json.dump({"population": "style-controls", "deadline": 7000, "screen": "route:/", "edits": edits}, open(sys.argv[2], "w"))
PY
for population in text style; do
  spec=$OUT/$population-edits.json
  [ "$population" = "text" ] && spec=$OUT/text-edits.json
  [ "$population" = "style" ] && spec=$OUT/style-edits.json
  for lane in full route neutral; do
    dest=$OUT/$population/$lane
    mkdir -p "$dest"
    node - "$spec" "$dest" "$lane" <<'JS'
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
    BIN="$BIN" PROJECT="$PROJECT" node "$EXP/run.mjs" "$dest/config.json"
  done
done
python3 "$EXP/score.py" "$OUT/text"
python3 "$EXP/score.py" "$OUT/style"
echo "drive-complete $OUT"
