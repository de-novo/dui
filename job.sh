set +e; set -uo pipefail; rc=0; U=https://github.com/de-novo/dui.git; new=4e3457a3ac659fb51f46d2c6f419bac8955a9c6e; main=04e8b3f7727c51921d65f952116eab50e7069fc5
go(){ git fetch -q --depth=1 $U $1 && git checkout -q -f --detach FETCH_HEAD || exit 1; git log -1 --format='%H %s'; }
part(){ echo "== $1"; }; short(){ command grep -E "^test result|FAILED|failed|panicked|^error|^ +-->|left:|right:" | tail -60; }
bad(){ [ "$1" = 0 ] && echo "ok" || { echo "NOT OK"; rc=1; }; }
part packages; sudo apt-get update -q >/dev/null; sudo apt-get install -y -q --no-install-recommends build-essential fonts-dejavu-core fonts-liberation pkg-config libfontconfig-dev libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1 mesa-vulkan-drivers 2>&1 | tail -n 1
go $new; part "release new"; cargo build --release --locked -p dui 2>&1 | tail -n 1; bad ${PIPESTATUS[0]}; cp target/release/dui "$OUT/dui-new"; strip "$OUT/dui-new"
part "desktop tests"; cargo test --locked --manifest-path apps/desktop/Cargo.toml 2>&1 | short; bad ${PIPESTATUS[0]}
part "desktop build"; cargo build --locked --manifest-path apps/desktop/Cargo.toml 2>&1 | tail -n 1; bad ${PIPESTATUS[0]}; cp apps/desktop/target/debug/dui-desktop "$OUT/"; strip "$OUT/dui-desktop"
part "desktop build whose snapshot also accepts checking"; python3 - <<'PY'
p='adapters/render-gpui/src/viewer/live/screens.rs';s=open(p).read()
a='            | LiveCondition::Computing\n            | LiveCondition::Checking(_) => {';b='            LiveCondition::Unchecked(_)\n            | LiveCondition::Failed(_)'
assert s.count(a)==1 and s.count(b)==1
s=s.replace(a,'            | LiveCondition::Computing => {').replace(b,'            LiveCondition::Unchecked(_)\n            | LiveCondition::Checking(_)\n            | LiveCondition::Failed(_)');open(p,'w').write(s)
PY
git diff | cat; cargo build --locked --manifest-path apps/desktop/Cargo.toml 2>&1 | tail -n 1; cp apps/desktop/target/debug/dui-desktop "$OUT/dui-desktop-checking"; strip "$OUT/dui-desktop-checking"; git checkout -q -f
part "page tests"; cargo test --locked -p dui --test followed_page > "$OUT/pages.txt" 2>&1; r=$?; short < "$OUT/pages.txt"; bad $r
go $main; part "release main"; cargo build --release --locked -p dui 2>&1 | tail -n 1; bad ${PIPESTATUS[0]}; cp target/release/dui "$OUT/dui-main"; strip "$OUT/dui-main"
exit $rc
