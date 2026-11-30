#!/bin/sh
# Opt-in GTK 4.24.1 RTL inline capture runner reusing ../gtk-flow-inline/run.sh.
set -eu
work=$1
exec sh "$(dirname "$0")/../gtk-flow-inline/run.sh" \
    "$work" \
    "$work/repo/experiments/style-wrapper-round2/gtk-flow-inline-rtl/authored.json" \
    out-rtl
