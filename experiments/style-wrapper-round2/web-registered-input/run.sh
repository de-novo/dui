#!/bin/sh
# Bundle the production card, test the registry path, and capture on loopback.
set -eu
here=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
repo=$(CDPATH= cd -- "$here/../../.." && pwd)
mkdir -p "$here/evidence"
{
  echo "date $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  uname -a
  node -v
} > "$here/evidence/host.txt"

if [ -z "${CHROME:-}" ]; then
  for candidate in \
    /usr/bin/google-chrome \
    /usr/bin/google-chrome-stable \
    /usr/bin/chromium \
    /usr/bin/chromium-browser \
    /home/user/chrome-linux64/chrome
  do
    if [ -x "$candidate" ]; then
      CHROME=$candidate
      break
    fi
  done
fi

if [ -z "${CHROME:-}" ]; then
  echo "installed chrome missing; fetching Chrome for Testing" | tee -a "$here/evidence/host.txt"
  tmp=$(mktemp -d)
  if ! curl -fsSL -o "$tmp/versions.json" https://googlechromelabs.github.io/chrome-for-testing/last-known-good-versions-with-downloads.json; then
    echo "chrome-for-testing index failed" | tee "$here/evidence/blocker.txt"
    exit 2
  fi
  node -e '
    const fs = require("fs");
    const data = JSON.parse(fs.readFileSync(process.argv[1], "utf8"));
    const channel = data.channels && data.channels.Stable;
    const item = channel && channel.downloads && channel.downloads.chrome && channel.downloads.chrome.find((entry) => entry.platform === "linux64");
    if (!item) process.exit(2);
    fs.writeFileSync(process.argv[2], channel.version + "\n" + item.url + "\n");
  ' "$tmp/versions.json" "$tmp/choice.txt" || {
    echo "chrome-for-testing has no linux64 stable build" | tee "$here/evidence/blocker.txt"
    exit 2
  }
  version=$(sed -n 1p "$tmp/choice.txt")
  url=$(sed -n 2p "$tmp/choice.txt")
  echo "chrome-for-testing $version $url" | tee -a "$here/evidence/host.txt"
  if ! curl -fL --retry 2 -o "$tmp/chrome.zip" "$url"; then
    echo "chrome-for-testing download failed" | tee "$here/evidence/blocker.txt"
    exit 2
  fi
  python3 - "$tmp/chrome.zip" /home/user << 'PY'
import sys, zipfile
zipfile.ZipFile(sys.argv[1]).extractall(sys.argv[2])
PY
  CHROME=/home/user/chrome-linux64/chrome
  chmod +x "$CHROME" || true
fi

if [ ! -x "$CHROME" ]; then
  echo "chrome executable missing at $CHROME" | tee "$here/evidence/blocker.txt"
  exit 2
fi
echo "CHROME $CHROME" | tee -a "$here/evidence/host.txt"
"$CHROME" --version >> "$here/evidence/host.txt" 2>&1 || {
  echo "chrome --version failed" | tee "$here/evidence/blocker.txt"
  exit 2
}
export CHROME

work=$(mktemp -d)
trap 'rm -rf "$work"; rm -f "$here/bundle.js"' EXIT
mkdir -p "$work/apps/canvas/src/features/model" "$work/schemas"
cp "$repo/apps/canvas/src/features/model/modelDocument.ts" "$work/apps/canvas/src/features/model/modelDocument.ts"
cp "$repo/schemas/source-model.v1.schema.json" "$work/schemas/source-model.v1.schema.json"
modules=${MODULES:-/tmp/web-registered-input-modules}
if [ ! -x "$modules/node_modules/esbuild/bin/esbuild" ]; then
  mkdir -p "$modules"
  npm install --no-audit --no-fund --prefix "$modules" ajv@8.20.0 esbuild@0.28.2
fi
ln -s "$modules/node_modules" "$work/node_modules"
"$modules/node_modules/esbuild/bin/esbuild" \
  "$work/apps/canvas/src/features/model/modelDocument.ts" \
  --bundle --format=iife --global-name=dui \
  --outfile="$here/bundle.js"
set +e
node --test "$here/read.test.mjs" > "$here/evidence/test.txt"
status=$?
set -e
cat "$here/evidence/test.txt"
if [ "$status" -ne 0 ]; then exit "$status"; fi
CAPTURE_VM=${CAPTURE_VM:-} node "$here/capture.mjs"
