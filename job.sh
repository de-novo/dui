# The removal of the old web renderer (de-novo/dui#2903) on main with #3275: the lists twice, tests, and every mode of gpui-pictures.
set -uo pipefail
code=0; red() { echo "RED  $1" | tee -a "$OUT/result.txt"; code=1; }; ok() { echo "ok   $1" | tee -a "$OUT/result.txt"; }
sudo apt-get update >/dev/null; sudo apt-get install -y --no-install-recommends build-essential fonts-dejavu-core fonts-liberation pkg-config libfontconfig-dev libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1 mesa-vulkan-drivers >/dev/null 2>&1
npm ci >/dev/null 2>&1 || npm ci --ignore-scripts >/dev/null; npm ci --prefix adapters/render-web >/dev/null
V=adapters/render-web/model-validator
lists() { npm --prefix adapters/render-web run generate && (cd adapters/render-web && node dist/pictures.js) && cargo run --locked -q -p dui-check -- column --write && cargo run --locked -q -p dui-check -- column-docs && cargo run --locked -q -p dui-check -- matrix; }
cp rules/render/web.json /tmp/web.json; cp rules/render/gpui.json /tmp/gpui.json
lists > "$OUT/first.txt" 2>&1 && ok "lists, first time" || { red "lists, first time"; tail -20 "$OUT/first.txt"; }
git add -A; git diff --cached --binary > "$OUT/first.patch"; git diff --cached --stat | tee "$OUT/first-stat.txt" | tail -12
lists > "$OUT/second.txt" 2>&1 || red "lists, second time"
git diff > "$OUT/second.patch"; [ -s "$OUT/second.patch" ] && red "second time differs" || ok "second time is empty"
python3 - <<'P' | tee "$OUT/compare.txt"
import json,collections
for n in ('web','gpui'):
    a=json.load(open(f'/tmp/{n}.json'))['cells']; b=json.load(open(f'rules/render/{n}.json'))['cells']
    c=lambda r:collections.Counter((x['status'],x.get('reason')) for x in r)
    print(n,len(a),len(b),'counts the same:',c(a)==c(b)); [print('  ',k,v) for k,v in c(b).most_common()]
P
npm run check:style > "$OUT/style.txt" 2>&1 && ok style || { red style; tail -20 "$OUT/style.txt"; }
npm --prefix adapters/render-web test > "$OUT/render-web.txt" 2>&1 && ok "npm test of render-web" || { red "npm test of render-web"; tail -20 "$OUT/render-web.txt"; }
cargo clippy --locked --manifest-path $V/Cargo.toml --all-targets -- -D warnings > "$OUT/clippy.txt" 2>&1 && cargo clippy --locked -p dui-check --all-targets -- -D warnings >> "$OUT/clippy.txt" 2>&1 && ok clippy || { red clippy; tail -30 "$OUT/clippy.txt"; }
npm run build:native-map > "$OUT/native.txt" 2>&1 || red "build of the native map"
cargo test --locked -p dui-check --lib --bins > "$OUT/check.txt" 2>&1 && ok "tests of dui-check" || { red "tests of dui-check"; grep -E 'FAILED|panicked|^error' "$OUT/check.txt"; }
grep -oE 'cargo test --locked -p dui-check --example [a-zA-Z_-]+( -- --skip [a-z:]+)?' .github/workflows/style.yml | sort -u > /tmp/list.txt
while read -r line; do $line > /tmp/one.txt 2>&1 < /dev/null && ok "$line" || red "$line"; cat /tmp/one.txt >> "$OUT/examples.txt"; done < /tmp/list.txt
# The modes of gpui-pictures.
export DUI_CHROME="$(command -v google-chrome)"
cargo test --locked -p dui-check --example gpui-pictures > "$OUT/modes.txt" 2>&1
for m in audit cells platform unparsed; do echo "tests $m:: $(grep -c "^test $m::.*ok$" "$OUT/modes.txt") ok, $(grep -c "^test $m::.*FAILED$" "$OUT/modes.txt") failed"; done | tee -a "$OUT/result.txt"
grep '^test ' "$OUT/modes.txt"
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target > "$OUT/draw.txt" 2>&1 || red "build of draw-models"
cargo build --locked --release -p dui-check --example gpui-pictures > "$OUT/release.txt" 2>&1 || red "release build of gpui-pictures"
G=target/release/examples/gpui-pictures
$G --help | tee "$OUT/help.txt"
$G unparsed 2>&1 | tail -3 && ok "mode unparsed against Chrome" || red "mode unparsed"
$G cells --cell style.width=length:px 2>&1 | tail -5 && ok "mode cells, one cell against Chrome" || red "mode cells"
mkdir -p /tmp/none; $G sizes /tmp/none && ok "mode sizes starts, no model given (its measurer needs macOS)" || red "mode sizes"
$G > "$OUT/no-mode.txt" 2>&1 && red "no mode is accepted" || ok "no mode is refused: $(tail -1 "$OUT/no-mode.txt")"
exit $code
