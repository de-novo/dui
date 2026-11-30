#!/bin/sh
# One opt-in /403 replay cohort. Does not build, and does not edit a donor checkout.
set -eu
if [ "${1:-}" != "--opt-in" ]; then
  echo "browser verifier is opt-in; pass --opt-in" >&2
  exit 2
fi
HERE=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
cd "$HERE"
ln -sfn /home/user/phase/node_modules "$HERE/node_modules"
ROOT=${ROOT:-/home/user/h3-admin-replay-timing}
mkdir -p "$ROOT"
SOURCE=${SOURCE:-/home/user/h3-invalidation-workloads/fixtures/shadcn-admin}
BIN_DEFAULT=${BIN_DEFAULT:-/home/user/h3-invalidation-import-replay/replay-dui}
EXPECTED=f540b5cfe109649c6c684f24b2f067a198076c211251379e9e4104fb67415431
REV=e16c87f213a5ba5e45964e9b67c792105ec74d26
FORBIDDEN_SHA=5451c13f3f0bcdcbfb70283bde8daa1032670d402263ec1bb884c681702bdd3e
TSCONFIG_SHA=23c57da26bcec4996c4168f01187840c8ec08a1d60c2dd0edad6d984f5c33680
STOCK=/home/user/h3-invalidation-paired/target/release/dui
SYNTAX=/home/user/h3-invalidation-paired/checkout/crates/dui-lang-typescript/src/syntax.rs
HOT=/home/user/h3-invalidation-paired/checkout/crates/dui/src/viewer/hot_reload.rs
DONOR=/home/user/dui
LOCK=/tmp/invalidation-admin-replay-timing.lock
export NODE_PATH=${NODE_PATH:-/home/user/phase/node_modules}

for lock in /tmp/invalidation-workloads.lock /tmp/invalidation-renderer-entry.lock /tmp/astro-restore-control.lock /tmp/invalidation-astro-isolated.lock /tmp/invalidation-import-replay.lock "$LOCK"; do
  if [ -f "$lock" ]; then
    holder=$(cat "$lock")
    if kill -0 "$holder" 2>/dev/null; then
      echo "host lock $lock held by $holder" >&2
      exit 3
    fi
  fi
done
if ps -eo pid,cmd | awk '/[d]ui serve|[r]eplay-dui|[g]oogle-chrome|[c]hromium/ { found=1 } END { exit found ? 0 : 1 }'; then
  echo "a dui or browser process is already running" >&2
  ps -eo pid,cmd | awk '/[d]ui serve|[r]eplay-dui|[g]oogle-chrome|[c]hromium/' >&2
  exit 3
fi
echo $$ > "$LOCK"
trap 'rm -f "$LOCK"' EXIT

sha() {
  if [ -f "$1" ]; then sha256sum "$1" | awk '{print $1}'; else echo missing; fi
}
rev_of() {
  if [ -d "$1/.git" ]; then git -C "$1" rev-parse HEAD; else echo missing; fi
}
porcelain_of() {
  if [ -d "$1/.git" ]; then git -C "$1" status --porcelain; fi
}

BIN=$BIN_DEFAULT
if [ ! -f "$BIN" ]; then
  echo "prebuilt path missing; searching the import-replay scratch for the pinned hash" >&2
  found=
  for candidate in $(find /home/user/h3-invalidation-import-replay -type f \( -name replay-dui -o -name dui \) 2>/dev/null || true); do
    if [ "$(sha "$candidate")" = "$EXPECTED" ]; then
      found=$candidate
      break
    fi
  done
  if [ -z "$found" ]; then
    echo "blocker: replay binary $EXPECTED is not at $BIN_DEFAULT and no same-hash file exists under /home/user/h3-invalidation-import-replay. Refusing to rebuild." >&2
    exit 4
  fi
  BIN=$found
fi
if [ "$(sha "$BIN")" != "$EXPECTED" ]; then
  echo "blocker: $BIN sha256 is $(sha "$BIN"), not the pinned replay binary. Refusing to rebuild." >&2
  exit 4
fi
if [ ! -x "$BIN" ]; then
  cp -p "$BIN" "$ROOT/replay-dui"
  chmod u+x "$ROOT/replay-dui"
  BIN=$ROOT/replay-dui
  if [ "$(sha "$BIN")" != "$EXPECTED" ]; then
    echo "blocker: copied replay binary hash drifted" >&2
    exit 4
  fi
fi

fixture_rev=$(rev_of "$SOURCE")
fixture_porcelain=$(porcelain_of "$SOURCE")
forbidden_sha=$(sha "$SOURCE/src/features/errors/forbidden.tsx")
tsconfig_sha=$(sha "$SOURCE/tsconfig.json")
if [ "$fixture_rev" != "$REV" ] || [ -n "$fixture_porcelain" ] || [ "$forbidden_sha" != "$FORBIDDEN_SHA" ] || [ "$tsconfig_sha" != "$TSCONFIG_SHA" ]; then
  echo "shadcn-admin fixture is not the clean pin" >&2
  exit 5
