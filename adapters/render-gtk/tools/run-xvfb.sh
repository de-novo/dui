#!/bin/sh
set -eu
export GDK_BACKEND=x11
export NO_AT_BRIDGE=1
export GTK_A11Y=none
num=$((80 + $$ % 40))
Xvfb ":$num" -screen 0 1440x920x24 -nolisten tcp >/tmp/dui-gtk-xvfb.log 2>&1 &
pid=$!
trap 'kill $pid 2>/dev/null || true' EXIT
export DISPLAY=":$num"
sleep 0.5
python3 -u /work/adapters/render-gtk/tools/gtk_batch.py "$@"
