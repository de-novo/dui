# CPU ms of three pages of one public app, with main and with one change, on one machine. The order alternates. Then the whole app in the followed viewer, once each.
set +e; set -uo pipefail
D=$PWD; W=$HOME/work; mkdir -p $W/bin $W/web; echo x > $W/web/index.html; echo x > $W/web/x.wasm; grep -m1 'model name' /proc/cpuinfo; nproc
(npm ci --no-audit --no-fund > $OUT/npm.log 2>&1; echo "npm $?"; mkdir -p $W/nsa; cd $W/nsa; git init -q; git fetch -q --depth 1 https://github.com/arhamkhnz/next-shadcn-admin-dashboard.git 9a84df667f3b8f9e9bc5d150555f2fc83d8a5637 && git checkout -q FETCH_HEAD; npm ci --no-audit --no-fund > $OUT/nsa.install 2>&1; echo "app $?") & apps=$!
b(){ cargo build --release --locked -p dui > $OUT/build-$1.log 2>&1; cp target/release/dui $W/bin/dui-$1; echo "built $1 $? $(date +%T)"; }
b fix; git fetch -q --depth 1 origin c252fd1206a2eeb2acbf57dcc9b4fd463161c37a && git checkout -q c252fd1206a2eeb2acbf57dcc9b4fd463161c37a -- crates && b main; git checkout -q HEAD -- crates; wait $apps
cat > $W/cpu.sh <<'CPU'
# cpu.sh APP BIN_DIR OUT PORT "ROUTES" "ORDER": the CPU ms of single pages; one next dev for all, fresh dui home per run, the map made before .next had anything
set +e; A=$1 B=$2 O=$3 P=$4 ROUTES=$5 ORDER=$6; mkdir -p $O; cd $A; rm -rf .next; export NEXT_TELEMETRY_DISABLED=1 BROWSER=none
for v in main fix; do rm -rf $O/home-$v; mkdir -p $O/home-$v; HOME=$O/home-$v timeout 400 $B/dui-$v map . > $O/$v.map 2> $O/$v.maperr </dev/null; echo "map $v $?, files in .next $(find .next -type f 2>/dev/null | wc -l)"; done
node node_modules/next/dist/bin/next dev -p $P > $O/dev.log 2>&1 </dev/null & dev=$!
for i in $(seq 60); do curl -s -m 60 -o /dev/null http://localhost:$P/unauthorized && break; sleep 1; done
for r in $ROUTES; do curl -s -m 120 -o /dev/null -w "$r %{http_code}\n" http://localhost:$P$r; done
i=0; for v in $ORDER; do i=$((i+1)); for r in $ROUTES; do n=${r##*/}; rm -rf $O/run; cp -a $O/home-$v $O/run; M=$(find $O/run/.dui/projects -name source-model.json | head -1)
  c=$(python3 -Ic 'import json,sys
print([s["component"] for s in json.load(open(sys.argv[1]))["screens"] if s.get("route")==sys.argv[2]][0])' $M $r)
  load=$(cut -d' ' -f1 /proc/loadavg); HOME=$O/run timeout 180 $B/dui-$v expand $M --component "$c" --execute --execute-route $r --state default --width ${W:-390} --height ${H:-844} --server http://localhost:$P --out $O/$i.$v.$n.json > $O/$i.$v.$n.out 2> $O/$i.$v.$n.err </dev/null; x=$?
  python3 -Ic 'import json,re,sys
t=open(sys.argv[1]).read()+open(sys.argv[2]).read(); r=[float(x) for x in re.findall(r"executorCpuMs\"?: ?([0-9.]+)",t)]; c=[float(x) for x in re.findall(r"\"cpuMs\"?: ?([0-9.]+)",t)]
print("CPU",*sys.argv[3:],"runs",len(r),"cpu each",r,"sum",round(sum(r)),"other",c[:6],"over" if "work budget" in t else "ok", (re.findall(r"cpu time [^\"]*budget",t) or [""])[0])' $O/$i.$v.$n.out $O/$i.$v.$n.err $i $v $n exit $x load $load; done; done
kill $dev; wait $dev 2>/dev/null; rm -rf $O/run
CPU
cat > $W/fill.mjs <<'JS'
// fill.mjs BASE NAME SCREEN W H MAX_SECONDS: until every screen has a condition; then the ones without a picture and the work of the slow ones
const [base, name, screen, w, h, max] = process.argv.slice(2), sleep = (ms) => new Promise((d) => setTimeout(d, ms)), start = Date.now();
const entry = (await (await fetch(base + "/archive/runs.json")).json())[0];
const ask = async () => (await (await fetch(`${base}/api/live?run=${entry.key}&screen=${encodeURIComponent(screen)}&width=${w}&height=${h}&viewer=fill`)).json()).screens ?? [];
let cards = []; while (Date.now() - start < max * 1000) { cards = await ask(); if (cards.length && cards.every((c) => ["current", "failed", "incomplete"].includes(c.condition))) break; await sleep(1500); }
const n = {}; for (const c of cards) n[c.condition] = (n[c.condition] ?? 0) + 1; console.log(`== ${name} ${w}x${h}`, JSON.stringify(n), cards.length, "screens");
for (const c of cards) if (!["current", "incomplete"].includes(c.condition) || /calendar|ecommerce|patient/.test(c.screen)) console.log("  ", c.screen, c.condition, String(c.reason).slice(0, 160), "expandMs", Math.round(c.picture?.times?.expandMs ?? c.times?.expandMs ?? -1), JSON.stringify(c.picture ?? {}).slice(0, 0));
JS
timeout 1500 bash $W/cpu.sh $W/nsa $W/bin $W/cpu 4731 "/dashboard/calendar /dashboard/ecommerce /dashboard/patient-monitoring /unauthorized" "main fix main fix fix main"; echo "cpu part $? $(date +%T)"; mkdir -p $OUT/cpu; cp $W/cpu/*.out $W/cpu/*.err $OUT/cpu/
export NEXT_TELEMETRY_DISABLED=1 BROWSER=none DUI_GPUI_WEB_DIR=$W/web
for v in main fix; do H=$W/h-$v; mkdir -p $H; cd $W/nsa; rm -rf .next; node node_modules/next/dist/bin/next dev -p 4162 > $OUT/$v.dev.log 2>&1 </dev/null & dev=$!
 sleep 1; cd $W/nsa; HOME=$H timeout 600 $W/bin/dui-$v map . > $OUT/$v.map 2>&1 </dev/null; R=$(python3 -c "import json;print(json.load(open('$OUT/$v.map'))['output'])"); for i in $(seq 90); do curl -s -m 60 -o /dev/null http://localhost:4162/unauthorized && break; sleep 1; done
 HOME=$H $W/bin/dui-$v serve $R --port 4262 --server http://localhost:4162 > $OUT/$v.serve.log 2>&1 </dev/null & view=$!; for i in $(seq 60); do curl -s -m 60 -o /dev/null http://127.0.0.1:4262/ && break; sleep 1; done
 timeout 1000 node $W/fill.mjs http://127.0.0.1:4262 $v route:/unauthorized 390 844 900; echo "$v $(date +%T)"; kill $view $dev; wait $view $dev 2>/dev/null; done
grep -c '^CPU' $OUT/log.txt; [ $(ls $OUT/cpu/*.out | wc -l) -ge 24 ]
