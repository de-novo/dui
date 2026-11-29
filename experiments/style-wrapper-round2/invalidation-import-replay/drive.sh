#!/bin/sh
# Scratch-archive measurement for import-diagnostic replay.
# Patches a copy of the warmed checkout's syntax.rs, builds one release binary,
# and restores that source and the previous release bytes before exiting.
set -eu
HERE=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
ROOT=${ROOT:-/home/user/h3-invalidation-import-replay}
BIN=${BIN:-/home/user/h3-invalidation-paired/target/release/dui}
CHECKOUT=${CHECKOUT:-/home/user/h3-invalidation-paired/checkout}
SOURCE=${SOURCE:-/home/user/h3-invalidation-workloads/fixtures/shadcn-admin}
PIN_SYNTAX=00b4382f49549114afa5db9865de46d8a57e2d9ae42779762e547089bca714e8
EXPECTED_BIN=4917d1acd5f6ddb0148f1838c898a4d2414748df5e6a7418021771e9088efc6c
EXPECTED_HOT=068fd19c80c03d6b9eab896db777e34e403b5c0e88c4084298155ca7cd44e6df
REV=e16c87f213a5ba5e45964e9b67c792105ec74d26
FORBIDDEN_SHA=5451c13f3f0bcdcbfb70283bde8daa1032670d402263ec1bb884c681702bdd3e
TSCONFIG_SHA=23c57da26bcec4996c4168f01187840c8ec08a1d60c2dd0edad6d984f5c33680
LOCK=/tmp/invalidation-import-replay.lock
SYNTAX=$CHECKOUT/crates/dui-lang-typescript/src/syntax.rs
HOT=$CHECKOUT/crates/dui/src/viewer/hot_reload.rs
FORBIDDEN=src/features/errors/forbidden.tsx

for lock in /tmp/invalidation-workloads.lock /tmp/invalidation-renderer-entry.lock /tmp/astro-restore-control.lock /tmp/invalidation-astro-isolated.lock "$LOCK"; do
  if [ -f "$lock" ]; then
    holder=$(cat "$lock")
    if kill -0 "$holder" 2>/dev/null; then
      echo "host lock $lock held by $holder" >&2
      exit 3
    fi
  fi
done
echo $$ > "$LOCK"
restore_tree() {
  if [ -f "$ROOT/syntax.rs.pin" ]; then
    cp -p "$ROOT/syntax.rs.pin" "$SYNTAX"
  fi
  if [ -f "$ROOT/stock-dui" ]; then
    cp -p "$ROOT/stock-dui" "$BIN"
  fi
}
trap 'rm -f "$LOCK"' EXIT

mkdir -p "$ROOT/evidence"
if [ ! -x "$BIN" ]; then
  echo "measured binary missing: $BIN" >&2
  exit 4
fi
bin_sha=$(sha256sum "$BIN" | awk '{print $1}')
syntax_sha=$(sha256sum "$SYNTAX" | awk '{print $1}')
hot_sha=$(sha256sum "$HOT" | awk '{print $1}')
fixture=$(git -C "$SOURCE" rev-parse HEAD)
porcelain=$(git -C "$SOURCE" status --porcelain)
printf '%s\n' "fixture $fixture" "binary $bin_sha" "syntax $syntax_sha" "hot $hot_sha" "porcelain_bytes=$(printf '%s' "$porcelain" | wc -c)"
if [ "$fixture" != "$REV" ] || [ -n "$porcelain" ]; then
  echo "shadcn-admin fixture is not the clean pin" >&2
  exit 5
fi
if [ "$bin_sha" != "$EXPECTED_BIN" ] || [ "$syntax_sha" != "$PIN_SYNTAX" ] || [ "$hot_sha" != "$EXPECTED_HOT" ]; then
  echo "binary, syntax.rs, or invalidation overlay does not match the measured pin" >&2
  exit 5
fi
if ! grep -q "select_invalidation" "$HOT"; then
  echo "invalidation overlay is not in the checkout" >&2
  exit 5
fi
forbidden_sha=$(sha256sum "$SOURCE/$FORBIDDEN" | awk '{print $1}')
tsconfig_sha=$(sha256sum "$SOURCE/tsconfig.json" | awk '{print $1}')
if [ "$forbidden_sha" != "$FORBIDDEN_SHA" ] || [ "$tsconfig_sha" != "$TSCONFIG_SHA" ]; then
  echo "fixture bytes drifted" >&2
  exit 5
fi
cp -p "$SYNTAX" "$ROOT/syntax.rs.pin"
cp -p "$BIN" "$ROOT/stock-dui"
trap 'status=$?; trap - EXIT; restore_tree; rm -f "$LOCK"; exit "$status"' EXIT
printf '%s\n' "$hot_sha" > "$ROOT/evidence/hot-reload.sha"

