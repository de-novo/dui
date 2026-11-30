#!/bin/sh
# Reproduce the model pairing. Does not start a VM.
# Requires the repository git objects, rustc edition 2024, python3, and npm.
set -eu
cd "$(dirname "$0")"
mkdir -p evidence
npm ci
node write-fixtures.mjs
python3 materialize.py
{
  echo "rustc $(rustc --version)"
  echo "cargo $(cargo --version)"
  echo "node $(node --version)"
  echo "npm $(npm --version)"
  echo "python $(python3 --version)"
  echo "commit $(git rev-parse HEAD)"
} > evidence/toolchain.txt
cargo build --manifest-path harness/Cargo.toml --release
BIN="./harness/target/release/cascade-media-model-parity"
CASCADE_MEDIA_MODE=capture "$BIN" > evidence/capture.json
node prepare-map.mjs
CASCADE_MEDIA_MODE=map CASCADE_MEDIA_MAP="$PWD/evidence/decision-map.json" "$BIN" > evidence/paired.json
node project.mjs
python3 - <<'PY'
import json, pathlib
pkg = json.loads(pathlib.Path("node_modules/lightningcss/package.json").read_text())
license = pathlib.Path("node_modules/lightningcss/LICENSE").read_text().splitlines()[:12]
pathlib.Path("evidence/license.txt").write_text(
    f"{pkg['name']} {pkg['version']}\nlicense: {pkg.get('license')}\n\n" + "\n".join(license) + "\n"
)
PY
