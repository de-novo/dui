#!/bin/sh
# Reproduce the predicate comparison and the extractor control.
# Run from this directory on a machine that has the repository git objects,
# rustc edition 2024, python3, and npm. This script does not start a VM.
set -eu
cd "$(dirname "$0")"
mkdir -p evidence
npm ci
python3 - <<'PY'
import json, pathlib
pkg = json.loads(pathlib.Path("node_modules/lightningcss/package.json").read_text())
license = pathlib.Path("node_modules/lightningcss/LICENSE").read_text().splitlines()[:12]
pathlib.Path("evidence/license.txt").write_text(
    f"{pkg['name']} {pkg['version']}\nlicense: {pkg.get('license')}\n\n" + "\n".join(license) + "\n"
)
PY
cargo build --manifest-path baseline/Cargo.toml --release
node compare.mjs > evidence/predicate-stdout.json
cargo build --manifest-path e2e/Cargo.toml --release
./e2e/target/release/cascade-media-e2e > evidence/model.json
node project.mjs > evidence/model-summary.stdout.json
