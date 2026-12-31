# The public pictures of the ten apps, read by main and by this commit. memos stays offline, and no tile server is asked.
set -o pipefail
BASE=04e8b3f7727c51921d65f952116eab50e7069fc5
export NEXT_TELEMETRY_DISABLED=1 ASTRO_TELEMETRY_DISABLED=1 NG_CLI_ANALYTICS=false npm_config_fund=false npm_config_audit=false COREPACK_ENABLE_STRICT=0
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 RUST_MIN_STACK=16777216
D=$PWD W=$HOME/w; mkdir -p "$W/bin" "$OUT/logs"; NEW=$(git rev-parse HEAD)
for h in tile.openstreetmap.org {a,b,c}.tile.openstreetmap.org tiles.openfreemap.org api.maptiler.com {a,b,c,d}.basemaps.cartocdn.com basemaps.cartocdn.com server.arcgisonline.com tiles.stadiamaps.com api.mapbox.com; do echo "127.0.0.1 $h"; done | sudo tee -a /etc/hosts > /dev/null
git fetch -q origin "$BASE"
builds() {
  git checkout -q "$BASE" && cargo build --release --locked -p dui && cp target/release/dui "$W/bin/dui-old" || return 1
  git checkout -q "$NEW" && cargo build --release --locked -p dui && cp target/release/dui "$W/bin/dui-new"
}
pn(){ npx -y pnpm@$1 "${@:2}"; }; export -f pn
app(){ ( set -e; git init -q "$W/$1"; cd "$W/$1"; git fetch -q --depth=1 "https://github.com/$2.git" "$3"; git checkout -q FETCH_HEAD; cd "$4"; bash -ec "$5"; export PATH=$PWD/node_modules/.bin:$PATH; bash -ec "$6" ) > "$OUT/logs/$1-build.txt" 2>&1; echo "app $1 $?"; }
one(){ case $1 in
large-router) mkdir -p "$W/$1"; git -C "$D" archive "$BASE" fixtures/large-router | tar x -C "$W/$1" --strip-components=2; ( cd "$W/$1" && npm ci && node_modules/.bin/vite build ) > "$OUT/logs/$1-build.txt" 2>&1; echo "app $1 $?";;
shadcn-admin) app $1 satnaing/shadcn-admin e16c87f213a5ba5e45964e9b67c792105ec74d26 . "pn 10.33.2 install --frozen-lockfile" "vite build";;
shadcn-vue-admin) app $1 Whbbit1999/shadcn-vue-admin 8979c8e0b454b72071dde2d5d304e917ac142234 . "pn 11.28.11 install --frozen-lockfile" "vite build";;
memos) app $1 usememos/memos 953676f08144512d293696ce1828a09d568a6a61 web "pn 11.0.1 install --frozen-lockfile" "vite build";;
frigate) app $1 blakeblackshear/frigate 9e4d0a6ba192bceeb86e49c33c7bd16833b1eb0b web "npm ci" "vite build --base=/";;
angular-realworld) app $1 realworld-apps/angular-realworld-example-app a7a19c511b0b25aab1d929a4c0fe6ba55aaeff5c . "git submodule update --init --depth 1; npm ci" "ng build";;
astrowind) app $1 onwidget/astrowind 14e1a691f80548dcc36370847b1a02c0d0b12821 . "npm ci" "astro build";;
astro-paper) app $1 satnaing/astro-paper 217c4e3362aa481951a6e1cc8ebde4a468f1074c . "pn 10.33.2 install --frozen-lockfile" "astro build && pagefind --site dist";;
next-shadcn-admin) app $1 arhamkhnz/next-shadcn-admin-dashboard 9a84df667f3b8f9e9bc5d150555f2fc83d8a5637 . "npm ci" "next build";;
shadcn-store) app $1 shadcnstore/shadcn-dashboard-landing-template 148234476980e909d85cd857f4e25ad3407c01bc . "pn 10.33.2 install --frozen-lockfile" "next build";;
esac; }
APPS="shadcn-admin memos frigate shadcn-store next-shadcn-admin shadcn-vue-admin astro-paper astrowind angular-realworld large-router"
( for a in $APPS; do one $a; done ) & A=$!
builds > "$OUT/logs/builds.txt" 2>&1 || { tail -40 "$OUT/logs/builds.txt"; exit 1; }
wait $A; echo "builds done $(date +%T)"
cat > "$W/pick.py" <<'P'
import json,sys
m=json.load(open(sys.argv[1])); seen={}
for s in m['screens']:
    r=s.get('route')
    if isinstance(r,str) and r.startswith('/') and not any(c in r for c in ':[*${'): seen.setdefault(r.rstrip('/') or '/',s['component'])
