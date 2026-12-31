# The desktop viewer with one public app that has a dynamic route: number of screens and pictures, with main and with one change. No times.
set +e; set -uo pipefail
BASE=7426a56d84ffff00756345638622cf263a133224
D=$PWD W=$HOME/work; mkdir -p $W/bin; code=0
(sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers libvulkan1 imagemagick fonts-noto-core fonts-noto-color-emoji > $OUT/apt.log 2>&1; echo "packages $?"; mkdir -p $W/nsa; cd $W/nsa; git init -q; git fetch -q --depth 1 https://github.com/arhamkhnz/next-shadcn-admin-dashboard.git 9a84df667f3b8f9e9bc5d150555f2fc83d8a5637 && git checkout -q FETCH_HEAD; npm ci --no-audit --no-fund > $OUT/nsa.install 2>&1; echo "app $?") & apps=$!
npm ci --no-audit --no-fund > $OUT/npm.log 2>&1
cargo build --release --locked -p dui > $OUT/build-dui.log 2>&1 || { tail -30 $OUT/build-dui.log; exit 5; }
desk(){ cargo build --release --locked --manifest-path apps/desktop/Cargo.toml > $OUT/build-$1.log 2>&1 || { tail -30 $OUT/build-$1.log; exit 5; }; cp apps/desktop/target/release/dui-desktop $W/bin/dui-desktop-$1 || exit 5; echo "desktop $1 built"; }
desk after; git fetch -q --depth 1 origin $BASE && git checkout -q $BASE -- apps && rm -f apps/desktop/src/store/without_cells.rs && desk before; wait $apps
export NEXT_TELEMETRY_DISABLED=1 BROWSER=none HOME=$W/home; mkdir -p $HOME; X=$D/target/release/dui; cd $W/nsa; rm -rf .next
timeout 600 $X map . > $OUT/map.json 2> $OUT/map.err </dev/null; R=$(python3 -c "import json;print(json.load(open('$OUT/map.json'))['output'])"); python3 -c "import json;g=json.load(open('$R/graph.json'));print('screens in the archive',sum(n['kind']=='screen' for n in g['nodes']))"
node node_modules/next/dist/bin/next dev -p 4162 > $OUT/dev.log 2>&1 </dev/null & dev=$!
for i in $(seq 90); do curl -s -m 60 -o /dev/null http://localhost:4162/unauthorized && break; sleep 1; done; curl -s -m 100 -o /dev/null http://localhost:4162/dashboard/nothing-here
shot(){ local v=$1 n=$2; shift 2; cp $W/bin/dui-desktop-$v $D/target/release/dui-desktop; timeout 500 $X desktop --home $HOME/.dui --snapshot-pictures 1 --snapshot-out $OUT/$v.$n.png "$@" > $OUT/$v.$n.json 2> $OUT/$v.$n.err </dev/null; echo "== $v $n exit $?"
 python3 - $OUT/$v.$n.json <<'P'
import json,sys
t=open(sys.argv[1]).read(); d=json.loads(t[t.index('{'):]); s=d.get('summary') or {}
print('   summary',json.dumps(s)[:500]); live=d.get('live') or []; rows=live if isinstance(live,list) else live.get('screens',[]); print('   live rows',len(rows),[ (r.get('screen'),r.get('condition'),str(r.get('reason'))[:80]) for r in rows if 'not-found' in str(r.get('screen'))])
print('   labels',[e['label'] for e in d.get('elements',[]) if any(w in str(e.get('label')) for w in('not-found','Mock','mock'))][:8])
P
}
for v in before after; do shot $v overview.1440 --view overview --width 1440 --height 920; done
shot after overview.390 --view overview --width 390 --height 844
shot before card.1440 --server http://localhost:4162 --screen '/dashboard/*not-found' --view detail --width 1440 --height 920
for s in "1440 920" "390 844"; do shot after card.${s% *} --server http://localhost:4162 --screen '/dashboard/*not-found' --view detail --width ${s% *} --height ${s#* }; done
kill $dev; wait $dev 2>/dev/null; ls $OUT/*.png; for f in before.overview.1440 after.overview.1440 after.overview.390 after.card.1440 after.card.390; do [ -s $OUT/$f.png ] || code=1; done; exit $code
