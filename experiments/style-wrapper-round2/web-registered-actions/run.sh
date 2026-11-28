#!/bin/sh
# Unit checks, then the loopback harness when CAPTURE=1. No published port.
set -eu
cd "$(dirname "$0")"
node --test read.test.mjs draw.test.mjs provenance.test.mjs
if [ "${CAPTURE:-}" = "1" ]; then
  node harness.mjs
fi
