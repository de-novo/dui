#!/bin/sh
# Sequential paired saves for one workload. Does not build and does not edit a donor checkout.
set -eu
MODE=${1:?support or text}
WORKLOAD=${2:?astro-paper, shadcn-admin, or shadcn-store}
ROOT=/home/user/h3-invalidation-workloads
EXP=$ROOT/experiment
BIN=/home/user/h3-invalidation-paired/target/release/dui
export NODE_PATH=/home/user/phase/node_modules
export BIN
ASTRO_MODEL=$(find /home/user/h3-invalidation-paired/target -path '*/out/vite/astro-model.mjs' -print -quit)
export ASTRO_MODEL
ln -sfn /home/user/phase/node_modules "$EXP/node_modules"
if [ -f /tmp/invalidation-workloads.lock ]; then
  holder=$(cat /tmp/invalidation-workloads.lock)
  if kill -0 "$holder" 2>/dev/null; then
    echo "timing lock held by $holder" >&2
    exit 3
  fi
fi
echo $$ > /tmp/invalidation-workloads.lock
trap 'rm -f /tmp/invalidation-workloads.lock' EXIT
case $MODE in
  support) lanes=full ;;
  text) lanes="full route neutral" ;;
  *) echo "unknown mode $MODE" >&2; exit 2 ;;
esac
if [ "$MODE" = "text" ]; then
  support=$ROOT/evidence/$WORKLOAD/support/full/result.json
  if [ ! -f "$support" ]; then
    echo "support result missing: $support" >&2
    exit 4
  fi
  node --input-type=module -e '
    import fs from "node:fs";
    const result = JSON.parse(fs.readFileSync(process.argv[1], "utf8"));
    const samples = (result.rows ?? []).flatMap((row) => row.samples ?? []);
    const visible = samples.length > 0 && samples.every((sample) => sample.visible);
    const agrees = samples.length > 0 && samples.every((sample) => sample.modelAgrees);
    if (result.failure || !visible) {
      console.error("support did not show the marker");
      process.exit(4);
    }
    if (!agrees && process.argv[2] !== "shadcn-admin") {
      console.error("support modelAgrees is false; refusing the ten-edit loop");
      process.exit(5);
    }
    if (!agrees) {
      console.error("blocker: shadcn-admin fresh map keeps four asset diagnostics the watcher drops; measuring without a speed claim");
    }
  ' "$support" "$WORKLOAD"
fi
for lane in $lanes; do
  dest=$ROOT/evidence/$WORKLOAD/$MODE/$lane
  node "$EXP/prepare-config.mjs" "$MODE" "$WORKLOAD" "$lane" "$dest"
  node "$EXP/run.mjs" "$dest/config.json"
done
if [ "$MODE" = "text" ]; then
  python3 "$EXP/score.py" "$ROOT/evidence/$WORKLOAD/text"
fi
echo "drive-complete $MODE $WORKLOAD"
