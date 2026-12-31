set -eu
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 DUI_CHROME=$(which google-chrome)
sudo apt-get install -y mesa-vulkan-drivers
cargo build --locked -p dui
bin=$PWD/target/debug/dui
(cd site && npm ci --no-audit --no-fund && npm run build)
app=$PWD/site/dist
args=()
i=0
widths=1280
npm install --no-save --ignore-scripts playwright-core@1.56.1
python3 -m http.server 8123 --directory site/dist >/dev/null 2>&1 &
node <<'JS'
const {chromium}=require("playwright-core"),fs=require('fs');
(async()=>{const b=await chromium.launch({executablePath:process.env.DUI_CHROME,args:['--no-sandbox']});console.log(b.version())
for(let name of ['index','architecture','cli','examples','dialog']){
const p=await b.newPage({viewport:{width:1280,height:920},reducedMotion:'reduce'});
await p.route('**/*',r=>r.request().url().startsWith('http://127.0.0.1:8123/')?r.continue():r.abort());
await p.goto('http://127.0.0.1:8123/'+(name==='dialog'?'examples':name)+'.html');
if(name==='dialog')await p.evaluate(()=>document.querySelector('dialog').showModal())
await p.evaluate(()=>document.fonts.ready);await p.waitForTimeout(600);
const base=process.env.OUT+'/'+name;
await p.screenshot({path:base+'.png',animations:'disabled'});
fs.writeFileSync(base+'.json',JSON.stringify(await p.evaluate(()=>Array.from(document.querySelectorAll('*'),e=>[e.localName,e.className?.toString(),e.getBoundingClientRect(),e.naturalWidth,e.textContent?.slice(0,50)]))));
await p.close()
}await b.close()})().catch(e=>{console.error(e);process.exit(1)})
JS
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
if [ "$mode" = exec ];then opts=(--execute --execute-root "$app" --execution-report "$OUT/$w-$i.execution");fi
base="$OUT/$w-$i-$mode"
echo "$base $id $component"
"$bin" expand "$model" --screen "$id" --width "$w" --height 920 "${opts[@]}" --out "$base.json" >"$base.report" || continue
printf '%s\t%s\t%s\t920\n' "$base.json" "$base.png" "$w" >>list
done
done <"$OUT/screens.tsv"
done
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target
DUI_DRAW_BOXES=1 adapters/render-gpui/target/debug/draw-models list
