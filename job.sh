# The desktop viewer of this commit, release build.
cd "$GITHUB_WORKSPACE" 2>/dev/null || true; git rev-parse HEAD
sudo apt-get update >"$OUT/apt.txt" 2>&1
sudo apt-get install -y --no-install-recommends build-essential pkg-config libfontconfig-dev libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1 >>"$OUT/apt.txt" 2>&1
rustup update stable --no-self-update >"$OUT/rust.txt" 2>&1; rustup default stable; ldd --version | head -1
cargo build --release --locked --manifest-path apps/desktop/Cargo.toml 2>&1 | grep -A12 '^error\|Finished' | head -40
cp apps/desktop/target/release/dui-desktop "$OUT/dui-desktop"
