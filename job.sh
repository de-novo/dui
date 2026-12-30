set +e
sudo apt-get update -qq; sudo apt-get install -y -qq fonts-noto-color-emoji fontconfig > /dev/null; fc-list | grep -i emoji
ls ~/.cargo/bin >/dev/null; sudo apt-get install -y -qq libxkbcommon-x11-dev libxkbcommon-dev libwayland-dev libfontconfig-dev libasound2-dev libssl-dev libzstd-dev libvulkan1 mesa-vulkan-drivers > /dev/null
cd apps/desktop
cargo test --locked --no-fail-fast > $OUT/test.txt 2>&1; r=$?; echo "test $r"; grep -E '^test result|FAILED|panicked|^error|emoji' $OUT/test.txt | head -40
exit $r
