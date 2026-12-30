B=92e3dddc9b8fe6886fca91876656fe8c3b868f4f A=0b18bfdeddc7bc53b18e347c37fc8cf4c3d575a9; export W=$HOME/work; mkdir -p $W $OUT; export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers > /dev/null
one(){ git checkout -q -f --detach $2; test "$(git rev-parse HEAD)" = $2; git diff --quiet $A $2 -- package-lock.json || npm ci --no-audit --no-fund >/dev/null; cargo build --release --locked -p dui > $OUT/build-$1.log 2>&1 || { tail -30 $OUT/build-$1.log; exit 1; }; cp target/release/dui $W/dui-$1; echo "built $1 $2"; }
one before $B; one after $A
cargo build --release --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir $W/draw --bin draw-models > $OUT/build-draw.log 2>&1 || { tail -30 $OUT/build-draw.log; exit 1; }
git clone -q https://github.com/satnaing/astro-paper.git $W/app; git -C $W/app checkout -q 217c4e3362aa481951a6e1cc8ebde4a468f1074c
( cd $W/app; npx -y pnpm@11 install --frozen-lockfile --ignore-scripts > $OUT/app.log 2>&1 || npx -y pnpm@10 install --frozen-lockfile --ignore-scripts >> $OUT/app.log 2>&1; ASTRO_TELEMETRY_DISABLED=1 npx astro build >> $OUT/app.log 2>&1 ) || { tail -20 $OUT/app.log; exit 1; }
echo "app built, $(find $W/app/dist/posts -name index.html | wc -l) pages under posts" 
cd $W/app; HOME=$W/home $W/dui-before map . > $W/map.json 2> $OUT/map.err || { tail -5 $OUT/map.err; exit 1; }
export RUN=$(python3 -c "import json,os;print(json.load(open(os.environ['W']+'/map.json'))['output'])"); cd $W
ex(){ which=$1 tag=$2 s=$3 w=$4 h=$5; n=$(echo "${s#route:/posts/}" | tr '/' '_')-$w; mkdir -p $W/$tag
 HOME=$W/home-$tag-$n timeout 200 $W/dui-$which expand $RUN/source-model.json --screen "$s" --width $w --height $h --execute --execute-root $W/app/dist --out $W/$tag/$n.json > $W/$tag/$n.log 2>&1 || { echo "$tag $n exit $?"; tail -c 300 $W/$tag/$n.log; }; rm -rf $W/home-$tag-$n; }
export -f ex
python3 - > $W/list <<'P'
import json,os
m=json.load(open(os.environ['RUN']+'/source-model.json'))
for x in m['screens']:
    i=x['id']
    if '/posts/' in i and not i.split('/')[-1].isdigit():
        for w,h in((1440,920),(390,844)):
            for a,t in(('before','before'),('after','after'),('before','control')): print(a,t,i,w,h)
P
wc -l < $W/list; xargs -P 4 -a $W/list -L1 bash -c 'ex "$@"' _ || true
# Assets of the run belong beside each model for the drawing.
for t in before after; do ln -s $RUN/asset-* $W/$t/ 2>/dev/null || true; done
python3 - > $W/draw.tsv <<'P'
import json,os,glob
W=os.environ['W']; os.makedirs(W+'/png',exist_ok=True)
for t in('before','after'):
    for f in sorted(glob.glob(f'{W}/{t}/*.json')):
        n=os.path.basename(f)[:-5]; w=int(n.rsplit('-',1)[1]); print(f'{f}\t{W}/png/{t}-{n}.png\t{w}\t{920 if w==1440 else 844}')
P
r=0; DUI_DRAW_BOXES=1 DUI_DRAW_RGBA=1 $W/draw/release/draw-models $W/draw.tsv > $OUT/draw.log 2>&1 || r=$?; echo "draw $r"; tail -3 $OUT/draw.log | cut -c1-300
python3 - <<'P'
import json,os,glob,shutil
W=os.environ['W'];O=os.environ['OUT']; bad=0; seen=0; names=[]
def load(t,n):
    m=json.load(open(f'{W}/{t}/{n}.json')); m.pop('diagnostics',None); return m
def ran(t,n):
    try: e=json.JSONDecoder().raw_decode(open(f'{W}/{t}/{n}.log').read())[0]['execution']; return 'ran' if 'evidence' in e and not e.get('fallback') else 'NOT RUN '+str(e.get('status'))+' '+str(e.get('reason'))[:120]
    except Exception as x: return 'NOT READ '+repr(x)[:80]
s=lambda m:json.dumps(m,sort_keys=True)
for l in sorted({(x.split()[2],x.split()[3]) for x in open(W+'/list')}):
    n=l[0].removeprefix('route:/posts/').replace('/','_')+'-'+l[1]; seen+=1; names.append(n)
    try: b,a,c=(load(t,n) for t in('before','after','control'))
    except Exception as e: print(n,'MISSING',repr(e)[:100]); bad+=1; continue
    pb,pa=(f'{W}/png/{t}-{n}.png' for t in('before','after'))
    try:
        x,y=(open(p+'.rgba','rb').read() for p in(pb,pa)); d=sum(x[i:i+4]!=y[i:i+4] for i in range(0,len(x),4)) if x!=y else 0; pic=f'{d} pixels differ of {len(x)//4}, {len(set(x[:400000:4]))} levels'
        if len(x)!=len(y): pic='SIZE DIFFERS'
    except Exception as e: pic='NO PICTURE '+repr(e)[:80]; bad+=1; d=0
    bars=[json.dumps(m['components']).count('myBar') for m in(b,a)]
    print(n,'|',ran('before',n),'/',ran('after',n),'| bar',bars,'| control','same' if s(b)==s(c) else 'DIFFERS','| model','same' if s(b)==s(a) else 'DIFFERS '+str([k for k in b if s(b[k])!=s(a.get(k))]),'|',pic)
    if d or 'astro-paper-v5' in n:
        for p in(pb,pa): shutil.copy(p,O)
norun=sum(ran(t,l)!='ran' for t in('before','after') for l in names)
print('pairs',seen,'without a result',bad,'expansions not run',norun)
raise SystemExit(bool(bad or norun or not seen))
P
e=$?; [ $r = 0 ] && exit $e; exit $r
