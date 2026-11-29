#!/bin/bash
# Run the GTK grid probe inside the Linux sandbox. No network publish, no secrets.
set -eu
set -o pipefail
DIR=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$DIR/../../.." && pwd)
cd "$ROOT"
export GTK_A11Y=none
export NO_AT_BRIDGE=1
export GSK_RENDERER="${GSK_RENDERER:-cairo}"
export GDK_BACKEND="${GDK_BACKEND:-x11}"
if [[ -f "$HOME/opt/gtk-user/env.sh" ]]; then
  # shellcheck disable=SC1090
  source "$HOME/opt/gtk-user/env.sh"
fi
EVIDENCE="$DIR/evidence"
mkdir -p "$EVIDENCE"
if [[ "${1:-}" != "--inner" ]]; then
  bash "$DIR/prepare.sh" | tee -a "$EVIDENCE/commands.log"
  if [[ -z "${DISPLAY:-}" ]]; then
    if command -v xvfb-run >/dev/null; then
      exec xvfb-run -a -s "-screen 0 3200x2000x24" bash "$DIR/run.sh" --inner
    fi
    echo "display-blocker: no DISPLAY and xvfb-run is absent" | tee "$EVIDENCE/display-blocker.txt"
    exit 2
  fi
fi
{
  echo "inner $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "DISPLAY=${DISPLAY:-}"
  echo "WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-}"
  echo "GDK_BACKEND=${GDK_BACKEND:-}"
  echo "GSK_RENDERER=${GSK_RENDERER:-}"
  echo "command=node --test lower.test.mjs gate.test.mjs score.test.mjs"
} >> "$EVIDENCE/commands.log"
rm -rf "$EVIDENCE/png" "$EVIDENCE/probe-error.json" "$EVIDENCE/native-placement.json" \
  "$EVIDENCE/neutral-fact.json" "$EVIDENCE/target-fixture.json" "$EVIDENCE/changed-fixture.json" \
  "$EVIDENCE/withheld-css.json" "$EVIDENCE/lower-summary.json" \
  "$EVIDENCE/scale-1.json" "$EVIDENCE/scale-2.json" "$EVIDENCE/report.json"
set -e
node --test "$DIR/lower.test.mjs" "$DIR/gate.test.mjs" "$DIR/score.test.mjs" | tee -a "$EVIDENCE/node-test.log"
echo "command=python3 probe.py extract --scale 1" >> "$EVIDENCE/commands.log"
GDK_SCALE=1 GTK_GRID_NATIVE_SCALE_APPLIED= python3 "$DIR/probe.py" extract --scale 1 | tee -a "$EVIDENCE/commands.log"
test -s "$EVIDENCE/native-placement.json"
echo "command=node lower.mjs" >> "$EVIDENCE/commands.log"
node "$DIR/lower.mjs" | tee -a "$EVIDENCE/commands.log"
test -s "$EVIDENCE/target-fixture.json"
test -s "$EVIDENCE/changed-fixture.json"
echo "command=python3 probe.py realize --scale 1" >> "$EVIDENCE/commands.log"
GDK_SCALE=1 GTK_GRID_NATIVE_SCALE_APPLIED= python3 "$DIR/probe.py" realize --scale 1 | tee -a "$EVIDENCE/commands.log"
test -s "$EVIDENCE/scale-1.json"
echo "command=python3 probe.py realize --scale 2" >> "$EVIDENCE/commands.log"
set +e
GDK_SCALE=2 GTK_GRID_NATIVE_SCALE_APPLIED= python3 "$DIR/probe.py" realize --scale 2 | tee -a "$EVIDENCE/commands.log"
echo "scale2_exit=$?" >> "$EVIDENCE/commands.log"
node "$DIR/score.mjs" | tee -a "$EVIDENCE/commands.log"
score_exit=$?
echo "score_exit=$score_exit" >> "$EVIDENCE/commands.log"
set -e
echo "run-done $(date -u +%Y-%m-%dT%H:%M:%SZ)" >> "$EVIDENCE/commands.log"
exit "$score_exit"
