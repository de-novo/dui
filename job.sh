R=$PWD; W=$HOME/w2; mkdir -p $W $OUT/logs $OUT/kept; export npm_config_fund=false npm_config_audit=false ASTRO_TELEMETRY_DISABLED=1 BROWSER=none HUSKY=0; T0=$(date +%s); END=1798687620
SCREENS='route:/posts/astro-paper-v4 route:/posts/astro-paper-v5 route:/posts/astro-paper-v6 route:/posts/customizing-astropaper-theme-color-schemes route:/posts/dynamic-og-image-generation-in-astropaper-blog-posts route:/posts/examples/how-do-i-develop-my-portfolio-and-blog route:/posts/examples/how-do-i-develop-my-terminal-portfolio-website-with-react route:/posts/examples/tailwind-typography route:/posts/how-to-add-latex-equations-in-blog-posts route:/posts/how-to-configure-astropaper-theme route:/posts/how-to-integrate-giscus-comments route:/posts/how-to-update-dependencies route:/posts/predefined-color-schemes route:/posts/setting-dates-via-git-hooks route:/search route:/tags route:/tags/astro route:/tags/blog route:/tags/color-schemes route:/tags/configuration route:/tags/contextapi route:/tags/docs route:/tags/docs/2 route:/tags/faq route:/tags/headlesscms route:/tags/javascript route:/tags/nextjs route:/tags/reactjs route:/tags/release route:/tags/release/2 route:/tags/styled-components route:/tags/tailwindcss route:/tags/typescript route:/ route:/404 route:/about route:/archives route:/posts route:/posts/2 route:/posts/3 route:/posts/4 route:/posts/5 route:/posts/adding-new-posts-in-astropaper-theme route:/posts/astro-paper-2 route:/posts/astro-paper-v3'
OLD=082eb57005e89abc7ca978e0871e11f7b680883d
git cat-file -e $OLD^{commit} || git -c http.version=HTTP/1.1 fetch -q origin $OLD
b(){ cargo build --release --locked -p dui --bin dui > $OUT/logs/build-$1.log 2>&1 || { tail -30 $OUT/logs/build-$1.log; exit 1; }; cp target/release/dui $W/dui-$1; $W/dui-$1 --version; echo "built $1 $(($(date +%s)-T0))"; }
git rev-parse HEAD; b new; git checkout -q -f $OLD; git rev-parse HEAD; b old
cat > $W/ask.cjs <<'J'
const [port,w,h,out,...only]=process.argv.slice(2),fs=require('fs');const b='http://127.0.0.1:'+port,t0=Date.now();
const js=async(u,ms=45000)=>(await fetch(u,{signal:AbortSignal.timeout(ms)})).json();
const url=(key,screen,since)=>{const u=new URL(b+'/api/live');for(const [k,v] of Object.entries({run:key,screen,width:w,height:h,viewer:'m',...(since!==undefined&&{since})}))u.searchParams.set(k,v);return u};
(async()=>{const key=(await js(b+'/archive/runs.json'))[0].key;let list=only;
if(!list.length){const d=await js(url(key,'route:/'));list=(d.screens||[]).map(s=>s.screen)}
console.log('screens',list.length);const done={};
for(const screen of list){if(fs.existsSync(process.env.W+'/stop'))break;let since,last,t=Date.now();while(Date.now()-t<(+process.env.EACH||60000)){let d;try{d=await js(url(key,screen,since))}catch(e){last={condition:'no answer '+e};continue}
 since=d.revision;last=(d.screens||[]).find(s=>s.screen===screen)||last;if(last&&['current','failed','unbuilt','silent'].includes(last.condition))break}
 const f=screen.replace(/[^\w-]+/g,'_');if(last?.picture)fs.writeFileSync(`${out}/${f}.model.json`,Buffer.from(await (await fetch(b+'/api/live/model?number='+last.picture.number)).arrayBuffer()));
 if(last?.picture){const text=fs.readFileSync(`${out}/${f}.model.json`,'utf8');for(const name of new Set(text.match(/asset-[0-9a-f]{64}\.\w+/g)||[])){if(fs.existsSync(out+'/'+name))continue;
  for(let n=0;n<3;n++){try{const a=await fetch(b+'/archive/'+name,{signal:AbortSignal.timeout(30000)});if(a.ok){fs.writeFileSync(out+'/'+name,Buffer.from(await a.arrayBuffer()));break}}catch{}}}}
 done[screen]={file:f,...last};console.log(((Date.now()-t0)/1000).toFixed(0),screen,last?.condition,(last?.reason||'').slice(0,160));fs.writeFileSync(out+'/screens.json',JSON.stringify(done,null,1))}
process.exit()})().catch(e=>{console.log(String(e));process.exit(1)});
J
cat > $W/list.py <<'J'
# list.py: how many different lists of shared styles each screen has, per program, over all passes; keeps one model of each
import glob,json,os,hashlib,collections,shutil,re,sys
def norm(b):
    # Differ between two equal runs: run ids, the build, temporary folders, times of a download, and the hash of the page with these in it.
    for a,r in((rb'\b000\d{13}-[A-Za-z0-9_-]{6}',b'RUN'),(rb'0\.0\.1-dev\+[0-9a-f]+',b'BUILD'),(rb'/tmp/dui-\w{6}(/\.tmp\w{6})?',b'/tmp/T'),(rb'\?X-Amz-[^"]*',b''),(rb'\bfaq-[a-z0-9]{6}\b',b'faq-ID'),(rb'"fetchedAt":\s?"[^"]*"',b'"fetchedAt":""'),(rb'("path":\s?"browserless-dom\.json"[^{}]{0,80}"sha256":\s?")[0-9a-f]{64}',rb'\1')): b=re.sub(a,r,b)
    return b
