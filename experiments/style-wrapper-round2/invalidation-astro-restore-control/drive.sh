#!/bin/sh
# Copy the pinned AstroPaper tree into this scratch and run the restore control.
# Does not write the donor checkout, the workloads fixture, or /home/user/dui.
set -eu
ROOT=/home/user/h3-astro-restore-control
BIN=/home/user/h3-invalidation-paired/target/release/dui
REV=217c4e3362aa481951a6e1cc8ebde4a468f1074c
EXPECTED=4917d1acd5f6ddb0148f1838c898a4d2414748df5e6a7418021771e9088efc6c
LOCK=/tmp/astro-restore-control.lock
export NODE_PATH=/home/user/phase/node_modules
export BIN
export OUT=$ROOT/evidence
export PROJECT=$ROOT/fixture

if [ -f "$LOCK" ]; then
  holder=$(cat "$LOCK")
  if kill -0 "$holder" 2>/dev/null; then
    echo "restore-control lock held by $holder" >&2
    exit 3
  fi
fi
echo $$ > "$LOCK"
trap 'rm -f "$LOCK"' EXIT

actual=$(sha256sum "$BIN" | awk '{print $1}')
if [ "$actual" != "$EXPECTED" ]; then
  echo "binary $actual is not the pinned renderer" >&2
  exit 4
fi

pick=""
for candidate in /home/user/h3-invalidation-workloads/fixtures/astro-paper /home/user/astro-paper; do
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
echo "source $pick index $before_pick"

rm -rf "$PROJECT"
mkdir -p "$PROJECT" "$OUT"
# Node ESM does not resolve NODE_PATH. The phase store is the Playwright Core the earlier runs used.
ln -sfn /home/user/phase/node_modules "$ROOT/node_modules"
# The pinned checkout keeps node_modules. The map reads source and dist, so the scratch copy leaves that store behind.
tar -C "$pick" --exclude node_modules -cf - . | tar -C "$PROJECT" -xf -
set +e
node "$ROOT/probe.mjs"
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
