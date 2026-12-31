# The test of a date beside a server toolbar, and why the script of a small Astro page fails under its development server.
set +e
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_TERM_COLOR=never ASTRO_TELEMETRY_DISABLED=1 DUI_SKIP_CANVAS=1 TZ=UTC
mkdir -p $OUT/logs; W=$HOME/w; mkdir -p $W; code=0; echo "head $(git rev-parse HEAD)"
cargo build --locked -p dui-render-browserless > $OUT/logs/worker.log 2>&1 || { tail -n 20 $OUT/logs/worker.log; exit 1; }
cp "$(ls -t target/debug/build/dui-render-browserless*/*/out/browserless-worker.js target/debug/build/dui-render-browserless*/out/browserless-worker.js 2>/dev/null | head -n 1)" $W/w.mjs
echo > $W/xhr-sync-worker.js; echo '{"environment":{}}' > $W/s.json
( cargo test --locked -p dui --bin dui -- viewer::live::dev_elements > $OUT/logs/test.txt 2>&1; echo $? > $W/test.code ) & T=$!
page(){ printf '<html lang="en"><head><title>%s</title></head><body><h1>%s</h1><p>Saved <relative-time datetime="2024-03-01T00:00:00Z">March 1</relative-time></p>%s</body></html>\n' "$1" "$1" "$2"; }
cd $W && mkdir -p src/pages && echo '{"name":"both","type":"module","private":true,"dependencies":{"astro":"latest","@github/relative-time-element":"^5.5.0"}}' > package.json; echo 'export default {};' > astro.config.mjs
page Date '<script>import "@github/relative-time-element";</script>' > src/pages/index.astro; page Plain '' > src/pages/plain.astro; page Own '<script>document.body.dataset.own="ran";</script>' > src/pages/own.astro
npm install --ignore-scripts > $OUT/logs/npm.log 2>&1; grep '"version"' node_modules/astro/package.json node_modules/vite/package.json node_modules/@github/relative-time-element/package.json
node_modules/.bin/astro dev --port 4555 --host 127.0.0.1 > $OUT/logs/dev.log 2>&1 < /dev/null & S=$!
curl -s -o /dev/null --retry 60 --retry-connrefused --retry-delay 1 http://127.0.0.1:4555/
for p in "" plain own; do n=${p:-index}; mkdir -p root-$n; curl -s http://127.0.0.1:4555/$p > root-$n/page.html
python3 -I - root-$n/page.html <<'P'
import sys,re
p=sys.argv[1]; s=open(p).read(); t='<script>{const o=EventTarget.prototype.addEventListener;EventTarget.prototype.addEventListener=function(...a){try{return o.apply(this,a)}catch(e){document.documentElement.setAttribute("data-bad",Object.prototype.toString.call(this)+" "+typeof this+" "+(this&&this.constructor&&this.constructor.name)+" "+a[0]+" "+Error().stack);throw e}}}</script>'
m=re.search('<head[^>]*>',s); open(p,'w').write(s[:m.end()]+t+s[m.end():])
P
for v in marked asis; do [ $v = asis ] && curl -s http://127.0.0.1:4555/$p > root-$n/page.html
timeout 60 node --experimental-vm-modules --disable-warning=ExperimentalWarning w.mjs --html $W/root-$n/page.html --root $W/root-$n --out $OUT/$n-$v.json --base-url http://127.0.0.1:4555/$p --width 1440 --height 920 --state-json $W/s.json --document-scripts --heap-cap-bytes 1000000000 --served --served-address 127.0.0.1 > $OUT/logs/$n-$v.log 2>&1; echo "== $n $v $?"
python3 -I - $OUT/$n-$v.json <<'P'
import json,sys,re,html
d=json.load(open(sys.argv[1])); print(json.dumps(d['failure'])[:900],json.dumps(d['moduleError'])[:1500]); print('uncaught',json.dumps(d['uncaughtErrors'])[:1200]); m=re.search('data-bad="([^"]*)"',d['html']); print('BAD',html.unescape(m[1])[:1800] if m else None)
P
done; done
kill $S; wait $T; grep -E "^test |panicked|test result" $OUT/logs/test.txt; [ "$(cat $W/test.code)" = 0 ] || code=1
exit $code
