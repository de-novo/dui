set -uo pipefail
git fetch -q --unshallow origin 2>/dev/null; git fetch -q origin 04e8b3f7727c51921d65f952116eab50e7069fc5 9a02d02fed543d1b4b11a458cb27946a0006fad4 c68fc5d6e80bc8fcd6111b4efac1682c801f244c || exit 1
git config user.name trial; git config user.email trial@example.invalid; git checkout -q --detach 04e8b3f7727c51921d65f952116eab50e7069fc5 || exit 1
for c in 9a02d02fed543d1b4b11a458cb27946a0006fad4 c68fc5d6e80bc8fcd6111b4efac1682c801f244c; do git merge -q --no-edit $c > /dev/null || { python3 - <<'P'
import re
for f in ['CHANGELOG.md','docs/ko/changelog.md','docs/zh-CN/changelog.md']:
    s=open(f).read(); open(f,'w').write(re.sub(r'<<<<<<< [^\n]*\n(.*?)=======\n(.*?)>>>>>>> [^\n]*\n',r'\1\2',s,flags=re.S))
P
git add -u; git commit -q --no-edit; }; done
[ "$(git rev-parse HEAD^{tree})" = 3db54a0f8b81dca7b582624de2451cf4ca6c6a6f ] && echo "SAME TREE" || { echo "OTHER TREE"; exit 1; }
sudo apt-get update -q > /dev/null; sudo apt-get install -y -q --no-install-recommends fonts-dejavu-core fonts-noto-color-emoji pkg-config libfontconfig-dev libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1 mesa-vulkan-drivers > $OUT/apt.log 2>&1
export RUST_MIN_STACK=2147483648; bad=0
cargo test --locked --manifest-path adapters/render-gpui/Cargo.toml > $OUT/render.log 2>&1; r=$?; echo "RENDER $r"; grep 'test result\|FAILED\|^error' $OUT/render.log | head -20; [ $r = 0 ] || bad=1
rustup target add wasm32-unknown-unknown > /dev/null 2>&1; cargo check --locked --manifest-path adapters/render-gpui/Cargo.toml --target wasm32-unknown-unknown --bin dui-render-gpui-web > $OUT/wasm.log 2>&1; r=$?; echo "WASM $r"; [ $r = 0 ] || bad=1
cargo test --locked --manifest-path apps/desktop/Cargo.toml > $OUT/desk.log 2>&1; r=$?; echo "DESKTOP $r"; grep 'test result\|FAILED\|^error' $OUT/desk.log | head -20; [ $r = 0 ] || bad=1
exit $bad
