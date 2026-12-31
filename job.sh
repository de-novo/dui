set -eu
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 DUI_CHROME=$(which google-chrome)
sudo apt-get install -y mesa-vulkan-drivers
cargo build --locked -p dui
bin=$PWD/target/debug/dui
git init bullet
git -C bullet fetch --depth=1 https://github.com/alan2207/bulletproof-react.git 9506629ed003a561c6627735480cce4994244bb4
git -C bullet checkout FETCH_HEAD
export VITE_APP_API_URL=https://api.bulletproofapp.com VITE_APP_ENABLE_API_MOCKING=false
app=$PWD/bullet/apps/react-vite
(cd "$app"; npm install --legacy-peer-deps --ignore-scripts --no-audit --no-fund && node_modules/.bin/vite build --base=/) || echo 'build failed'
args=(--entry src/main.tsx)
"$bin" model "$app" src/main.tsx >"$OUT/source-only.json" || true
widths=1440
i=0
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
while IFS=$'\t' read -r id component;do
i=$((i+1))
for mode in static exec;do
opts=()
if [ "$mode" = exec ];then opts=(--execute --execute-root "$app/dist" --execute-html "$app/dist/index.html" --execution-report "$OUT/$w-$i.execution");fi
base="$OUT/$w-$i-$mode"
echo "$base $id $component"
"$bin" expand "$model" --screen "$id" --width "$w" --height 920 "${opts[@]}" --out "$base.json" >"$base.report" || continue
printf '%s\t%s\t%s\t920\n' "$base.json" "$base.png" "$w" >>list
done
done <"$OUT/screens.tsv"
done
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target
DUI_DRAW_BOXES=1 adapters/render-gpui/target/debug/draw-models list
