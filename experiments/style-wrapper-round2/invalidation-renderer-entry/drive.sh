#!/bin/sh
# Serial renderer-entry measurement. Smoke first. Reuses an existing lane result.
# Does not compile, does not edit a donor checkout, and does not score a time threshold.
set -eu
HERE=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
ROOT=${ROOT:-/home/user/h3-renderer-entry}
BIN=${BIN:-$ROOT/target/release/dui}
EVIDENCE=$ROOT/evidence
HARNESS=$ROOT/harness
WORKLOADS_SRC=${WORKLOADS_SRC:-/home/user/h3-invalidation-workloads/experiment}
PAIRED_SRC=${PAIRED_SRC:-/home/user/h3-invalidation-paired/experiment}
NODE_PATH=${NODE_PATH:-/home/user/phase/node_modules}
export NODE_PATH BIN
ASTRO_MODEL=$(find "$ROOT/target" -path '*/out/vite/astro-model.mjs' -print -quit || true)
export ASTRO_MODEL
if [ ! -x "$BIN" ]; then
  echo "scratch binary missing: $BIN" >&2
  exit 2
fi
if [ -f /tmp/invalidation-workloads.lock ]; then
  holder=$(cat /tmp/invalidation-workloads.lock)
  if kill -0 "$holder" 2>/dev/null; then
    echo "workload lock held by $holder" >&2
    exit 3
  fi
fi
if [ -f /tmp/invalidation-renderer-entry.lock ]; then
  holder=$(cat /tmp/invalidation-renderer-entry.lock)
  if kill -0 "$holder" 2>/dev/null; then
    echo "renderer-entry lock held by $holder" >&2
    exit 3
  fi
fi
echo $$ > /tmp/invalidation-renderer-entry.lock
trap 'rm -f /tmp/invalidation-renderer-entry.lock' EXIT
mkdir -p "$HARNESS" "$EVIDENCE"
python3 "$HERE/extend-runner.py" "$WORKLOADS_SRC/run.mjs" "$HARNESS/workloads-run.mjs" workloads
python3 "$HERE/extend-runner.py" "$PAIRED_SRC/run.mjs" "$HARNESS/paired-run.mjs" paired
ln -sfn "$PAIRED_SRC/probes.json" "$HARNESS/probes.json"
ln -sfn "$NODE_PATH" "$HARNESS/node_modules"

lane_ok() {
  python3 - "$1" "$2" <<'PY'
import json, sys
path, expect = sys.argv[1], int(sys.argv[2])
try:
    document = json.load(open(path))
except FileNotFoundError:
    raise SystemExit(1)
if document.get("failure"):
    raise SystemExit(1)
samples = [sample for row in document.get("rows") or [] for sample in row.get("samples") or []]
if len(samples) != expect:
    raise SystemExit(1)
for sample in samples:
    records = sample.get("rendererInvocations")
    if not isinstance(records, list) or not records:
        raise SystemExit(1)
raise SystemExit(0)
PY
}

run_workloads() {
  mode=$1
  workload=$2
  lane=$3
  dest=$4
  expect=$5
  if lane_ok "$dest/result.json" "$expect"; then
    echo "reuse $workload $mode $lane"
    return 0
  fi
  rm -rf "$dest"
  node "$WORKLOADS_SRC/prepare-config.mjs" "$mode" "$workload" "$lane" "$dest" || return $?
  node "$HARNESS/workloads-run.mjs" "$dest/config.json" || return $?
}

run_site() {
  lane=$1
  dest=$2
  expect=$3
  if lane_ok "$dest/result.json" "$expect"; then
    echo "reuse dui-site text $lane"
    return 0
  fi
  rm -rf "$dest"
  mkdir -p "$dest"
  python3 - "$dest" "$lane" "$BIN" <<'PY'
import json, sys
dest, lane, binary = sys.argv[1:]
edits = []
for index in range(1, 11):
    edits.append({
        "id": f"{index:02d}",
        "file": "index.html",
        "needle": "Make the code the single source of truth for development and UI.",
        "display": "Make the code the single source of truth for development and UI.",
        "trace": True,
    })
config = {
    "population": "historical-text",
    "deadline": 7000,
    "screen": "route:/",
    "edits": edits,
    "lane": lane,
    "binary": binary,
    "project": "/home/user/h3-invalidation-paired/checkout/site",
    "out": dest,
    "widths": [1440, 390],
}
open(dest + "/config.json", "w").write(json.dumps(config, indent=2))
PY
  node "$HARNESS/paired-run.mjs" "$dest/config.json" || return $?
}

echo "smoke astro 1440"
run_workloads support astro-paper full "$EVIDENCE/smoke/astro-1440" 1
python3 "$HERE/smoke.py" "$EVIDENCE/smoke/astro-1440/result.json"

echo "smoke astro 390"
smoke390=$EVIDENCE/smoke/astro-390
if ! lane_ok "$smoke390/result.json" 1; then
  rm -rf "$smoke390"
  node "$WORKLOADS_SRC/prepare-config.mjs" support astro-paper full "$smoke390"
  python3 - "$smoke390/config.json" <<'PY'
import json, sys
path = sys.argv[1]
config = json.load(open(path))
config["widths"] = [390]
config["out"] = path.rsplit("/", 1)[0]
open(path, "w").write(json.dumps(config, indent=2))
PY
  node "$HARNESS/workloads-run.mjs" "$smoke390/config.json"
fi
python3 "$HERE/smoke.py" "$smoke390/result.json"

echo "smoke passed"
failures=$EVIDENCE/lane-failures.txt
: > "$failures"
for workload in astro-paper shadcn-admin shadcn-store; do
  for lane in full route neutral; do
    dest=$EVIDENCE/$workload/text/$lane
    if ! run_workloads text "$workload" "$lane" "$dest" 20; then
      echo "failed $workload $lane" | tee -a "$failures"
    fi
  done
done
for lane in full route neutral; do
  dest=$EVIDENCE/dui-site/text/$lane
  if ! run_site "$lane" "$dest" 20; then
    echo "failed dui-site $lane" | tee -a "$failures"
  fi
done
python3 "$HERE/compare.py" "$EVIDENCE" "$EVIDENCE/comparison.json"
echo "drive-complete"
