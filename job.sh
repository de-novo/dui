# Real apps with the program before and after a change: every screen live with the program before and after, its model and its pictures
# at 1440x920 and 390x844. The program before runs twice, to see what differs between two equal runs.
R=$PWD; W=$HOME/w; mkdir -p $W $OUT/logs; export npm_config_fund=false npm_config_audit=false NEXT_TELEMETRY_DISABLED=1 ASTRO_TELEMETRY_DISABLED=1 NG_CLI_ANALYTICS=false BROWSER=none HUSKY=0
APPS="shadcn-store shadcn-admin large-router angular-realworld"
sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers libegl1 libgl1-mesa-dri fonts-liberation psmisc > $OUT/logs/apt.log 2>&1
b(){ cargo build --release --locked -p dui --bin dui && cargo build --release --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target --bin draw-models && cp target/release/dui $W/dui-$1 && cp adapters/render-gpui/target/release/draw-models $W/draw-$1; }
cp -R fixtures/large-router $W/large-router-src
# First: is the commit of the program before here?
git cat-file -e 082eb57005e89abc7ca978e0871e11f7b680883d^{commit} || git fetch -q origin 082eb57005e89abc7ca978e0871e11f7b680883d || { echo "the commit before is missing"; exit 1; }
git rev-parse HEAD; b new > $OUT/logs/build-new.log 2>&1 || { tail -n 30 $OUT/logs/build-new.log; exit 1; }
git checkout -q -f 082eb57005e89abc7ca978e0871e11f7b680883d; git rev-parse HEAD; b old > $OUT/logs/build-old.log 2>&1 || { tail -n 30 $OUT/logs/build-old.log; exit 1; }
cp $W/dui-old $W/dui-old2; cp $W/draw-old $W/draw-old2
VS="old new old2" MORE=
cat > $W/ask.cjs <<'J'
const [port,w,h,out,...only]=process.argv.slice(2),fs=require('fs');const b='http://127.0.0.1:'+port,t0=Date.now();
const js=async(u,ms=45000)=>(await fetch(u,{signal:AbortSignal.timeout(ms)})).json();
const url=(key,screen,since)=>{const u=new URL(b+'/api/live');for(const [k,v] of Object.entries({run:key,screen,width:w,height:h,viewer:'m',...(since!==undefined&&{since})}))u.searchParams.set(k,v);return u};
(async()=>{const key=(await js(b+'/archive/runs.json'))[0].key;let list=only;
if(!list.length){const d=await js(url(key,'route:/'));list=(d.screens||[]).map(s=>s.screen)}
console.log('screens',list.length);const done={};
for(const screen of list){let since,last,t=Date.now();while(Date.now()-t<(+process.env.EACH||60000)){let d;try{d=await js(url(key,screen,since))}catch(e){last={condition:'no answer '+e};continue}
 since=d.revision;last=(d.screens||[]).find(s=>s.screen===screen)||last;if(last&&['current','failed','unbuilt','silent'].includes(last.condition))break}
 const f=screen.replace(/[^\w-]+/g,'_');if(last?.picture)fs.writeFileSync(`${out}/${f}.model.json`,Buffer.from(await (await fetch(b+'/api/live/model?number='+last.picture.number)).arrayBuffer()));
 if(last?.picture){const text=fs.readFileSync(`${out}/${f}.model.json`,'utf8');for(const name of new Set(text.match(/asset-[0-9a-f]{64}\.\w+/g)||[])){if(fs.existsSync(out+'/'+name))continue;
  for(let n=0;n<3;n++){try{const a=await fetch(b+'/archive/'+name,{signal:AbortSignal.timeout(30000)});if(a.ok){fs.writeFileSync(out+'/'+name,Buffer.from(await a.arrayBuffer()));break}}catch{}}}}
 done[screen]={file:f,...last};console.log(((Date.now()-t0)/1000).toFixed(0),screen,last?.condition,(last?.reason||'').slice(0,160));fs.writeFileSync(out+'/screens.json',JSON.stringify(done,null,1))}
process.exit()})().catch(e=>{console.log(String(e));process.exit(1)});
J
mkdir -p $W/bin $W/far; cat > $W/bin/curl <<'J'
#!/bin/bash
for u; do :; done; f=$W/far/$(printf %s "$u" | sha256sum | cut -c1-64)
( flock 9; [ -s $f ] || [ -e $f.failed ] || /usr/bin/curl -L --silent --show-error --fail --retry 2 --max-time 30 -o $f "$u" || { rm -f $f; printf %s "$u" > $f.failed; } ) 9> $f.lock
[ -s $f ] && cat $f
J
chmod +x $W/bin/curl
cat > $W/refused.py <<'J'
# The image addresses that dui has no file for and that the app's own server refuses too.
import glob,json,sys,urllib.request,urllib.error,urllib.parse,os
O,base=sys.argv[1:]; seen={}
def word(v): return v.get('value') if isinstance(v,dict) else v
def ask(url):
    try:
        with urllib.request.urlopen(urllib.request.Request(url,headers={'Accept':'image/*','User-Agent':'Mozilla/5.0'}),timeout=20) as a: kind=a.headers.get('Content-Type') or ''; return ('' if kind.startswith('image/') or kind=='application/octet-stream' else f'{a.status} {kind}')
    except urllib.error.HTTPError as e: return f'status {e.code}'
    except Exception as e: return '' if url.startswith(base) else f'no answer {type(e).__name__}'
