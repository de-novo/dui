#!/bin/sh
set -eu
cd "${1:-/tmp/study}"
for a in admin store; do
  python3 config.py "$PWD" "$a" shard direct 10 1440,390 >"direct-$a.json"
  DUI_ROUTE_MODE=shard node direct-trace.mjs "direct-$a.json" >"direct-$a.log" 2>&1
done
