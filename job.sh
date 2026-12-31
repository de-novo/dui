set -e; sudo apt-get update -qq
sudo apt-get install -y --no-install-recommends \
build-essential \
fonts-dejavu-core \
fonts-noto-color-emoji \
pkg-config \
libfontconfig-dev \
libwayland-dev \
libxkbcommon-dev \
libxcb1-dev \
libxkbcommon-x11-dev \
libvulkan1 \
mesa-vulkan-drivers
set +e -o pipefail; bad=0; cd adapters/render-gpui
cargo clippy --locked --all-targets -- -D warnings 2>&1 | tail -30 || bad=1
cargo test --locked viewer:: 2>&1 | grep -E -A9 "^error|FAILED|panicked|test result" | head -80 | tee $OUT/log.txt; grep -q "test result: ok" $OUT/log.txt && ! grep -q "FAILED" $OUT/log.txt || bad=1
exit $bad
