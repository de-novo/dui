#!/bin/sh
# Build the product card bundle, check the reader, then capture on loopback Chrome.
# No archive publish and no secret files.
set -eu
cd "$(dirname "$0")/../../.."
root=$(pwd)
fix="$root/experiments/run39-rule-fixtures"
npm ci --prefix "$root/experiments/wrapper-followup/web" --ignore-scripts
cd "$fix"
if [ ! -x node_modules/.bin/esbuild ]; then
  npm ci --ignore-scripts
fi
node prepare.mjs
NODE_PATH="$fix/node_modules" "$fix/node_modules/.bin/esbuild" \
  "$root/apps/canvas/src/features/model/modelDocument.ts" \
  --bundle --format=iife --global-name=dui \
  --outfile="$fix/bundle.js"
node --test "$root/experiments/style-wrapper-round2/web-context-replay/read.test.mjs"
node "$root/experiments/style-wrapper-round2/web-context-replay/run.mjs"
