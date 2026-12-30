# Pictures of the browser viewer's map before and after #3226, drawn by the viewer itself without a browser, and compared byte for byte.
set +e; set -uo pipefail; export RUST_MIN_STACK=134217728 CARGO_PROFILE_DEV_OPT_LEVEL=1 CARGO_PROFILE_TEST_OPT_LEVEL=1; BASE=226da17d80c8871c1fc54713e62f60eb341664e8; D=$PWD; W=$HOME/real; mkdir -p $W/apps $W/pnpm
( sudo apt-get update -q; sudo apt-get install -y -q mesa-vulkan-drivers libwayland-dev fonts-liberation fonts-noto-color-emoji imagemagick ) > $OUT/apt.log 2>&1
cat > /tmp/patch.py <<'P'
import sys
p=sys.argv[1]+'/apps/desktop/src/snapshot/link_pictures.rs'; s=open(p).read()
i=s.index('        let keys = [\n            "right",'); j=s.index('        ];',i)+len('        ];')
s=s[:i]+'        let keys = ["t", "-", "-", "-", "-", "-", "-", "t", "0", "right", "=", "=", "=", "=", "=", "down", "t"];'+s[j:]
a='for full_1x in [false, true] {'; assert s.count(a)==1
s=s.replace(a,'for full_1x in [false, true].into_iter().take(0) {'); open(p,'w').write(s)
P
cat > /tmp/seen.py <<'P'
# every third screen was left for the screen five places further: an observed link beside the discovered ones
import json,sys
m=json.load(open(sys.argv[1])); C={c['id']:c for c in m['components']}; S=m['screens']; n=0
def first(x):
    if isinstance(x,dict):
        if x.get('kind')=='element' and 'id' in x: return x['id']
        x=list(x.values())
    if isinstance(x,list):
        for v in x:
            r=first(v)
            if r: return r
for i in range(0,len(S),3):
    to=S[(i+5)%len(S)]; e=first(C[S[i]['component']].get('root'))
    if e and to.get('route'):
        S[i]['departures']=[{"state":"default","replay":"case","step":0,"action":"click","element":e,"route":to['route'],"to":{"kind":"screen","screen":to['id']},"inputs":{"cookies":[],"queryKeys":[],"sessionStorage":[],"storage":[]}}]; n+=1
json.dump(m,open(sys.argv[2],'w')); print(len(S),'screens,',len(m['edges']),'links in the source,',n,'observed')
P
git fetch -q --depth 1 origin $BASE; git worktree add -q --detach /tmp/before $BASE; git worktree add -q --detach /tmp/after HEAD
for x in before after; do python3 -I /tmp/patch.py /tmp/$x || exit 1; done; rustc --version
( cargo build --release --locked -p dui 2>&1 | tail -1
  mkdir -p $W/apps/astrowind; cd $W/apps/astrowind; git init -q; git fetch -q --depth 1 https://github.com/onwidget/astrowind.git 14e1a691f80548dcc36370847b1a02c0d0b12821; git checkout -q FETCH_HEAD
  npm ci --no-audit --no-fund > $OUT/astrowind.install 2>&1; ASTRO_TELEMETRY_DISABLED=1 node_modules/.bin/astro build > $OUT/astrowind.build 2>&1; echo "astrowind build $?"
  cp -R $D/fixtures/large-router $W/apps/large-router; cd $W/apps/large-router; npm ci --no-audit --no-fund > $OUT/large-router.install 2>&1; npm run build > $OUT/large-router.build 2>&1; echo "large-router build $?"
  for a in astrowind large-router; do cd $W/apps/$a; mkdir -p /tmp/h/$a; HOME=/tmp/h/$a $D/target/release/dui map . > $OUT/$a.map.json 2>$OUT/$a.map.err; echo "$a map $?"; done )
A=$(dirname $(find /tmp/h/astrowind/.dui/projects -name expanded-model.json | head -1)); L=$(dirname $(find /tmp/h/large-router/.dui/projects -name expanded-model.json | head -1)); mkdir -p /tmp/seen
python3 -I /tmp/seen.py $L/expanded-model.json /tmp/seen/expanded-model.json || exit 1
python3 -I -c "import json;m=json.load(open('$A/expanded-model.json'));print('astrowind',len(m['screens']),'screens,',len(m['edges']),'links')"
for x in before after; do ( cd /tmp/$x/apps/desktop; for r in astrowind=$A mixed=/tmp/seen; do s0=$(date +%s); DUI_LINK_HOME=/tmp/h/astrowind/.dui DUI_LINK_RUN=${r#*=} DUI_LINK_PICTURES=$OUT/$x/${r%%=*} CARGO_TARGET_DIR=/tmp/target-$x cargo test --locked draw_the_links -- --ignored > $OUT/$x-${r%%=*}.log 2>&1; echo "$x ${r%%=*} exit $? after $(( $(date +%s)-s0 )) s"; grep "panicked\|^error" -A6 $OUT/$x-${r%%=*}.log | head -30; done ); done
cd $OUT; ls before/* | head -90; for f in $(cd before; find . -name "*.png" | sort); do if cmp -s before/$f after/$f; then echo "SAME $f"; else echo "DIFFERENT $f: $(compare -metric AE before/$f after/$f null: 2>&1) pixels, over 5%: $(compare -metric AE -fuzz 5% before/$f after/$f null: 2>&1)"; fi; done; echo JOBDONE
