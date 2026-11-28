#!/bin/sh
# Local checks only. Chrome capture runs on the released research desktop.
set -eu
cd "$(dirname "$0")"
node --test variant.test.mjs
node prepare.mjs
