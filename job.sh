# Pages of real Astro development servers, before and after a fix, on both documents; the tests of the worker's fixed inputs; Clippy.
set +e
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_TERM_COLOR=never ASTRO_TELEMETRY_DISABLED=1 DUI_SKIP_CANVAS=1 TZ=UTC npm_config_fund=false npm_config_audit=false
BASE=04e8b3f7727c51921d65f952116eab50e7069fc5; FILE=adapters/browserless-execute/time/shown-time.mts
R=$PWD W=$HOME/w; mkdir -p $W $OUT/logs; code=0; echo "head $(git rev-parse HEAD)"
echo > $W/xhr-sync-worker.js; echo '{"environment":{}}' > $W/s.json
page(){ printf '<html lang="en"><head><title>%s</title></head><body><h1>%s</h1><p>Saved <relative-time datetime="2024-03-01T00:00:00Z">March 1</relative-time></p>%s</body></html>\n' "$1" "$1" "$2"; }
site(){ (set -e; mkdir -p $W/$1/src/pages; cd $W/$1; echo '{"name":"site","type":"module","private":true,"dependencies":{"astro":"'$2'","@github/relative-time-element":"^5.5.0"}}' > package.json; echo 'export default {};' > astro.config.mjs
 page Date '<script>import "@github/relative-time-element";</script>' > src/pages/index.astro; page Plain '' > src/pages/plain.astro; page Own '<script>document.body.dataset.own="ran";</script>' > src/pages/own.astro
 npm install --ignore-scripts) > $OUT/logs/npm-$1.log 2>&1 || echo "npm failed $1"; }
site new 7.5.5 & A=$!; site old 7.4.14 & B=$!
build(){ DUI_RUST_DOM=$2 cargo build --locked -p dui-render-browserless > $OUT/logs/build-$1.log 2>&1 || { tail -n 20 $OUT/logs/build-$1.log; exit 1; }
 cp "$(ls -t target/debug/build/dui-render-browserless*/*/out/browserless-worker.js target/debug/build/dui-render-browserless*/out/browserless-worker.js 2>/dev/null | head -n 1)" $W/$1.mjs; echo "$1 $(sha256sum $W/$1.mjs | cut -c1-12)"; }
build after-jsdom 0; build after-rust 1
cp $FILE $W/fixed.mts; git fetch -q --depth=1 origin $BASE && git show $BASE:$FILE > $FILE; sleep 1; build before-jsdom 0; build before-rust 1; cp $W/fixed.mts $FILE; git status --short
wait $A $B; port=4555
for a in new old; do cd $W/$a; port=$((port+1)); grep -h '"version"' node_modules/astro/package.json
 node_modules/.bin/astro dev --port $port --host 127.0.0.1 > $OUT/logs/dev-$a.log 2>&1 < /dev/null & S=$!
 curl -s -o /dev/null --retry 60 --retry-connrefused --retry-delay 1 http://127.0.0.1:$port/; for p in "" plain own; do curl -s -o /dev/null http://127.0.0.1:$port/$p; done; sleep 3
 for p in "" plain own; do n=${p:-index}; for v in before-jsdom before-rust after-jsdom after-rust; do D=$W/$a/root-$n-$v; mkdir -p $D; curl -s http://127.0.0.1:$port/$p > $D/page.html
  timeout 60 node --experimental-vm-modules --disable-warning=ExperimentalWarning $W/$v.mjs --html $D/page.html --root $D --out $OUT/$a-$n-$v.json --base-url http://127.0.0.1:$port/$p --width 1440 --height 920 --state-json $W/s.json --document-scripts --heap-cap-bytes 1000000000 --served --served-address 127.0.0.1 > $OUT/logs/$a-$n-$v.log 2>&1; echo "== $a $n $v exit $?"
  python3 -I - $OUT/$a-$n-$v.json $OUT/logs/$a-$n-$v.log <<'P'
import json,sys,re,os
if not os.path.exists(sys.argv[1]): print('NO RESULT',open(sys.argv[2]).read()[-500:]); sys.exit()
d=json.load(open(sys.argv[1])); h=d['html']
print('settled',d.get('settled'),'elements',h.count('<'),'toolbar','<astro-dev-toolbar' in h,'own','data-own="ran"' in h,'modules',len(d['modules']),'failure',json.dumps(d['failure'])[:500],'uncaught',json.dumps(d['uncaughtErrors'])[:700],'pending',json.dumps(d['network']['pending'])[:300])
P
 done; done; kill $S; wait $S 2>/dev/null; done
cd $R; for r in 0 1; do sleep 1; t=$([ $r = 0 ] && echo fixed_inputs || echo event_listeners); DUI_RUST_DOM=$r cargo test --locked -p dui-render-browserless $t > $OUT/logs/test-$r.txt 2>&1 || code=1; grep -E "^test result: .* [1-9][0-9]* passed|FAILED|panicked|^error|event_listeners" $OUT/logs/test-$r.txt; done
cargo clippy --locked -p dui-render-browserless -- -D warnings -D clippy::unwrap_used > $OUT/logs/clippy.txt 2>&1 && cargo clippy --locked -p dui-render-browserless --all-targets -- -D warnings >> $OUT/logs/clippy.txt 2>&1 && echo "clippy clean" || { code=1; tail -n 20 $OUT/logs/clippy.txt; }
exit $code
