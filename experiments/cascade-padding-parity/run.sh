#!/bin/sh
# Reproduce the padding model pairing. Does not start a VM.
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
export CASCADE_PADDING_EXPAND="$PWD/expand.mjs"
./harness/target/release/cascade-padding-parity > evidence/paired.json
node project.mjs
python3 - <<'PY'
import json
import pathlib
pkg = json.loads(pathlib.Path("node_modules/lightningcss/package.json").read_text())
license = pathlib.Path("node_modules/lightningcss/LICENSE").read_text().splitlines()[:12]
pathlib.Path("evidence/license.txt").write_text(
    f"{pkg['name']} {pkg['version']}\nlicense: {pkg.get('license')}\n\n" + "\n".join(license) + "\n"
)
PY
