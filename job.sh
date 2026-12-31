set +e; set -uo pipefail; rc=0
new=6acadc59a84c666fd411ef6f979f85fde30b6658; both=5a6007dba61ea05554e99d7b36282a53e637d571; U=https://github.com/de-novo/dui.git
go(){ git fetch -q --depth=1 $U $1 && git checkout -q -f --detach FETCH_HEAD || exit 1; git log -1 --format='%H %s'; }
part(){ echo "== $1"; }; short(){ command grep -E "^test result|FAILED|failed|panicked|^error|^warning: unused|^ +-->|left:|right:" | tail -${1:-60}; }
bad(){ [ "$1" = 0 ] && echo "ok" || { echo "NOT OK"; rc=1; }; }
go $new; sudo apt-get update -q >/dev/null; sudo apt-get install -y -q --no-install-recommends build-essential fonts-dejavu-core fonts-liberation pkg-config libfontconfig-dev libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1 mesa-vulkan-drivers >/dev/null 2>&1
part units; cargo test --locked -p dui --bin dui viewer::live 2>&1 | short; bad ${PIPESTATUS[0]}
part rules; cargo run -q --locked -p dui-check --example worker-rules 2>&1 | tail -5; bad ${PIPESTATUS[0]}
part pages; cargo test --locked -p dui --test followed_page > "$OUT/pages.txt" 2>&1; bad $?; short < "$OUT/pages.txt"
part "viewer tests"; cargo test --locked --manifest-path adapters/render-gpui/Cargo.toml 2>&1 | short; bad ${PIPESTATUS[0]}
part "clippy dui"; cargo clippy --locked -p dui --all-targets -- -D warnings 2>&1 | short; bad ${PIPESTATUS[0]}
part "clippy viewer"; cargo clippy --locked --all-targets --manifest-path adapters/render-gpui/Cargo.toml -- -D warnings 2>&1 | short; bad ${PIPESTATUS[0]}
part "clippy desktop"; cargo clippy --locked --all-targets --manifest-path apps/desktop/Cargo.toml -- -D warnings 2>&1 | short; bad ${PIPESTATUS[0]}
part "desktop tests"; cargo test --locked --manifest-path apps/desktop/Cargo.toml --no-fail-fast 2>&1 | short; bad ${PIPESTATUS[0]}
part "viewer in the browser"; rustup target add wasm32-unknown-unknown >/dev/null 2>&1; cargo check --locked --manifest-path adapters/render-gpui/Cargo.toml --target wasm32-unknown-unknown --bin dui-render-gpui-web 2>&1 | short; bad ${PIPESTATUS[0]}
part "main: clippy viewer and desktop"; go 7426a56d84ffff00756345638622cf263a133224; cargo clippy --locked --all-targets --manifest-path adapters/render-gpui/Cargo.toml -- -D warnings 2>&1 | short; cargo clippy --locked --all-targets --manifest-path apps/desktop/Cargo.toml -- -D warnings 2>&1 | short
exit $rc
