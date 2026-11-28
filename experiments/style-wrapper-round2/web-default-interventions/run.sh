#!/bin/sh
# Rebuild the product card from tracked source, then run the causal harness.
# Loopback Chrome only. No archive publish and no secret files.
set -eu
cd "$(dirname "$0")/../../.."
root=$(pwd)
fix="$root/experiments/run39-rule-fixtures"
cd "$fix"
npm ci --ignore-scripts
node prepare.mjs
NODE_PATH="$fix/node_modules" "$fix/node_modules/.bin/esbuild" \
  "$root/apps/canvas/src/features/model/modelDocument.ts" \
  --bundle --format=iife --global-name=dui \
  --outfile="$fix/bundle.js"
node --test "$root/experiments/style-wrapper-round2/web-default-interventions/operations.test.mjs"
node "$root/experiments/style-wrapper-round2/web-default-interventions/harness.mjs"