def walk(n,at):
    if isinstance(n,dict):
        if n.get('kind')=='external' and n.get('url'): seen.setdefault('address '+n['url'],n['url'])
        p=n.get('props')
        if n.get('tag')=='img' and isinstance(p,dict):
            src=word(p.get('src')) or word(p.get('srcset'))
            if src and not p.get('assetSrc') and not str(src).startswith('data:'): seen.setdefault('img '+str(src)[:120],urllib.parse.urljoin(at,str(src).split()[0]))
        for x in n.values(): walk(x,at)
    elif isinstance(n,list):
        for x in n: walk(x,at)
for sub in('','narrow/'):
    if not os.path.exists(f'{O}/{sub}screens.json'): continue
    for screen,x in json.load(open(f'{O}/{sub}screens.json')).items():
        f=f"{O}/{sub}{x['file']}.model.json"
        if os.path.exists(f): walk(json.load(open(f)),base+(screen[6:] if screen.startswith('route:/') else '/'))
no={}
for name,url in seen.items():
    said=ask(url)
    if said: no[name]=said
    print(name,'|',said or 'has it')
json.dump(no,open(O+'/refused.json','w')); print(f'{len(seen)} addresses without a file, {len(no)} refused by the server too')
J
cat > $W/cmp.py <<'J'
import glob,os,re,sys,hashlib,shutil,json,collections
W,OUT=sys.argv[1:]; os.makedirs(OUT,exist_ok=True)
far={open(p).read() for p in glob.glob(os.environ['W']+'/far/*.failed')}
def word(v): return v.get('value') if isinstance(v,dict) else v
def refused(v):
    try: return set(json.load(open(f'{W}/out-{v}/refused.json')))
    except Exception: return set()
nobody=refused('old')&refused('new')
def missing(v,picture):
    # What a picture lacks: the picture, an image or font file, or an image of another site.
    name,size=picture[:-4].rsplit('-',1); folder=f'{W}/out-{v}/'; lost=set()
    try: text=open(f'{folder}{name}.model.json').read(); report=json.load(open(f'{W}/out-{v}/pic/{picture}.json')); model=json.loads(text)
    except Exception as e: return {'no picture'}
    if not os.path.exists(f'{W}/out-{v}/pic/{picture}'): return {'no picture'}
    lost|={'file '+a for a in re.findall(r'asset-[0-9a-f]{64}\.\w+',text) if not os.path.exists(folder+a)}
    lost|={'font '+i['text']+': '+i['reason'] for k in('unresolved','unrenderable') for i in report.get(k,[]) if i.get('property')=='fontFamily' and 'did not load' in i.get('reason','')}
    def walk(n):
        if isinstance(n,dict):
            if n.get('kind')=='external' and n.get('url') in far: lost.add('address '+n['url'])
            p=n.get('props')
            if n.get('tag')=='img' and isinstance(p,dict):
                src=word(p.get('src')) or word(p.get('srcset'))
                if src and not p.get('assetSrc') and not str(src).startswith('data:'): lost.add('img '+str(src)[:120])
            for x in n.values(): walk(x)
        elif isinstance(n,list):
            for x in n: walk(x)
    walk(model); return lost
