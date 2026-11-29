#!/bin/sh
# Serial full/route/neutral restore-gated AstroPaper run.
# Reuses the renderer-entry binary. Does not write a donor checkout or /home/user/dui.
set -eu
HERE=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
ROOT=${ROOT:-/home/user/h3-astro-isolated}
BIN=${BIN:-/home/user/h3-renderer-entry/target/release/dui}
REV=217c4e3362aa481951a6e1cc8ebde4a468f1074c
LOCK=/tmp/invalidation-astro-isolated.lock
export NODE_PATH=/home/user/phase/node_modules
export BIN
export OUT=$ROOT/evidence
export PROJECT=$ROOT/fixture
export OVERLAY=/home/user/h3-invalidation-paired/experiment/overlay.py
export HOT=/home/user/h3-renderer-entry/checkout/crates/dui/src/viewer/hot_reload.rs
export ASTRO_MODEL
ASTRO_MODEL=$(find /home/user/h3-renderer-entry/target -path '*/out/vite/astro-model.mjs' -print -quit || true)
export ASTRO_MODEL

for lock in /tmp/invalidation-workloads.lock /tmp/invalidation-renderer-entry.lock /tmp/astro-restore-control.lock /tmp/invalidation-astro-isolated.lock; do
  if [ -f "$lock" ]; then
    holder=$(cat "$lock")
    if kill -0 "$holder" 2>/dev/null; then
      echo "timing host lock $lock held by $holder" >&2
      exit 3
    fi
  fi
done
echo $$ > "$LOCK"
trap 'rm -f "$LOCK"' EXIT

if [ ! -x "$BIN" ]; then
  echo "renderer-entry binary missing: $BIN" >&2
  exit 4
fi
if ! grep -a -q "__duiRendererInvocations" "$BIN"; then
  echo "renderer-entry binary has no instance recorder" >&2
  exit 4
fi

pick=""
for candidate in /home/user/astro-paper /home/user/h3-invalidation-workloads/fixtures/astro-paper; do
  if [ ! -d "$candidate/.git" ]; then
    continue
  fi
  head=$(git -C "$candidate" rev-parse HEAD)
  porcelain=$(git -C "$candidate" status --porcelain)
  echo "candidate $candidate $head porcelain_bytes=$(printf '%s' "$porcelain" | wc -c)"
  if [ "$head" = "$REV" ] && [ -z "$porcelain" ]; then
    pick=$candidate
    break
  fi
done
if [ -z "$pick" ]; then
  echo "no clean pinned AstroPaper checkout" >&2
  exit 5
fi

index=src/pages/index.astro
before_pick=$(sha256sum "$pick/$index" | awk '{print $1}')
before_donor=$(sha256sum /home/user/astro-paper/$index | awk '{print $1}')
before_work=$(sha256sum /home/user/h3-invalidation-workloads/fixtures/astro-paper/$index | awk '{print $1}')
echo "source $pick index $before_pick astro_model=${ASTRO_MODEL:-missing}"

rm -rf "$PROJECT"
mkdir -p "$PROJECT" "$OUT"
ln -sfn /home/user/phase/node_modules "$ROOT/node_modules"
tar -C "$pick" --exclude node_modules -cf - . | tar -C "$PROJECT" -xf -
set +e
node "$HERE/probe.mjs"
status=$?
set -e

after_pick=$(sha256sum "$pick/$index" | awk '{print $1}')
after_donor=$(sha256sum /home/user/astro-paper/$index | awk '{print $1}')
after_work=$(sha256sum /home/user/h3-invalidation-workloads/fixtures/astro-paper/$index | awk '{print $1}')
after_copy=$(sha256sum "$PROJECT/$index" | awk '{print $1}')
printf '%s\n' "$before_pick $after_pick" "$before_donor $after_donor" "$before_work $after_work" "$after_copy" > "$OUT/source-sha.txt"
if [ "$before_pick" != "$after_pick" ] || [ "$before_donor" != "$after_donor" ] || [ "$before_work" != "$after_work" ]; then
  echo "a source checkout changed" >&2
  exit 6
fi
if [ "$after_copy" != "$before_pick" ]; then
  echo "scratch fixture was not restored" >&2
  exit 7
fi
exit "$status"