k=sorted(seen,key=lambda r:(r!='/',r)); n=int(sys.argv[2]); step=max(1,len(k)/n)
for i in range(min(n,len(k))): r=k[int(i*step)]; print(r+'\t'+seen[r])
P
folder() { case $1 in memos|frigate) echo "$W/$1/web";; *) echo "$W/$1";; esac; }
work() { # one app: the same model, then every screen with both builds, each with a home and a cache of its own, empty at the start
  local a=$1 F H M v i k offline=; F=$(folder $a); cd "$F" || return
  [ $a = memos ] && offline=--offline
  H=$W/home-$a; mkdir -p "$H"; HOME=$H timeout 900 "$W/bin/dui-old" map . --offline > "$OUT/logs/$a-map.json" 2> "$OUT/logs/$a-map.txt" || tail -3 "$OUT/logs/$a-map.txt"
  M=$(ls -t "$H"/.dui/projects/*/runs/*/source-model.json | head -1); python3 -I "$W/pick.py" "$M" 24 > "$OUT/$a-routes.txt"
  i=0; while IFS=$'\t' read -r p c; do i=$((i+1))
    # Which build goes first changes from screen to screen.
    for v in $([ $((i % 2)) = 0 ] && echo old new || echo new old); do k=0; mkdir -p "$W/out/$a/$v" "$W/own/$a/$v"
      DUI_REMOTE_CACHE=$W/cache/$a/$v HOME=$W/own/$a/$v timeout 300 "$W/bin/dui-$v" expand "$M" --component "$c" --width 1440 --height 920 --out "$W/out/$a/$v/$i.json" --execute $offline > /dev/null 2> "$W/out/$a/$v/$i.err" < /dev/null || k=$?
      [ $k = 0 ] || echo "$a $p $v ends with $k: $(tail -c 160 "$W/out/$a/$v/$i.err" | tr '\n' ' ')"
    done; done < "$OUT/$a-routes.txt"
  echo "$a: $i screens"
}
export -f work folder; export W OUT
printf '%s\n' $APPS | xargs -P 3 -I{} bash -c 'work {}'
cat > "$W/compare.py" <<'P'
import json,os,re,sys
from pathlib import Path
W=Path(os.environ['W']); apps=sys.argv[1:]; bad=0; pictures=0
def kept(a,v):
    out={}
    for f in (W/'cache'/a/v/'entries').glob('*.json'):
        e=json.load(open(f)); out[e['url']]=e
    return out
def used(a,v):
    # What each screen shows: the outside files in its model, by kind, and the reasons of the missing ones.
    shown={}; missing=set()
    for f in sorted((W/'out'/a/v).glob('*.json')):
        t=f.read_text(); m=json.loads(t)
        for r in (m.get('executedDocument') or {}).get('remoteResources') or []:
            shown.setdefault((r['kind'],r['url']),set()).add(f.stem)
        missing|=set(re.findall(r'https?://[^\s"\\]+: (?:HTTP \d+|request failed[^"\\]{0,80}|host [^"\\]{0,60}|bounded[^"\\]{0,60})',t))
    return shown,missing
for a in apps:
    (so,mo),(sn,mn)=used(a,'old'),used(a,'new'); ko,kn=kept(a,'old'),kept(a,'new')
    pic=lambda s:{k:v for k,v in s.items() if k[0] in('img','svg-image','svg-use','icon')}
    po,pn=pic(so),pic(sn); lost=sorted(set(po)-set(pn)); more=sorted(set(pn)-set(po)); pictures+=len(pn)
    screens=sum(len(x) for x in pn.values()); fewer=[k for k in po if k in pn and po[k]-pn[k]]
    same=sum(1 for k in po if k in pn and ko.get(k[1],{}).get('sha256')==kn.get(k[1],{}).get('sha256'))
    kinds={}
    for k,_ in sn: kinds[k]=kinds.get(k,0)+1
    print(f'{a}: pictures main {len(po)}, now {len(pn)} on {screens} places, same bytes {same}, lost {len(lost)}, only now {len(more)}, on fewer screens {len(fewer)} | all outside files now {kinds} | models {len(list((W/"out"/a/"old").glob("*.json")))} and {len(list((W/"out"/a/"new").glob("*.json")))}')
    for k in lost: print('  LOST',k,[x for x in mn if x.startswith(k[1])])
    for k in more: print('  only now',k)
    for k in fewer: print('  FEWER',k,sorted(po[k]-pn[k]))
    for k in sorted(po): 
        o,n=ko.get(k[1],{}),kn.get(k[1],{})
        if n and o.get('sha256')!=n.get('sha256'): print('  other bytes',k[1][:120],o.get('contentType'),o.get('bytes'),'->',n.get('contentType'),n.get('bytes'))
    for x in sorted(mn-mo): print('  missing only now:',x[:200])
    for x in sorted(mo&mn): print('  missing in both:',x[:200])
    bad+=len(lost)+len(fewer)
    hosts=sorted({re.sub(r'^https?://([^/:]+).*',r'\1',u) for _,u in sn}); print('  hosts',hosts)
print('pictures now',pictures,'lost or on fewer screens',bad)
sys.exit(1 if bad or not pictures else 0)
P
k=0; python3 -I "$W/compare.py" $APPS | tee "$OUT/summary.txt" || k=$?
gzip -9 "$OUT"/logs/*-map.json; exit $k
