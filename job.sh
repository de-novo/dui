# What /api/live says of every screen of these apps, each run from its own build.
export NEXT_TELEMETRY_DISABLED=1 ASTRO_TELEMETRY_DISABLED=1 NG_CLI_ANALYTICS=false COREPACK_ENABLE_STRICT=0 npm_config_verify_deps_before_run=false CARGO_PROFILE_DEV_DEBUG=0
R=$PWD; W=$HOME/ten; mkdir -p "$W"
P(){ npx -y pnpm@$1 install --frozen-lockfile; }
(cargo build --locked -p dui >"$W/cargo.txt" 2>&1 || { tail -30 "$W/cargo.txt"; exit 1; }) & cargo=$!
app(){ # name url commit folder install build
 ( set -e; git init -q "$W/$1"; cd "$W/$1"; git fetch -q --depth=1 $2 $3; git checkout -q FETCH_HEAD; cd $4; eval "$5"; export PATH=$PWD/node_modules/.bin:$PATH; eval "$6" ) >"$OUT/build-$1.txt" 2>&1; echo "$1 build $?"; }
set +e
app memos https://github.com/usememos/memos.git 953676f08144512d293696ce1828a09d568a6a61 web "P 11.0.1" "vite build"
app frigate https://github.com/blakeblackshear/frigate.git 9e4d0a6ba192bceeb86e49c33c7bd16833b1eb0b web "npm ci" "vite build --base=/"
app angular-realworld https://github.com/realworld-apps/angular-realworld-example-app.git a7a19c511b0b25aab1d929a4c0fe6ba55aaeff5c . "git submodule update --init --depth 1; npm ci" "ng build"
wait $cargo || exit 1
cat >"$W/ask.py" <<'Q'
import json,sys,time,glob,urllib.request,urllib.parse,collections,os
name,port,home=sys.argv[1:4]
get=lambda p:json.load(urllib.request.urlopen(f'http://127.0.0.1:{port}{p}',timeout=60))
runs=get('/archive/runs.json'); runs=runs if isinstance(runs,list) else runs.get('runs') or runs.get('entries'); run=runs[0]
key=run.get('key') or run.get('id')
file=glob.glob(home+'/**/source-model.json',recursive=True)[0]
screens=[s['id'] for s in json.load(open(file)).get('screens',[])]
out=[];start=time.time()
for w,h in ((390,844),(1440,920)):
    for s in screens:
        since='';row=None;end=time.time()+90
        while time.time()<end:
            q=urllib.parse.urlencode({'run':key,'screen':s,'width':w,'height':h})
            try: a=get('/api/live?'+q+since)
            except Exception as e: row={'condition':'error','reason':str(e)[:200]}; break
            since='&since=%d'%a['revision']
            new=[x for x in a['screens'] if x['screen']==s]
            if new: row=new[0]
            if row and row['condition']!='loading': break
        out.append((w,s,row['condition'],row.get('reason'),bool(row.get('picture'))))
c=collections.Counter((o[0],o[2],o[4]) for o in out)
print(name,len(screens),'screens',{f'{k[0]} {k[1]} picture={k[2]}':v for k,v in c.items()},'builtExecution',run.get('builtExecution'))
for o in out:
    if o[2]=='incomplete': print('  INCOMPLETE',name,*o[:2],o[3])
for r,n in collections.Counter(str(o[3])[:120] for o in out if o[2] not in('current','incomplete')).most_common(6): print('  ',n,r)
json.dump(out,open(os.environ['OUT']+f'/live-{name}.json','w'))
Q
mkdir -p "$W/stub"; echo x >"$W/stub/index.html"; echo x >"$W/stub/x.wasm"; D=$R/target/debug/dui; $D --version
one(){ n=$1 d=$2 p=$3; H=$W/home-$n; mkdir -p "$H"; cd "$W/$n/$d"; HOME=$H DUI_OFFLINE=1 timeout 900 $D map . >"$OUT/map-$n.json" 2>"$OUT/map-$n.txt" || tail -c 600 "$OUT/map-$n.txt"
 f=$(find "$H" -name source-model.json | head -1); [ -n "$f" ] || { echo "$n no map"; return; }
 HOME=$H DUI_GPUI_WEB_DIR=$W/stub timeout 5400 $D open "$(dirname "$f")" --port $p --no-open >"$OUT/open-$n.txt" 2>&1 & sleep 5; timeout 5000 python3 "$W/ask.py" $n $p "$H"; }
