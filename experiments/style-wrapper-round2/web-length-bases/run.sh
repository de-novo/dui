#!/bin/sh
# Run on the forms VM after the source tree is in place. Does not start a VM.
set -eu
here=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
cd "$here"
node --test read.test.mjs
if uname -s | grep -q Darwin; then
  echo "refusing capture on Mac" >&2
  exit 2
fi
node capture.mjs
