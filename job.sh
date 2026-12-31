set -eu
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 DUI_CHROME=$(which google-chrome)
sudo apt-get install -y mesa-vulkan-drivers
cargo build --locked -p dui
bin=$PWD/target/debug/dui
(cd site && npm ci --no-audit --no-fund && npm run build)
app=$PWD/site/dist
args=()
i=0
widths="390 1440"
cargo build --locked -p dui-check --example chrome-oracle --example capture-chrome-reference
for w in $widths;do
h=920; if [ "$w" = 390 ];then h=844;fi
for page in index examples architecture cli;do
target/debug/examples/capture-chrome-reference --capture --root "$app" --html "$app/$page.html" --width "$w" --height "$h" --out "$OUT/$page-$w.chrome" || true
done
done
"$bin" map "$app" "${args[@]}" >"$OUT/map.json" || cat "$OUT/map.json"
run=$(jq -er .output "$OUT/map.json")
find "$run" -name '*.json'|sed -n "1,30p"
model=$(find "$run" -name source-model.json|sed -n "1p")
cp "$model" "$OUT/source.json"
cp "$run"/{report,graph}.json "$OUT/" || true
jq -r '.screens[]|[.id,.component]|@tsv' "$model" > "$OUT/screens.tsv"
cat "$OUT/screens.tsv"
touch list
for w in $widths; do
h=920; if [ "$w" = 390 ];then h=844;fi
while IFS=$'\t' read -r id component;do
i=$((i+1))
for mode in static exec;do
opts=()
if [ "$mode" = exec ];then opts=(--execute --execute-root "$app" --execution-report "$OUT/$w-$i.execution");fi
base="$OUT/$w-$i-$mode"
echo "$base $id $component"
"$bin" expand "$model" --screen "$id" --width "$w" --height "$h" "${opts[@]}" --out "$base.json" >"$base.report" || continue
printf '%s\t%s\t%s\t%s\n' "$base.json" "$base.png" "$w" "$h" >>list
done
done <"$OUT/screens.tsv"
done
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target
DUI_DRAW_BOXES=1 adapters/render-gpui/target/debug/draw-models list
while read -r m pic w h;do
c=$(jq -r '.screens[0].component // .components[0].id' "$m")
jq ".boxes" "$pic.json" >"$m.boxes" || continue
for page in index examples architecture cli;do
for task in geometry audit;do
opts=()
if [ "$task" = geometry ];then opts=(--boxes "$m.boxes");fi
target/debug/examples/chrome-oracle "$task" --model "$m" --component "$c" --chrome "$OUT/$page-$w.chrome" "${opts[@]}" --out "$m.$page.$task" || true
done
done
done <list
