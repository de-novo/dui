#!/bin/sh
# On an already running VM. Does not create, fork, resume, or stop one.
set -eu
here=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
cd "$here"
if uname -s | grep -q Darwin; then
  echo "refusing capture on Mac" >&2
  exit 2
fi
exec node capture.mjs
