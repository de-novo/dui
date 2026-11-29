#!/bin/sh
# Build a new scratch binary. Does not write the donor checkout or the historical scratch.
set -eu
HERE=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
ROOT=${ROOT:-/home/user/h3-renderer-entry}
SRC=${SRC:-/home/user/h3-invalidation-paired/checkout}
OVERLAY=${OVERLAY:-/home/user/h3-invalidation-paired/experiment/overlay.py}
TARGET_SRC=${TARGET_SRC:-/home/user/h3-invalidation-paired/target}
case $ROOT in
  /home/user/dui|/home/user/dui/*|/home/user/astro-paper|/home/user/astro-paper/*|/home/user/h3-invalidation-paired|/home/user/h3-invalidation-paired/*)
    echo "refusing to build in $ROOT" >&2
    exit 2
    ;;
esac
if [ ! -d "$SRC/apps/canvas" ]; then
  echo "scratch source missing: $SRC" >&2
  exit 2
fi
mkdir -p "$ROOT"
if [ ! -d "$ROOT/checkout/apps/canvas" ]; then
  cp -a "$SRC" "$ROOT/checkout"
fi
if [ ! -d "$ROOT/target" ] && [ -d "$TARGET_SRC" ]; then
  cp -a "$TARGET_SRC" "$ROOT/target"
fi
hot="$ROOT/checkout/crates/dui/src/viewer/hot_reload.rs"
if ! grep -q "fn select_invalidation" "$hot"; then
  python3 "$OVERLAY" "$ROOT/checkout"
fi
document="$ROOT/checkout/apps/canvas/src/features/model/modelDocument.ts"
if ! grep -q "function renderDomInstrumented" "$document"; then
  python3 "$HERE/instrument.py" "$ROOT/checkout"
fi
# A copied target bakes the previous checkout into the build script. A content
# change makes Cargo compile this checkout's path into that script.
stamp="$ROOT/checkout/crates/dui/build.rs"
if ! grep -q "renderer-entry scratch checkout" "$stamp"; then
  printf '\n// renderer-entry scratch checkout\n' >> "$stamp"
fi
export CARGO_TARGET_DIR=$ROOT/target
cd "$ROOT/checkout"
cargo build --release --locked -p dui
if ! grep -a -q "__duiRendererInvocations" "$ROOT/target/release/dui"; then
  echo "scratch binary is missing renderer instrumentation" >&2
  exit 2
fi
sha256sum "$ROOT/target/release/dui"
