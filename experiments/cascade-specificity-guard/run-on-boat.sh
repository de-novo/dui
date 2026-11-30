#!/bin/bash
# Probe and model controls for the simplecss 0.2.2 specificity adapter.
# Does not edit /home/user/dui and does not run check:tsx-model.
set -eu
PIN=0276127126ded559680f2caae34fea582deddc8e
ROOT=/home/user/cascade-specificity-guard
EVIDENCE="$ROOT/evidence"
mkdir -p "$EVIDENCE"
{
  echo "rustc $(rustc --version)"
  echo "cargo $(cargo --version)"
  echo "node $(node --version 2>/dev/null || echo missing)"
  git -C /home/user/dui rev-parse HEAD
  git -C /home/user/dui status --porcelain
} > "$EVIDENCE/host.txt"

python3 - << 'PY'
import pathlib, subprocess

def function_at(text, name):
    start = text.index(f"fn {name}")
    brace = text.index("{", start)
    depth = 0
    for index in range(brace, len(text)):
        if text[index] == "{":
            depth += 1
        elif text[index] == "}":
            depth -= 1
            if depth == 0:
                return text[start:index + 1]
    raise SystemExit(f"unclosed {name}")

pin = "0276127126ded559680f2caae34fea582deddc8e"
blob = subprocess.check_output(
    ["git", "-C", "/home/user/dui", "show", f"{pin}:crates/dui-lang-typescript/src/style/built.rs"],
    text=True,
)
local = pathlib.Path("/home/user/cascade-specificity-guard/stock.rs").read_text()
expected = function_at(blob, "ident") + "\n\n" + function_at(blob, "simple_selector_weight") + "\n"
evidence = pathlib.Path("/home/user/cascade-specificity-guard/evidence")
if local != expected:
    (evidence / "stock-pin-expected.rs").write_text(expected)
    (evidence / "stock-pin-actual.rs").write_text(local)
    raise SystemExit("stock.rs does not match the pin")
(evidence / "stock-pin-match.txt").write_text("match\n")
print("stock.rs matches pin")
PY

export CARGO_TERM_COLOR=never
cd "$ROOT/probe"
if ! cargo build --offline --quiet; then
  cargo build --quiet
fi
./target/debug/cascade-specificity-guard-probe "$EVIDENCE/probe.json"
python3 - << 'PY'
import pathlib, re
lock = pathlib.Path("/home/user/cascade-specificity-guard/probe/Cargo.lock").read_text()
match = re.search(r'name = "simplecss"\nversion = "([^"]+)"\nsource = "[^"]+"\nchecksum = "([^"]+)"', lock)
pathlib.Path("/home/user/cascade-specificity-guard/evidence/simplecss-lock.txt").write_text(
    f"version={match.group(1)}\nchecksum={match.group(2)}\n" if match else "missing\n"
)
print(pathlib.Path("/home/user/cascade-specificity-guard/evidence/simplecss-lock.txt").read_text())
PY

# Reuse the earlier scratch only when it is detached at the pin.
SRC=/home/user/cascade-tsx-src
OUT=/home/user/cascade-tsx-out
BIN="$ROOT/bin"
mkdir -p "$BIN"
if [[ -d "$SRC/.git" ]]; then
  git -C "$SRC" rev-parse HEAD > "$EVIDENCE/scratch-head.txt"
  git -C "$SRC" status --porcelain > "$EVIDENCE/scratch-status-before.txt"
fi
if [[ -d "$OUT" ]]; then
  (cd "$OUT" && sha256sum stock-dui candidate-dui stock-count-dui candidate-count-dui 2>/dev/null || true) > "$EVIDENCE/prior-binaries.sha256"
fi

python3 "$ROOT/prepare_binaries.py"
echo "binaries ready"
TRACE="$BIN/candidate-trace-dui"
if [[ ! -f "$TRACE" ]]; then
  TRACE=""
fi
python3 "$ROOT/model_controls.py" \
  "$BIN/stock-dui" \
  "$BIN/candidate-dui" \
  "$TRACE" \
  "$EVIDENCE" \
  "$EVIDENCE/probe.json"

if [[ -d "$SRC/.git" ]]; then
  git -C "$SRC" status --porcelain > "$EVIDENCE/scratch-status-after.txt"
fi
git -C /home/user/dui status --porcelain > "$EVIDENCE/donor-status-after.txt"
git -C /home/user/dui rev-parse HEAD > "$EVIDENCE/donor-head-after.txt"
echo DONE
