set +e; set -uo pipefail
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
code=0
fresh(){ export HOME="$(mktemp -d)" XDG_CACHE_HOME="$(mktemp -d)"; }
sudo apt-get update -q >/dev/null; sudo apt-get install -y -q --no-install-recommends build-essential fonts-dejavu-core fonts-liberation pkg-config libfontconfig-dev libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1 mesa-vulkan-drivers 2>&1 | tail -n 1
tests(){ git fetch -q --depth=1 https://github.com/de-novo/dui.git $1 && git checkout -q -f --detach $1 || exit 1; fresh; echo "== $2 $1"; mkdir -p "$OUT/$2"; 
DUI_TRACE_DIR="$OUT/$2" cargo test --locked -p dui --test followed_page -- --nocapture --test-threads=4 fonts_built_later restyled_screens > "$OUT/$2.txt" 2>&1; status=$?; if [ "$2" = fixed ] && [ "$status" != 0 ]; then code=1; fi; grep -aE "^test |TRACE|^test result|^error|panicked|left:|right:|the new font|the loop shows|^no picture|^after |the size before|the page |the other|Card {" "$OUT/$2.txt" | cut -c1-300; for f in "$OUT/$2"/*.txt; do echo "-- $(basename $f)"; head -14 "$f" | cut -c1-420; done; }
tests 5ed00174b63d506753ea0b2cbf53d1edc3730e0b red
tests d8f4cd7ba77a293d574fa99011737a4d0b29c6e8 fixed
git fetch -q --depth=1 https://github.com/de-novo/dui.git 2afc3d5e36471dfcaef7fb7bc8a8b3817fe68d31 && git checkout -q -f --detach FETCH_HEAD || exit 1; git log -1 --format="== %H %s"
for i in 1 2; do fresh; cargo test --locked -p dui --test followed_page > "$OUT/pages-$i.txt" 2>&1 || code=1; echo "== pages $i"; grep -aE "FAILED|^test result|^error|panicked" "$OUT/pages-$i.txt" | cut -c1-300; done
fresh; cargo test --locked -p dui --bin dui > "$OUT/units.txt" 2>&1 || code=1; grep -aE "FAILED|^test result|^error" "$OUT/units.txt"
cargo clippy --locked -p dui --all-targets -- -D warnings > "$OUT/clippy.txt" 2>&1; status=$?; echo "== clippy $status"; [ "$status" = 0 ] || code=1; exit "$code"