fi

mkdir -p "$ROOT/evidence"
before=$ROOT/evidence/pins-before.txt
{
  echo "replay $(sha "$BIN")"
  echo "stock $(sha "$STOCK")"
  echo "syntax $(sha "$SYNTAX")"
  echo "hot $(sha "$HOT")"
  echo "donor $(rev_of "$DONOR")"
  echo "fixture $fixture_rev"
  echo "forbidden $forbidden_sha"
  echo "tsconfig $tsconfig_sha"
} > "$before"

fixture=$(mktemp -d "$ROOT/fixture.XXXXXX")
case "$fixture" in
  /home/user/h3-admin-replay-timing/fixture.*) ;;
  *) echo "refusing fixture path $fixture" >&2; exit 5 ;;
esac
tar -C "$SOURCE" --exclude node_modules --exclude .git -cf - . | tar -C "$fixture" -xf -
cp -p "$fixture/src/features/errors/forbidden.tsx" "$ROOT/forbidden.tsx.pin"
restore_fixture() {
  if [ -f "$ROOT/forbidden.tsx.pin" ] && [ -d "$fixture" ]; then
    cp -p "$ROOT/forbidden.tsx.pin" "$fixture/src/features/errors/forbidden.tsx"
  fi
}
trap 'status=$?; trap - EXIT; restore_fixture; rm -f "$LOCK"; exit "$status"' EXIT

export PROJECT=$fixture
export BIN
run_probe() {
  mode=$1
  lane=$2
  export OUT=$3
  mkdir -p "$OUT"
  node "$HERE/probe.mjs" --opt-in "$mode" "$lane"
}

run_probe verifier full "$ROOT/evidence/verifier"
node --input-type=module -e '
import { verifierPasses } from "./score.mjs";
import fs from "node:fs";
const doc = JSON.parse(fs.readFileSync(process.argv[1], "utf8"));
if (!verifierPasses(doc)) {
  console.error("opt-in verifier did not pass; refusing the text cohort");
  process.exit(4);
}
console.log("verifier-pass");
' "$ROOT/evidence/verifier/result.json"
for lane in full route neutral; do
  if [ "$(sha "$fixture/src/features/errors/forbidden.tsx")" != "$FORBIDDEN_SHA" ]; then
    echo "scratch title drifted before $lane" >&2
    exit 8
  fi
  run_probe text "$lane" "$ROOT/evidence/text/$lane"
done
node "$HERE/score.mjs" --write "$ROOT/evidence/text"

after_forbidden=$(sha "$SOURCE/src/features/errors/forbidden.tsx")
after_tsconfig=$(sha "$SOURCE/tsconfig.json")
after_porcelain=$(porcelain_of "$SOURCE")
after_used=$(sha "$BIN")
after_default=$(sha "$BIN_DEFAULT")
after_stock=$(sha "$STOCK")
after_syntax=$(sha "$SYNTAX")
after_hot=$(sha "$HOT")
after_donor=$(rev_of "$DONOR")
before_stock=$(awk '$1=="stock"{print $2}' "$before")
before_syntax=$(awk '$1=="syntax"{print $2}' "$before")
before_hot=$(awk '$1=="hot"{print $2}' "$before")
before_donor=$(awk '$1=="donor"{print $2}' "$before")
if [ "$after_forbidden" != "$FORBIDDEN_SHA" ] || [ "$after_tsconfig" != "$TSCONFIG_SHA" ] || [ -n "$after_porcelain" ]; then
  echo "shared fixture changed" >&2
  exit 8
fi
if [ "$after_used" != "$EXPECTED" ] || { [ -f "$BIN_DEFAULT" ] && [ "$after_default" != "$EXPECTED" ]; } || [ "$after_stock" != "$before_stock" ] || [ "$after_syntax" != "$before_syntax" ] || [ "$after_hot" != "$before_hot" ] || [ "$after_donor" != "$before_donor" ]; then
  echo "pinned binary, checkout, or donor revision changed" >&2
  exit 8
fi
{
  echo "replay $after_used"
  echo "stock $after_stock"
  echo "syntax $after_syntax"
  echo "hot $after_hot"
  echo "donor $after_donor"
  echo "forbidden $after_forbidden"
  echo "tsconfig $after_tsconfig"
  echo "scratch $(sha "$fixture/src/features/errors/forbidden.tsx")"
} > "$ROOT/evidence/pins-after.txt"
echo "drive-complete"