one memos web 47401 & t0=$!
one frigate web 47402 & t1=$!
one angular-realworld . 47403 & t2=$!
wait $t0
wait $t1
wait $t2
echo "== the card that is too narrow for the title"
cd "$W"; mkdir trunk; curl -fsSL --retry 3 https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz -o trunk.tgz
echo '26fca8a9952e46cd7d8b8b9a2e2c1786c090fc14b8e10b6678ab4d0f9f1a385f  trunk.tgz' | sha256sum -c -; tar -xzf trunk.tgz -C trunk trunk; export PATH=$W/trunk:$PATH
mkdir -p card sl; ( cd sl; npm pack -s @shoelace-style/shoelace@2.20.1 >/dev/null; tar -xzf *.tgz; cp -r package/cdn ../card/shoelace )
echo PCFkb2N0eXBlIGh0bWw+CjxodG1sIGxhbmc9ImVuIj48aGVhZD48bWV0YSBjaGFyc2V0PSJ1dGYtOCI+PHRpdGxlPlNob3A8L3RpdGxlPgo8bGluayByZWw9InN0eWxlc2hlZXQiIGhyZWY9Ii4vc2hvZWxhY2UvdGhlbWVzL2xpZ2h0LmNzcyI+CjxzdHlsZT5ib2R5e21hcmdpbjoyNHB4O2ZvbnQtZmFtaWx5OnNhbnMtc2VyaWZ9c2wtY2FyZHt3aWR0aDozMjBweH08L3N0eWxlPjwvaGVhZD4KPGJvZHk+PGgxPk9yZGVyIDEwMjQ8L2gxPjxzbC1jYXJkIGlkPSJvcmRlciI+WW91ciBvcmRlciBpcyByZWFkeS48L3NsLWNhcmQ+CjxzY3JpcHQgdHlwZT0ibW9kdWxlIj4KaW1wb3J0ICIuL3Nob2VsYWNlL2NvbXBvbmVudHMvY2FyZC9jYXJkLmpzIjsKY29uc3QgY2FyZCA9IGRvY3VtZW50LnF1ZXJ5U2VsZWN0b3IoIiNvcmRlciIpOwphd2FpdCBjYXJkLnVwZGF0ZUNvbXBsZXRlOwovLyBUaGUgdG90YWwgY29tZXMgbGF0ZXIsIGFzIGZyb20gYSBzZXJ2ZXIuCnNldFRpbWVvdXQoKCkgPT4gewogIGNvbnN0IHRvdGFsID0gZG9jdW1lbnQuY3JlYXRlRWxlbWVudCgiZGl2Iik7CiAgdG90YWwuc2xvdCA9ICJmb290ZXIiOwogIHRvdGFsLnRleHRDb250ZW50ID0gIlRvdGFsOiA0MiBFVVIiOwogIGNhcmQuYXBwZW5kKHRvdGFsKTsKfSwgNTApOwovLyBUaGUgc2FtZSBjYXJkIHdpdGhvdXQgdGhlIGNvbW1lbnRzIHRoYXQgTGl0IHdyaXRlcy4Kc2V0VGltZW91dCgoKSA9PiB7CiAgY29uc3Qgd2FsayA9IGRvY3VtZW50LmNyZWF0ZVRyZWVXYWxrZXIoY2FyZC5zaGFkb3dSb290LCBOb2RlRmlsdGVyLlNIT1dfQ09NTUVOVCksIGZvdW5kID0gW107CiAgd2hpbGUgKHdhbGsubmV4dE5vZGUoKSkgZm91bmQucHVzaCh3YWxrLmN1cnJlbnROb2RlKTsKICBmb3IgKGNvbnN0IGNvbW1lbnQgb2YgZm91bmQpIGNvbW1lbnQucmVtb3ZlKCk7Cn0sIDEwMCk7Cjwvc2NyaXB0PjwvYm9keT48L2h0bWw+Cg== | base64 -d >card/index.html; cp "$R/adapters/render-gpui/scripts/chromium.mts" .; echo aW1wb3J0IGZzIGZyb20gIm5vZGU6ZnMiOwppbXBvcnQgeyBsYXVuY2hDaHJvbWUgfSBmcm9tICIuL2Nocm9taXVtLm10cyI7CmNvbnN0IFt1cmwsIG91dCwgY2xpY2ssIHNpemUgPSAiMTQ0MHg5MjAiXSA9IHByb2Nlc3MuYXJndi5zbGljZSgyKTsKY29uc3QgeyBjaHJvbWUsIGNhbGwgfSA9IGF3YWl0IGxhdW5jaENocm9tZSguLi4oc2l6ZS5zcGxpdCgieCIpLm1hcChOdW1iZXIpIGFzIFtudW1iZXIsIG51bWJlcl0pKTsKY29uc3Qgc2hvdCA9IGFzeW5jIChuYW1lOiBzdHJpbmcpID0+IGZzLndyaXRlRmlsZVN5bmMobmFtZSwgQnVmZmVyLmZyb20oKChhd2FpdCBjYWxsKCJQYWdlLmNhcHR1cmVTY3JlZW5zaG90IiwgeyBmb3JtYXQ6ICJwbmciIH0pKSBhcyB7IGRhdGE6IHN0cmluZyB9KS5kYXRhLCAiYmFzZTY0IikpOwpjb25zdCByZXN0ID0gKG1zOiBudW1iZXIpID0+IG5ldyBQcm9taXNlKChkb25lKSA9PiBzZXRUaW1lb3V0KGRvbmUsIG1zKSk7CmF3YWl0IGNhbGwoIlBhZ2UubmF2aWdhdGUiLCB7IHVybCB9KTsgYXdhaXQgcmVzdCgxMjAwMCk7IAppZiAoY2xpY2spIHsgZm9yIChjb25zdCBhdCBvZiBjbGljay5zcGxpdCgiOyIpKSB7IGNvbnN0IFt4LCB5XSA9IGF0LnNwbGl0KCIsIikubWFwKE51bWJlcik7CiAgZm9yIChjb25zdCB0eXBlIG9mIFsibW91c2VNb3ZlZCIsICJtb3VzZVByZXNzZWQiLCAibW91c2VSZWxlYXNlZCJdKSBhd2FpdCBjYWxsKCJJbnB1dC5kaXNwYXRjaE1vdXNlRXZlbnQiLCB7IHR5cGUsIHgsIHksIGJ1dHRvbjogdHlwZSA9PT0gIm1vdXNlTW92ZWQiID8gIm5vbmUiIDogImxlZnQiLCBjbGlja0NvdW50OiAxIH0pOwogIGF3YWl0IHJlc3QoMTUwMCk7IGF3YWl0IHNob3Qob3V0LnJlcGxhY2UoIi5wbmciLCAiLW1lbnUucG5nIikpOyB9IGF3YWl0IHJlc3QoMTQwMDApOyB9CmlmIChwcm9jZXNzLmVudi5LRVlTKSBmb3IgKGxldCBpID0gMTsgaSA8PSAxMjsgaSsrKSB7CiAgZm9yIChjb25zdCB0eXBlIG9mIFsia2V5RG93biIsICJrZXlVcCJdKSBhd2FpdCBjYWxsKCJJbnB1dC5kaXNwYXRjaEtleUV2ZW50IiwgeyB0eXBlLCBrZXk6ICItIiwgY29kZTogIk1pbnVzIiwgd2luZG93c1ZpcnR1YWxLZXlDb2RlOiAxODksIC4uLih0eXBlID09PSAia2V5RG93biIgPyB7IHRleHQ6ICItIiB9IDoge30pIH0pOwogIGF3YWl0IHJlc3QoNzAwKTsgaWYgKGkgJSAyID09PSAwKSBhd2FpdCBzaG90KG91dC5yZXBsYWNlKCIucG5nIiwgYC0ke2l9LnBuZ2ApKTsgfQphd2FpdCBzaG90KG91dCk7IGNocm9tZS5raWxsKCk7IHByb2Nlc3MuZXhpdCgwKTsK | base64 -d >view.mts
( cd "$R"; DUI_GPUI_WEB_DIR=$R/adapters/render-gpui/target/web cargo run --locked -q -p dui-check -- gpui-web-build --viewer 2>&1 | tail -3 )
export DUI_CHROMIUM=$(command -v google-chrome) DUI_GPUI_WEB_DIR=$R/adapters/render-gpui/target/web; H=$W/home-card; mkdir -p "$H"; ( cd card; HOME=$H timeout 120 $D map . --html-dir . --direct-only >"$OUT/card.txt" 2>&1 )
HOME=$H timeout 600 $D open "$(dirname "$(find "$H" -name source-model.json | head -1)")" --port 47390 --no-open >"$OUT/open-card.txt" 2>&1 & sleep 5
for s in 1440x920 390x844; do KEYS=1 node view.mts http://127.0.0.1:47390/ "$OUT/narrow-$s.png" "" $s; done; ls "$OUT"
gzip -f "$OUT"/map-*.json; kill $(jobs -p) 2>/dev/null; exit 0

