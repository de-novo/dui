#!/bin/sh
# Run in a temporary copy of the previous selector-followup harness.
set -eu
cargo fetch --locked
directory=$(find "${CARGO_HOME:-$HOME/.cargo}/registry/src" -type d -name scraper-0.29.0 | head -1)
cp -R "$directory" scraper-opt-in
python3 - <<'PY'
from pathlib import Path
p=Path("scraper-opt-in/src/selector.rs")
src=p.read_text()
hook="    fn parse_has(&self)"
assert src.count(hook)==1
p.write_text(src.replace(hook,"    fn parse_nth_child_of(&self) -> bool { true }\n\n"+hook))
PY
cargo --config 'patch.crates-io.scraper.path="scraper-opt-in"' build --release --offline
python3 check.py
