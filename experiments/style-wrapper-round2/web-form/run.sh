#!/bin/sh
# Build the production card in a scratch tree and capture control.edit. Loopback only.
set -eu
here=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
repo=$(CDPATH= cd -- "$here/../../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"; rm -f "$here/bundle.js"' EXIT
mkdir -p "$work/apps/canvas/src/features/model" "$work/schemas"
cp "$repo/apps/canvas/src/features/model/modelDocument.ts" "$work/apps/canvas/src/features/model/modelDocument.ts"
cp "$repo/schemas/source-model.v1.schema.json" "$work/schemas/source-model.v1.schema.json"
modules=${MODULES:-/tmp/web-form-modules}
if [ ! -x "$modules/node_modules/esbuild/bin/esbuild" ]; then
  mkdir -p "$modules"
  npm install --no-audit --no-fund --prefix "$modules" ajv@8.20.0 esbuild@0.28.2
fi
ln -s "$modules/node_modules" "$work/node_modules"
"$modules/node_modules/esbuild/bin/esbuild" \
  "$work/apps/canvas/src/features/model/modelDocument.ts" \
  --bundle --format=iife --global-name=dui \
  --outfile="$here/bundle.js"
node --test "$here/fields.test.mjs"
CAPTURE_VM=${CAPTURE_VM:-} node "$here/capture.mjs"
