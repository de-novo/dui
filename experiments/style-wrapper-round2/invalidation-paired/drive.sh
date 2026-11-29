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
node --input-type=module - "$EXP/run.mjs" "$OUT/style-edits.json" <<'JS'
import { pathToFileURL } from "node:url";
import fs from "node:fs";
const { styleControlDocument } = await import(pathToFileURL(process.argv[2]).href);
fs.writeFileSync(process.argv[3], JSON.stringify(styleControlDocument()));
JS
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