W,OUT=sys.argv[1:]; seen=collections.defaultdict(lambda: collections.defaultdict(list))
for p in sorted(glob.glob(f'{W}/pass/*/*.model.json')):
    v=os.path.basename(os.path.dirname(p)).split('-')[0]; k=os.path.basename(p)[:-11]
    try: s=json.loads(norm(open(p,'rb').read()))['sharedStyles']
    except ValueError: continue
    h=hashlib.sha256(json.dumps(s,sort_keys=True).encode()).hexdigest()[:8]; seen[k][(len(s['declarations']),h)].append((v,p,s))
def name(d):
    f=d.get('from') or {}; l=f.get('location') or {}
    return f"{d.get('property')} | {str(f.get('text'))[:90]} | {str(l.get('file'))[-60:]}:{l.get('line')} | {json.dumps(d.get('value'),sort_keys=True)[:140]}"
total={v:sum(len([1 for w,_,_ in l if w==v]) for x in seen.values() for l in x.values()) for v in('old','new')}
print('screens read',total,'different screens',len(seen)); end=''
for k,x in sorted(seen.items()):
    if len(x)<2: continue
    c={h:collections.Counter(v for v,_,_ in l) for h,l in x.items()}; n={v:sum(y[v] for y in c.values()) for v in('old','new')}
    print('VARIES',k,'passes',n,{f'{a} styles, {h}':dict(y) for (a,h),y in c.items()})
    if sum(1 for y in c.values() if y['old'])>1: end=end or f'(a) the old program alone gives more than one list on {k}'
    elif n['old']>=max(2,n['new']) and any(y['new'] and not y['old'] for y in c.values()): end=end or f'(b) only the new program gives a second list on {k}, passes {n}'
    (h0,l0),*rest=sorted(x.items(),key=lambda i:-len(i[1]))
    for h1,l1 in rest:
        A,B=(collections.Counter(map(name,l[0][2]['declarations'])) for l in(l0,l1)); print(f'  {h0} against {h1}')
        for w,q in(('only in the first',A-B),('only in the second',B-A)):
            print('   ',w,sum(q.values())); [print('      ',t) for t in list(q)[:25]]
    for (a,h),l in x.items():
        for v in('old','new'):
            one=next((p for w,p,_ in l if w==v),None)
            if one: shutil.copy(one,f'{OUT}/kept/{k}.{a}.{h}.{v}.json')
