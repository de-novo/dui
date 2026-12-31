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
set +e -o pipefail; bad=0; cd apps/desktop
cargo build --release --locked 2>&1 | tail -3 || bad=1; cp ${CARGO_TARGET_DIR:-target}/release/dui-desktop $OUT/ || bad=1
exit $bad
