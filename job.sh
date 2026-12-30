# What /api/live says of every screen of these apps, each run from its own build.
export NEXT_TELEMETRY_DISABLED=1 ASTRO_TELEMETRY_DISABLED=1 NG_CLI_ANALYTICS=false COREPACK_ENABLE_STRICT=0 npm_config_verify_deps_before_run=false CARGO_PROFILE_DEV_DEBUG=0
R=$PWD; W=$HOME/ten; mkdir -p "$W"
P(){ npx -y pnpm@$1 install --frozen-lockfile; }
(cargo build --locked -p dui >"$W/cargo.txt" 2>&1 || { tail -30 "$W/cargo.txt"; exit 1; }) & cargo=$!
app(){ # name url commit folder install build
 ( set -e; git init -q "$W/$1"; cd "$W/$1"; git fetch -q --depth=1 $2 $3; git checkout -q FETCH_HEAD; cd $4; eval "$5"; export PATH=$PWD/node_modules/.bin:$PATH; eval "$6" ) >"$OUT/build-$1.txt" 2>&1; echo "$1 build $?"; }
set +e
app shadcn-admin https://github.com/satnaing/shadcn-admin.git e16c87f213a5ba5e45964e9b67c792105ec74d26 . "P 10.33.2" "vite build"
app shadcn-vue-admin https://github.com/Whbbit1999/shadcn-vue-admin.git 8979c8e0b454b72071dde2d5d304e917ac142234 . "P 11.28.11" "vite build"
app astrowind https://github.com/onwidget/astrowind.git 14e1a691f80548dcc36370847b1a02c0d0b12821 . "npm ci" "astro build"
app astro-paper https://github.com/satnaing/astro-paper.git 217c4e3362aa481951a6e1cc8ebde4a468f1074c . "P 10.33.2" "astro build && pagefind --site dist"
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
one shadcn-admin . 47401 & t0=$!
one shadcn-vue-admin . 47402 & t1=$!
one astrowind . 47403 & t2=$!
one astro-paper . 47404 & t3=$!
wait $t0
wait $t1
wait $t2
wait $t3
gzip -f "$OUT"/map-*.json; kill $(jobs -p) 2>/dev/null; exit 0