if end: print('END',end); open(f'{W}/stop','w').write(end)
J
A=$W/app; if [ ! -d $A/dist ]; then rm -rf "${A:?}"; git init -q $A; (cd $A; git fetch -q --depth=1 https://github.com/satnaing/astro-paper.git 217c4e3362aa481951a6e1cc8ebde4a468f1074c; git checkout -q -f FETCH_HEAD; npx -y pnpm@11.28.11 install --frozen-lockfile --ignore-scripts; npx astro build) > $OUT/logs/install.log 2>&1; fi; echo "app $(($(date +%s)-T0))"
rm -rf "${W:?}"/pass "${W:?}"/stop; mkdir -p $W/pass $W/web; echo v > $W/web/index.html; : > $W/web/v.wasm
one(){ v=$1 l=$2 n=$3 P=$((5600+$2)) V=$((5700+$2)); O=$W/pass/$v-$l-$n; H=$W/home-$l; rm -rf "${H:?}"; mkdir -p $O $H; cd $W/app-$l; L=$OUT/logs/$v-$l-$n
 HOME=$H timeout 900 $W/dui-$v map . > $L-map.json 2> $L-map.err; run=$(python3 -I -c 'import json,sys;print(json.load(open(sys.argv[1]))["output"])' $L-map.json)
 HOME=$H setsid env -u CI node_modules/.bin/astro dev --port $P --host localhost > $L-dev.log 2>&1 < /dev/null & D=$!
 curl -s -o /dev/null --retry 120 --retry-connrefused --retry-delay 1 -m 180 http://localhost:$P/
 HOME=$H DUI_GPUI_WEB_DIR=$W/web setsid $W/dui-$v serve "$run" --port $V --server http://localhost:$P > $L-serve.log 2>&1 < /dev/null & S=$!
 curl -s -o /dev/null --retry 60 --retry-connrefused --retry-delay 1 http://127.0.0.1:$V/
 W=$W EACH=90000 node $W/ask.cjs $V 1440 920 $O $SCREENS > $L-ask.log 2>&1; echo "$v $l $n: $(tail -n 1 $L-ask.log), $(ls $O/*.model.json | wc -l) models, $(($(date +%s)-T0))"
 kill -- -$S -$D 2>/dev/null; wait $S $D 2>/dev/null; rm -f "${O:?}"/asset-*; }
lane(){ set +e; l=$1; rm -rf "${W:?}"/app-$l; cp -a $A $W/app-$l; n=0; [ $((l%2)) = 0 ] && o="old new" || o="new old"
 while [ $n -lt 20 ]; do n=$((n+1)); for v in $o; do [ ! -e $W/stop ] && one $v $l $n; done; [ ! -e $W/stop ] || break; done; }
LANES=$(( $(nproc)/2 )); [ $LANES -le 4 ] || LANES=4; echo "lanes $LANES"
for l in $(seq $LANES); do lane $l & done
set +e; while [ ! -e $W/stop ] && [ -n "$(jobs -rp)" ]; do sleep 15; [ $(date +%s) -lt $END ] || echo "the time is over" > $W/stop; python3 -I $W/list.py $W $OUT > $W/now.txt 2>&1; cmp -s $W/now.txt $OUT/list.txt || { cp $W/now.txt $OUT/list.txt; grep -E "VARIES|END|Error" $W/now.txt; }; done
wait; echo FINAL; python3 -I $W/list.py $W $OUT | tee $OUT/list.txt; cat $W/stop; ls $OUT/kept
