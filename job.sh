sudo apt-get update -q >/dev/null; sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers libvulkan1 vulkan-tools libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libfontconfig-dev pkg-config > /dev/null
vulkaninfo --summary 2>/dev/null | grep -i deviceName || true
rustup target add wasm32-unknown-unknown
r=0; cargo run --locked -p dui-check -- gpui-style --record > "$OUT/record.log" 2>&1 || r=$?; echo "record $r"; tail -15 "$OUT/record.log" | cut -c1-500
git status --short; git diff --stat
git diff > "$OUT/proof.patch"; git diff | head -60; cp rules/controls/measured/gpui-style.v1.json "$OUT/"
[ $r = 0 ] && cargo run --locked -p dui-check -- gpui-style 2>&1 | tail -2 | cut -c1-300
exit $r
