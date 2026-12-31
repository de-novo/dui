set -eu
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 DUI_CHROME=$(which google-chrome)
sudo apt-get install -y mesa-vulkan-drivers
cargo build --locked -p dui
bin=$PWD/target/debug/dui
mkdir -p sample/pages
cd sample
echo '{}' > package.json
npm install --prefix . --ignore-scripts --no-save pnpm@10 playwright-core@1.56.1
git init admin
git -C admin fetch --depth=1 https://github.com/satnaing/shadcn-admin.git e16c87f213a5ba5e45964e9b67c792105ec74d26
git -C admin checkout FETCH_HEAD
(cd admin && ../node_modules/.bin/pnpm install --frozen-lockfile --ignore-scripts && ../node_modules/.bin/pnpm exec vite build) || echo 'admin build failed'
node <<'JS'
const fs=require('fs');
for (const [n,css] of Object.entries({index:'',forced:'overflow-y:scroll',stable:'scrollbar-gutter:stable',both:'scrollbar-gutter:stable both-edges',dark:'color-scheme:dark',thin:'scrollbar-width:thin',none:'scrollbar-width:none',body:'}body{overflow-y:scroll',custom:'}html::-webkit-scrollbar{width:24px'}))
fs.writeFileSync('pages/'+n+'.html','<!doctype html><style>html{'+css+'}body{margin:0}main{height:1600px;background:#def}div{width:80%;margin:auto;height:100px;background:teal}</style><main><div>center</div></main>')
const boxes=['border:4px solid red;padding:6px;border-radius:24px','height:27px','height:34px','scrollbar-width:none','scrollbar-color:rgba(255,0,0,.5) rgba(0,0,255,.5)','zoom:1.25','writing-mode:vertical-rl','','scrollbar-color:red blue','scrollbar-width:thin'];
fs.writeFileSync('pages/boxes.html','<!doctype html><style>body{margin:0}section{display:flex;flex-wrap:wrap;gap:10px}article,textarea,select,aside{width:140px;height:112px;overflow:scroll;background:#dceefe;box-sizing:border-box}main{width:220px;height:270px;background:#eee}.custom::-webkit-scrollbar{width:24px;height:24px;background:pink}.custom::-webkit-scrollbar-thumb{background:purple}</style><section>'+boxes.map((s,i)=>'<article class="'+(i>=7?'custom':'')+'" style="'+s+'"><main>'+i+'</main></article>').join('')+'<textarea>'+('line\n').repeat(20)+'</textarea><select size=4>'+('<option>item</option>').repeat(18)+'</select><article><table>'+('<tr><td>cell</td></tr>').repeat(20)+'</table></article><article><aside style="width:95px;height:80px"><main>inner</main></aside><main>outer</main></article></section>')
JS
cp pages/*.html "$OUT/"
python3 -m http.server 8124 --directory pages >/dev/null 2>&1 &
(cd admin && node_modules/.bin/vite preview --port 8125 --host 127.0.0.1) >"$OUT"/vite.log 2>&1 &
sleep 3
node <<'JS'
const {chromium}=require('playwright-core'),fs=require('fs');
(async()=>{
const b=await chromium.launch({executablePath:process.env.DUI_CHROME,args:['--no-sandbox'],ignoreDefaultArgs:['--hide-scrollbars']});console.log(b.version());
for(const w of [390,1440])for(const n of [...fs.readdirSync('pages').map(f=>f.split('.')[0]),'tasks','dashboard']){
const p=await b.newPage({viewport:{width:w,height:920}});
await p.route('**/*',r=>r.request().url().startsWith('http://127.0.0.1:')?r.continue():r.abort());
try{
await p.goto('http://127.0.0.1:'+(n==='tasks'?'8125/tasks':n==='dashboard'?'8125/':'8124/'+n+'.html'));
await p.waitForTimeout(450);
const f=process.env.OUT+'/'+n+'-'+w;
await p.screenshot({path:f+'.chrome.png'});
fs.writeFileSync(f+'.chrome',JSON.stringify(await p.evaluate(()=>Array.from(document.querySelectorAll('*')).filter(e=>['HTML','BODY','MAIN','ARTICLE','SELECT','TEXTAREA','ASIDE'].includes(e.tagName)||e.scrollHeight>e.clientHeight).map(e=>[e.tagName,e.className,e.getBoundingClientRect(),e.clientWidth,e.clientHeight,e.scrollWidth,e.scrollHeight,getComputedStyle(e).overflowY]))))
}catch(e){console.log(e.message)}await p.close()
}await b.close()})().catch(e=>{console.error(e);process.exit(1)})
JS
touch list
for n in index forced stable both dark thin none body custom boxes;do mkdir -p "$n";cp "pages/$n.html" "$n/index.html";done
for dir in index forced stable both dark thin none body custom boxes admin/dist;do
"$bin" map "$PWD/$dir" > "$OUT/${dir##*/}.map" || true
run=$(jq -r .output "$OUT/${dir##*/}.map") || continue
model="$run/source-model.json"
test -f "$model" || continue
if [ "$dir" = admin/dist ];then
jq '.screens += [(.screens[0] + {route:"/tasks",name:"/tasks",id:"route:/tasks"})]' "$model" >"$run/tasks.json"
model="$run/tasks.json"
fi
jq -r '.screens[]|[.id,.component]|@tsv' "$model" > screens
cat screens
for w in 390 1440;do
while read -r id c;do
n=$dir
routes=("$n"); if [ "$dir" = admin/dist ];then routes=(tasks dashboard);fi
for name in "${routes[@]}";do
base=$OUT/$name-$w
opts=(--screen "$id")
if [ "$dir" = admin/dist ];then route=/tasks;[ "$name" = dashboard ] && route=/;opts=(--component "$c" --execute-route "$route" --execute-html "$PWD/admin/dist/index.html");fi
"$bin" expand "$model" "${opts[@]}" --execute --execute-root "$PWD/$dir" --width "$w" --height 920 --scrollbar classic --out "$base.json" >"$base.report" || continue
printf '%s\t%s\t%s\t920\n' "$base.json" "$base.png" "$w" >>list
done
if [ "$dir" = admin/dist ];then break;fi
done <screens
done
done
cd ..
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target
DUI_DRAW_BOXES=1 adapters/render-gpui/target/debug/draw-models sample/list