def norm(b):
    # Differ between two equal runs: run ids, the build, temporary folders, times of a download, and the hash of the page with these in it.
    for a,r in((rb'\b000\d{13}-[A-Za-z0-9_-]{6}',b'RUN'),(rb'0\.0\.1-dev\+[0-9a-f]+',b'BUILD'),(rb'/tmp/dui-\w{6}(/\.tmp\w{6})?',b'/tmp/T'),(rb'\?X-Amz-[^"]*',b''),(rb'\bfaq-[a-z0-9]{6}\b',b'faq-ID'),(rb'"fetchedAt":\s?"[^"]*"',b'"fetchedAt":""'),(rb'("path":\s?"browserless-dom\.json"[^{}]{0,80}"sha256":\s?")[0-9a-f]{64}',rb'\1')): b=re.sub(a,r,b)
    return b
def read(v,sub,end,f=lambda b:b): return {os.path.basename(p):hashlib.sha256(f(open(p,'rb').read())).hexdigest() for p in glob.glob(f'{W}/out-{v}/{sub}*{end}')}
for what,sub,end,f in(('models','','.model.json',norm),('pictures','pic/','.png',lambda b:b)):
    o,n,o2=(read(v,sub,end,f) for v in('old','new','old2'))
    d=lambda a,b:sorted(k for k in a.keys()|b.keys() if a.get(k)!=b.get(k))
    print(f'RESULT {what}: old {len(o)} new {len(n)} again {len(o2)}; old/new different {len(d(o,n))} {d(o,n)[:12]}; old/again different {len(d(o,o2))} {d(o,o2)[:12]}')
    if what=='pictures':
        lost={k:(missing('old',k),missing('new',k)) for k in sorted(o.keys()|n.keys())}
        # What the app's server refuses too, alike in both runs, is missing in a browser as well.
        both={k:(a|b if a!=b else a-nobody) for k,(a,b) in lost.items()}; bare={k for k,(a,b) in lost.items() if not both[k] and a}
        for size in('1440','390'):
            all_=[k for k in both if k.endswith(f'-{size}.png')]; whole=[k for k in all_ if not both[k]]; unlike=[k for k in whole if o[k]!=n[k]]
            why=collections.Counter(x for k in all_ for x in both[k])
            print(f'RESULT pictures at {size}: compared {len(whole)} ({len([k for k in whole if k in bare])} of them: the app has no file), not compared {len(all_)-len(whole)}; of the compared, different {len(unlike)} {unlike[:12]}; missing in the others: {why.most_common(8)}')
        json.dump({'not compared':{k:sorted(x) for k,x in both.items() if x},'the app has no file':{k:sorted(lost[k][0]) for k in sorted(bare)}},open(f'{OUT}/missing.json','w'),indent=1)
    for k in d(o,n)[:12]:
        for v in('old','new','old2'):
            p=f'{W}/out-{v}/{sub}{k}'
            if os.path.exists(p): os.makedirs(f'{OUT}/diff/{v}',exist_ok=True); shutil.copy(p,f'{OUT}/diff/{v}/{k}')
# What differs in the models, over every screen: "equal" and "only a checksum" must not read the same.
import json
from collections import Counter
def fields(a,b,p,o):
    if type(a)!=type(b): o.add(p)
    elif isinstance(a,dict):
        for k in a.keys()|b.keys():
            if k not in a or k not in b: o.add(f'{p}/{k} (only {"new" if k in b else "old"})')
            else: fields(a[k],b[k],f'{p}/{k}',o)
    elif isinstance(a,list):
        if a and b and all(isinstance(x,dict) and 'path' in x and 'sha256' in x for x in a+b):
            A,B=({x['path']:x for x in l} for l in(a,b))
            o|={f'{p}/{k}' for k in A.keys()|B.keys() if A.get(k)!=B.get(k)}; return
        if len(a)!=len(b): o.add(p+' (length)')
        for x,y in zip(a,b): fields(x,y,p+'[]',o)
    elif a!=b: o.add(p)
def of(x,y):
    o=set(); fields(x,y,'',o); return {re.sub(r'(/children\[\])+','/...',k) for k in o}
change,noise,n,broken=Counter(),Counter(),0,[]
for p in sorted(glob.glob(f'{W}/out-new/*.model.json')):
    k=os.path.basename(p)
    try: old,new,old2=(json.loads(norm(open(f'{W}/out-{v}/{k}','rb').read())) for v in('old','new','old2'))
    except (OSError,ValueError) as e: broken.append((k,type(e).__name__)); continue
    # The second run before is the nearer one: the first map of a Next.js app rewrites its build.
    n+=1; loud=of(old,old2); noise.update(loud); change.update(of(old2,new)-loud)
