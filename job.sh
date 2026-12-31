# The removal of the old web renderer (de-novo/dui#2903) rebuilt on main fbe893d82: the lists twice, style, Clippy and the tests of dui-check.
set -uo pipefail
code=0; red() { echo "RED  $1" | tee -a "$OUT/result.txt"; code=1; }; ok() { echo "ok   $1" | tee -a "$OUT/result.txt"; }
npm ci >/dev/null 2>&1 || npm ci --ignore-scripts >/dev/null; npm ci --prefix adapters/render-web >/dev/null
lists() { npm --prefix adapters/render-web run generate && (cd adapters/render-web && node dist/pictures.js) && cargo run --locked -q -p dui-check -- column --write && cargo run --locked -q -p dui-check -- column-docs && cargo run --locked -q -p dui-check -- matrix; }
for n in first second; do
  lists > "$OUT/$n.txt" 2>&1 || red "lists, $n time"
  git status --porcelain | tee "$OUT/$n-status.txt"; git diff > "$OUT/$n.patch"
  [ -s "$OUT/$n-status.txt" ] && red "lists, $n time: files differ" || ok "lists, $n time: no file differs"
done
npm run check:style > "$OUT/style.txt" 2>&1 && ok style || { red style; tail -20 "$OUT/style.txt"; }
cargo clippy --locked --manifest-path adapters/render-web/model-validator/Cargo.toml --all-targets -- -D warnings > "$OUT/clippy.txt" 2>&1 && cargo clippy --locked -p dui-check --all-targets -- -D warnings >> "$OUT/clippy.txt" 2>&1 && ok clippy || { red clippy; tail -30 "$OUT/clippy.txt"; }
npm --prefix adapters/render-web test > "$OUT/render-web.txt" 2>&1 && ok "npm test of render-web" || { red "npm test of render-web"; tail -20 "$OUT/render-web.txt"; }
npm run build:native-map > "$OUT/native.txt" 2>&1 || red "build of the native map"
cargo test --locked -p dui-check --bins > "$OUT/check.txt" 2>&1 && ok "program tests of dui-check: $(grep -o '[0-9]* passed' "$OUT/check.txt" | paste -sd' ')" || { red "program tests of dui-check"; grep -E 'FAILED|panicked|^error' "$OUT/check.txt"; }
cargo test --locked -p dui-check --example gpui-pictures > "$OUT/modes.txt" 2>&1 && ok "gpui-pictures: $(grep -o '[0-9]* passed' "$OUT/modes.txt" | paste -sd' ')" || red "gpui-pictures"
sudo apt-get update >/dev/null; sudo apt-get install -y --no-install-recommends build-essential fonts-dejavu-core fonts-liberation pkg-config libfontconfig-dev libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1 mesa-vulkan-drivers >/dev/null 2>&1
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target --bin draw-models > "$OUT/draw.txt" 2>&1 || red "build of draw-models"
export DUI_CHROME="$(command -v google-chrome)"
cargo run --locked --release -q -p dui-check --example gpui-pictures -- inherit --tool adapters/render-gpui/target/debug/draw-models --out "$OUT/inherit" > "$OUT/inherit.txt" 2>&1 && ok "mode inherit: $(tail -1 "$OUT/inherit.txt")" || { red "mode inherit"; tail -5 "$OUT/inherit.txt"; }
exit $code