fixture_dir=$(mktemp -d "$ROOT/fixture.XXXXXX")
tar -C "$SOURCE" --exclude node_modules --exclude .git -cf - . | tar -C "$fixture_dir" -xf -
export ADMIN_OUT=$ROOT
export ADMIN_PROJECT=$fixture_dir
export ADMIN_REVISION=$REV
export ADMIN_BINARY=$BIN
export ARM=stock
node "$HERE/probe.mjs"

python3 "$HERE/patch.py" --apply "$SYNTAX"
if ! grep -q 'Some("tsx" | "ts" | "css")' "$SYNTAX"; then
  echo "asset filter missing after the patch" >&2
  exit 6
fi
target=$(CDPATH= cd -- "$(dirname "$(dirname "$BIN")")" && pwd)
(
  cd "$CHECKOUT"
  CARGO_NET_OFFLINE=true cargo build --release --offline --locked -p dui --target-dir "$target"
)
cp -p "$target/release/dui" "$ROOT/replay-dui"
replay_sha=$(sha256sum "$ROOT/replay-dui" | awk '{print $1}')
if [ "$replay_sha" = "$EXPECTED_BIN" ]; then
  echo "patched binary is identical to the stock binary" >&2
  exit 6
fi
cp -p "$ROOT/syntax.rs.pin" "$SYNTAX"
export ADMIN_BINARY=$ROOT/replay-dui
export ARM=replay
node "$HERE/probe.mjs"
(
  cd "$CHECKOUT"
  CARGO_NET_OFFLINE=true cargo build --release --offline --locked -p dui --target-dir "$target"
)
cp -p "$ROOT/stock-dui" "$BIN"
after_syntax=$(sha256sum "$SYNTAX" | awk '{print $1}')
after_bin=$(sha256sum "$BIN" | awk '{print $1}')
after_hot=$(sha256sum "$HOT" | awk '{print $1}')
if [ "$after_syntax" != "$PIN_SYNTAX" ] || [ "$after_bin" != "$EXPECTED_BIN" ] || [ "$after_hot" != "$hot_sha" ]; then
  echo "checkout was not restored" >&2
  exit 7
fi

after_forbidden=$(sha256sum "$SOURCE/$FORBIDDEN" | awk '{print $1}')
after_tsconfig=$(sha256sum "$SOURCE/tsconfig.json" | awk '{print $1}')
after_porcelain=$(git -C "$SOURCE" status --porcelain)
if [ "$after_forbidden" != "$FORBIDDEN_SHA" ] || [ "$after_tsconfig" != "$TSCONFIG_SHA" ] || [ -n "$after_porcelain" ]; then
  echo "shared fixture changed" >&2
  exit 8
fi
python3 - "$ROOT" "$bin_sha" "$after_bin" "$hot_sha" <<'PY'
import json, pathlib, sys
root, stock, restored, hot = sys.argv[1:]
evidence = pathlib.Path(root, "evidence")
arms = {}
for name in ("stock", "replay"):
    arms[name] = json.loads((evidence / f"{name}.json").read_text())
summary = {
    "role": "invalidation-import-replay",
    "productPin": "0234313be1325619abf88a34d38d9b38507963cc",
    "fixture": "e16c87f213a5ba5e45964e9b67c792105ec74d26",
    "stockBinarySha256": stock,
    "restoredBinarySha256": restored,
    "replayBinarySha256": arms["replay"]["binarySha256"],
    "hotReloadSha256": hot,
    "invalidationSymbol": "select_invalidation",
    "assetExtensions": ["tsx", "ts", "css"],
    "lane": "full",
    "arms": {
        name: {
            "failure": arm.get("failure"),
            "restored": arm.get("restored"),
            "phases": {
                phase: {
                    "pass": body.get("pass"),
                    "hash": body.get("hash"),
                    "equal": body.get("equal"),
                    "diagnostics": body.get("diagnostics"),
                    "reusedFiles": body.get("reusedFiles"),
                    "parsedFiles": body.get("parsedFiles"),
                    "changedFiles": body.get("changedFiles"),
                    "absent": body.get("absent"),
                    "duplicates": body.get("duplicates"),
                    "reasons": body.get("reasons"),
                }
                for phase, body in arm.get("phases", {}).items()
            },
        }
        for name, arm in arms.items()
    },
}
(evidence / "result.json").write_text(json.dumps(summary, indent=2) + "\n")
print(json.dumps({"stock": summary["arms"]["stock"]["failure"], "replay": summary["arms"]["replay"]["failure"]}))
PY
echo "drive-complete"