print(f'RESULT model fields: {n} screens read in all three runs, not read {broken}; differ only with the change: {dict(change.most_common(25))}; differ between two equal runs: {dict(noise.most_common(8))}')
J
cat > $W/app.sh <<'APP_END'
# app.sh APP PORT: installs one app, runs each program of $VS live on it, draws what it shows, removes the app.
A=$1 P=$2 V=$((P+500)); T=$W/$A; O0=$OUT/logs/$A; mkdir -p $T/web $O0; sub=.; echo v > $T/web/index.html; : > $T/web/v.wasm; export EACH=90000
get(){ git init -q $T/app; cd $T/app; git fetch -q --depth=1 $1 $2; git checkout -q -f FETCH_HEAD; }
pn(){ npx -y pnpm@11.28.11 install --frozen-lockfile --ignore-scripts; }
grab(){ find ${TMPDIR:-/tmp} -name 'asset-*' -type f 2>/dev/null | while read -r f; do cp -n "$f" "$1/" 2>/dev/null; done; true; }
prepare(){ set -e; case $A in
 next-shadcn-admin) get https://github.com/arhamkhnz/next-shadcn-admin-dashboard.git 9a84df667f3b8f9e9bc5d150555f2fc83d8a5637; npm ci --ignore-scripts; npm run build;;
 shadcn-store) get https://github.com/shadcnstore/shadcn-dashboard-landing-template.git 148234476980e909d85cd857f4e25ad3407c01bc; pn; npx next build;;
 shadcn-admin) get https://github.com/satnaing/shadcn-admin.git e16c87f213a5ba5e45964e9b67c792105ec74d26; pn;;
 shadcn-vue-admin) get https://github.com/Whbbit1999/shadcn-vue-admin.git 8979c8e0b454b72071dde2d5d304e917ac142234; pn;;
 angular-realworld) get https://github.com/realworld-apps/angular-realworld-example-app.git a7a19c511b0b25aab1d929a4c0fe6ba55aaeff5c; git -c submodule.fetchJobs=2 submodule update -q --init --depth 1 realworld; npx -y bun@1.3 install --frozen-lockfile --ignore-scripts;;
 astrowind) get https://github.com/onwidget/astrowind.git 14e1a691f80548dcc36370847b1a02c0d0b12821; npm ci --ignore-scripts; npx astro build;;
 astro-paper) get https://github.com/satnaing/astro-paper.git 217c4e3362aa481951a6e1cc8ebde4a468f1074c; pn; npx astro build;;
 memos) get https://github.com/usememos/memos.git 953676f08144512d293696ce1828a09d568a6a61; cd web; pn;;
 frigate) get https://github.com/blakeblackshear/frigate.git 9e4d0a6ba192bceeb86e49c33c7bd16833b1eb0b; cd web; npm ci --ignore-scripts;;
 large-router) cp -R $W/large-router-src $T/app; cd $T/app; npm ci --ignore-scripts;;
esac; }
(prepare) > $O0/install.log 2>&1; [ $? = 0 ] || { echo "RESULT $A NOT COMPARED: not installed"; touch $W/bad; tail -n 20 $O0/install.log; exit 1; }
case $A in memos|frigate) sub=web;; esac; cd $T/app/$sub
case $A in
 next-shadcn-admin|shadcn-store) C="node_modules/.bin/next dev -p $P -H localhost";;
 angular-realworld) C="node_modules/.bin/ng serve --port $P --host localhost";;
 astrowind|astro-paper) C="node_modules/.bin/astro dev --port $P --host localhost";;
 frigate) C="npx -y -p node@24 -- node node_modules/.bin/vite --port $P --strictPort --host localhost";;
 *) C="node_modules/.bin/vite --port $P --strictPort --host localhost";;
