#!/bin/sh
# Rebuild the opt-in reference harness from the locked research dependencies.
set -eu
root=$(CDPATH= cd -- "$(dirname "$0")/../../.." && pwd)
fixtures="$root/experiments/run39-rule-fixtures"
study="$root/experiments/style-wrapper-round2/web-action-link"
npm ci --ignore-scripts --prefix "$root/experiments/wrapper-followup/web"
npm ci --ignore-scripts --prefix "$fixtures"
node "$fixtures/prepare.mjs"
cd "$root"
NODE_PATH="$fixtures/node_modules" "$fixtures/node_modules/.bin/esbuild" \
  apps/canvas/src/features/model/modelDocument.ts --bundle --format=iife \
  --global-name=dui --outfile="$fixtures/bundle.js"
node --test "$study/replay.test.mjs"
node "$study/harness.mjs"
