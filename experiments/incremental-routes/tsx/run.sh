#!/bin/sh
# Run on the research VM after the patched binary and both temporary source trees are ready.
set -eu
cd "${1:-/tmp/study}"
for pair in admin:full admin:shard store:shard store:full; do
  app=${pair%:*}
  mode=${pair#*:}
  python3 config.py "$PWD" "$app" "$mode" measured 10 1440,390 > "run-$app-$mode.json"
  DUI_ROUTE_MODE="$mode" node route-trace.mjs "run-$app-$mode.json" > "run-$app-$mode.log" 2>&1
done