esac
for v in $VS; do O=$T/out-$v; H=$T/home-$v; mkdir -p $O/pic $O/narrow $H; L=$O0/$v
 HOME=$H timeout 900 $W/dui-$v map . > $L-map.json 2> $L-map.err; echo "$A $v map $?"; run=$(python3 -I -c 'import json,sys;print(json.load(open(sys.argv[1]))["output"])' $L-map.json)
 HOME=$H setsid env -u CI $C > $L-dev.log 2>&1 < /dev/null & D=$!
 curl -s -o /dev/null --retry 120 --retry-connrefused --retry-delay 1 -m 180 http://localhost:$P/
 HOME=$H DUI_GPUI_WEB_DIR=$T/web setsid $W/dui-$v serve "$run" --port $V --server http://localhost:$P > $L-serve.log 2>&1 < /dev/null & S=$!
 curl -s -o /dev/null --retry 60 --retry-connrefused --retry-delay 1 http://127.0.0.1:$V/
 node $W/ask.cjs $V 1440 920 $O > $L-ask.log 2>&1; tail -n 1 $L-ask.log; cp $O/screens.json $L-screens.json
 [ -n "$MORE" ] && . $W/more.sh
 # A screen that its page lost to the memory cap gets one more try with a fresh follower, so that it is compared too.
 lost=$(python3 -I -c 'import json,sys;print(" ".join(k for k,x in json.load(open(sys.argv[1])).items() if "memory-cap" in (x.get("reason") or "") and not x.get("picture")))' $O/screens.json)
 if [ -n "$lost" ]; then
  grab $O
  kill -- -$S 2>/dev/null; fuser -k $V/tcp 2>/dev/null; sleep 3; mkdir -p $T/again-$v
  HOME=$H DUI_GPUI_WEB_DIR=$T/web setsid $W/dui-$v serve "$run" --port $V --server http://localhost:$P > $L-serve2.log 2>&1 < /dev/null & S=$!
  curl -s -o /dev/null --retry 60 --retry-connrefused --retry-delay 1 http://127.0.0.1:$V/
  node $W/ask.cjs $V 1440 920 $T/again-$v $lost > $L-again.log 2>&1; cp $T/again-$v/screens.json $L-again-screens.json; cp $T/again-$v/*.model.json $O/ 2>/dev/null
  echo "RESULT $A $v lost to the memory cap: $lost; drawn in the second try: $(ls $T/again-$v/*.model.json 2>/dev/null | wc -l) of $(echo $lost | wc -w)"
 fi
 timeout 300 python3 -I $W/refused.py $O http://localhost:$P > $L-refused.log 2>&1; tail -n 1 $L-refused.log
 # The pictures and fonts of the page: the live models name them as files beside the model.
 grab $O
 kill -- -$S -$D 2>/dev/null; fuser -k $P/tcp $V/tcp 2>/dev/null; sleep 3
 # An app without one picture says nothing: the job must not read as "equal".
 ls $O/*.model.json > /dev/null 2>&1 || { echo "RESULT $A NOT COMPARED: $v drew no screen"; tail -n 20 $L-dev.log; touch $W/bad; rm -rf $T; exit 1; }
 for m in $O/*.model.json; do [ -f "$m" ] || continue; n=$(basename $m .model.json); printf "$m\t$O/pic/$n-1440.png\t1440\t920\n"; [ -z "$MORE" ] && printf "$m\t$O/pic/$n-390.png\t390\t844\n"; done > $O/draw.txt
 for m in $O/narrow/*.model.json; do [ -f "$m" ] && printf "$m\t$O/pic/$(basename $m .model.json)-390.png\t390\t844\n"; done >> $O/draw.txt
 [ -s $O/draw.txt ] && PATH=$W/bin:$PATH $W/draw-$v $O/draw.txt > $L-draw.log 2>&1; echo "$A $v draw $?"
done
echo "RESULT $A files for pictures and fonts: named in the models $(cat $T/out-*/*.model.json | grep -o 'asset-[0-9a-f]\{64\}\.[a-z0-9]*' | sort -u | wc -l), there $(ls $T/out-new | grep -c '^asset-')"
python3 -I $W/cmp.py $T $OUT/$A | sed "s/^RESULT/RESULT $A/"
mkdir -p $OUT/some/$A; for p in $(ls $T/out-new/pic/*.png | head -4); do cp $p $OUT/some/$A/; done
rm -rf $T
APP_END
export W R OUT VS MORE
# Two apps beside each other: two of the heavy ones never wait for one lane.
set -- $APPS; i=0; : > $W/queue; for a in $APPS; do echo "$a $((5480+i))" >> $W/queue; i=$((i+1)); done
lane(){ while :; do l=$(flock $W/lock bash -c "head -n 1 $W/queue; sed -i 1d $W/queue"); [ -n "$l" ] || break; bash $W/app.sh $l 2>&1; done; }
lane & lane & wait; df -h / | tail -n 1; [ ! -e $W/bad ] || { echo "an app was not compared"; exit 1; }
