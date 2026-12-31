# Real apps with the program before and after a change: every screen live with the program before and after, its model and its pictures
# at 1440x920 and 390x844. The program before runs twice, to see what differs between two equal runs.
R=$PWD; W=$HOME/w; mkdir -p $W $OUT/logs; export npm_config_fund=false npm_config_audit=false NEXT_TELEMETRY_DISABLED=1 ASTRO_TELEMETRY_DISABLED=1 NG_CLI_ANALYTICS=false BROWSER=none HUSKY=0
APPS="memos-two memos next-shadcn-admin shadcn-store shadcn-admin shadcn-vue-admin angular-realworld astrowind astro-paper frigate large-router"
sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers libegl1 libgl1-mesa-dri fonts-liberation psmisc > $OUT/logs/apt.log 2>&1
b(){ cargo build --release --locked -p dui --bin dui && cargo build --release --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target --bin draw-models && cp target/release/dui $W/dui-$1 && cp adapters/render-gpui/target/release/draw-models $W/draw-$1; }
checks=0; ( set +e; code=0; echo "== 3. what a draft does not run"; cd "$R"
cargo test --locked -p dui --test browserless_expand_cli >"$OUT/expand.txt" 2>&1 || code=1; grep -E "^test result|FAILED|panicked" "$OUT/expand.txt" | head -40
cargo clippy --locked --workspace -- -D warnings -D clippy::unwrap_used >"$OUT/clippy.txt" 2>&1 && cargo clippy --locked --workspace --all-targets -- -D warnings >>"$OUT/clippy.txt" 2>&1 && echo "clippy workspace clean" || { code=1; grep -A6 "^error" "$OUT/clippy.txt" | head -40; }
for m in adapters/render-gpui apps/desktop; do cargo clippy --locked --manifest-path $m/Cargo.toml --all-targets -- -D warnings >"$OUT/clippy-$(basename $m).txt" 2>&1 && echo "clippy $m clean" || { code=1; grep -A6 "^error" "$OUT/clippy-$(basename $m).txt" | head -40; }; done
exit $code ) || checks=1; echo "RESULT checks: $checks"; rm -rf "$R/target/debug" "$R/adapters/render-gpui/target/debug" "$R/apps/desktop/target"; cd "$R"; df -h / | tail -n 1
cp -R fixtures/large-router $W/large-router-src
# First: is the commit of the program before here?
git cat-file -e 270278cbf60d5d8859800d58ea8e80aa0271ca4e^{commit} || git fetch -q origin 270278cbf60d5d8859800d58ea8e80aa0271ca4e || { echo "the commit before is missing"; exit 1; }
git rev-parse HEAD; b new > $OUT/logs/build-new.log 2>&1 || { tail -n 30 $OUT/logs/build-new.log; exit 1; }
git checkout -q -f 270278cbf60d5d8859800d58ea8e80aa0271ca4e; git rev-parse HEAD; b old > $OUT/logs/build-old.log 2>&1 || { tail -n 30 $OUT/logs/build-old.log; exit 1; }
cp $W/dui-old $W/dui-old2; cp $W/draw-old $W/draw-old2
VS="old new old2" MORE=1
cat > $W/more.sh <<'J'
HOME=$H node $W/ask.cjs $V 390 844 $O/narrow $([ $A = memos-two ] && echo route:/explore) > $L-narrow.log 2>&1; tail -n 1 $L-narrow.log; cp $O/narrow/screens.json $L-narrow-screens.json
J
cat > $W/ask.cjs <<'J'
const [port,w,h,out,...only]=process.argv.slice(2),fs=require('fs');const b='http://127.0.0.1:'+port,t0=Date.now();
const js=async(u,ms=45000)=>(await fetch(u,{signal:AbortSignal.timeout(ms)})).json();
const url=(key,screen,since)=>{const u=new URL(b+'/api/live');for(const [k,v] of Object.entries({run:key,screen,width:w,height:h,viewer:'m',...(since!==undefined&&{since})}))u.searchParams.set(k,v);return u};
(async()=>{const key=(await js(b+'/archive/runs.json'))[0].key;let list=only;
if(!list.length){const d=await js(url(key,'route:/'));list=(d.screens||[]).map(s=>s.screen)}
console.log('screens',list.length);const done={};
for(const screen of list){let since,last,t=Date.now();while(Date.now()-t<(+process.env.EACH||60000)){let d;try{d=await js(url(key,screen,since))}catch(e){last={condition:'no answer '+e};continue}
 since=d.revision;last=(d.screens||[]).find(s=>s.screen===screen)||last;if(last&&['current','incomplete','failed','unbuilt','silent'].includes(last.condition))break}
 const f=screen.replace(/[^\w-]+/g,'_');if(last?.picture)fs.writeFileSync(`${out}/${f}.model.json`,Buffer.from(await (await fetch(b+'/api/live/model?number='+last.picture.number)).arrayBuffer()));
 if(last?.picture){const text=fs.readFileSync(`${out}/${f}.model.json`,'utf8');for(const name of new Set(text.match(/asset-[0-9a-f]{64}\.\w+/g)||[])){if(fs.existsSync(out+'/'+name))continue;
  for(let n=0;n<3;n++){try{const a=await fetch(b+'/archive/'+name,{signal:AbortSignal.timeout(30000)});if(a.ok){fs.writeFileSync(out+'/'+name,Buffer.from(await a.arrayBuffer()));break}}catch{}}}}
 done[screen]={file:f,...last};console.log(((Date.now()-t0)/1000).toFixed(0),screen,last?.condition,(last?.reason||'').slice(0,160));fs.writeFileSync(out+'/screens.json',JSON.stringify(done,null,1))}
process.exit()})().catch(e=>{console.log(String(e));process.exit(1)});
J
echo PHNjcmlwdD5pZihsb2NhdGlvbi5wYXRobmFtZSE9PSIvZXhwbG9yZSIpaGlzdG9yeS5yZXBsYWNlU3RhdGUobnVsbCwiIiwiL2V4cGxvcmUiKTt7Y29uc3QgUj17IkF1dGhTZXJ2aWNlL1JlZnJlc2hUb2tlbiI6ICJDZ3RoWVdFdVltSmlMbU5qWXhJR0NJQ3UxN3NHIiwgIkF1dGhTZXJ2aWNlL0dldEN1cnJlbnRVc2VyIjogIkNpd0tDblZ6WlhKekwyMXBibUVTQkcxcGJtRWFCRTFwYm1GQUFrZ0JVZ1lJZ0wzM3R3WmFCZ2lBdmZlM0JnPT0iLCAiSW5zdGFuY2VTZXJ2aWNlL0dldEluc3RhbmNlUHJvZmlsZSI6ICJDZ1l3TGpNd0xqQWlBRG9zQ2dwMWMyVnljeTl0YVc1aEVnUnRhVzVoR2dSTmFXNWhRQUpJQVZJR0NJQzk5N2NHV2dZSWdMMzN0d1k9IiwgIkluc3RhbmNlU2VydmljZS9CYXRjaEdldEluc3RhbmNlU2V0dGluZ3MiOiAiQ2gwS0dXbHVjM1JoYm1ObEwzTmxkSFJwYm1kekwwZEZUa1ZTUVV3U0FBPT0iLCAiSW5zdGFuY2VTZXJ2aWNlL0dldEluc3RhbmNlU2V0dGluZyI6ICJDaGxwYm5OMFlXNWpaUzl6WlhSMGFXNW5jeTlIUlU1RlVrRk1FZ0E9IiwgIk1lbW9TZXJ2aWNlL0xpc3RNZW1vcyI6ICJDbkFLQ0cxbGJXOXpMMjB4RWdwMWMyVnljeTl0YVc1aEloOVhZWFJsY2lCMGFHVWdjR3hoYm5SeklHOXVJSFJvWlNCaVlXeGpiMjU1TUFNNEFYSUFlaDlYWVhSbGNpQjBhR1VnY0d4aGJuUnpJRzl1SUhSb1pTQmlZV3hqYjI1NWdnRUdDT0RTMGJzR2lnRUdDT0RTMGJzR0NtZ0tDRzFsYlc5ekwyMHlFZ3AxYzJWeWN5OXRhVzVoSWh0Q2IyOXJJSFJvWlNCMGNtRnBiaUIwYnlBcUtrSjFjMkZ1S2lvd0F6Z0JjZ0I2RzBKdmIyc2dkR2hsSUhSeVlXbHVJSFJ2SUNvcVFuVnpZVzRxS29JQkJnaUFvc0s3Qm9vQkJnaUFvc0s3Qmc9PSIsICJVc2VyU2VydmljZS9CYXRjaEdldFVzZXJzIjogIkNpd0tDblZ6WlhKekwyMXBibUVTQkcxcGJtRWFCRTFwYm1GQUFrZ0JVZ1lJZ0wzM3R3WmFCZ2lBdmZlM0JnPT0iLCAiVXNlclNlcnZpY2UvR2V0VXNlciI6ICJDZ3AxYzJWeWN5OXRhVzVoRWdSdGFXNWhHZ1JOYVc1aFFBSklBVklHQ0lDOTk3Y0dXZ1lJZ0wzM3R3WT0ifTt3aW5kb3cuX19hc2tlZD1bXTt3aW5kb3cuZmV0Y2g9YXN5bmMoaSxvKT0+e2NvbnN0IHU9U3RyaW5nKGkmJmkudXJsfHxpKSxrPXUuc3BsaXQoIm1lbW9zLmFwaS4iKVsxXXx8dTtfX2Fza2VkLnB1c2goayk7CmlmKGsgaW4gUilyZXR1cm4gbmV3IFJlc3BvbnNlKFVpbnQ4QXJyYXkuZnJvbShhdG9iKFJba10pLGM9PmMuY2hhckNvZGVBdCgwKSkse3N0YXR1czoyMDAsaGVhZGVyczp7ImNvbnRlbnQtdHlwZSI6ImFwcGxpY2F0aW9uL3Byb3RvIn19KTsKcmV0dXJuIG5ldyBSZXNwb25zZShuZXcgVWludDhBcnJheSgwKSx7c3RhdHVzOjIwMCxoZWFkZXJzOnsiY29udGVudC10eXBlIjoiYXBwbGljYXRpb24vcHJvdG8ifX0pfTsKZG9jdW1lbnQuYWRkRXZlbnRMaXN0ZW5lcigiRE9NQ29udGVudExvYWRlZCIsKCk9PnNldFRpbWVvdXQoKCk9PmRvY3VtZW50LmRvY3VtZW50RWxlbWVudC5zZXRBdHRyaWJ1dGUoImRhdGEtYXNrZWQiLF9fYXNrZWQuam9pbigiICIpKSwzMDAwKSl9PC9zY3JpcHQ+ | base64 -d > $W/script.html
cat > $W/shadow.py <<'J'
import glob,json,sys,collections,re
T,A=sys.argv[1:]
def walk(v,c):
    if isinstance(v,dict):
        if isinstance(v.get('shadowRoot'),dict): c[v.get('tag','?')+' '+v['shadowRoot'].get('projection','?')]+=1
        for x in v.values(): walk(x,c)
    elif isinstance(v,list):
        for x in v: walk(x,c)
for v,size in[(v,z) for v in('old','new') for z in('','narrow/')]:
    c=collections.Counter(); files=glob.glob(f'{T}/out-{v}/{size}*.model.json')
    for f in files: walk(json.load(open(f)),c)
    said=json.load(open(f'{T}/out-{v}/{size}screens.json')); k=collections.Counter(x.get('condition') for x in said.values())
    print(f'RESULT {A} {v} {'390' if size else '1440'}: {len(files)} models, shadow roots {sum(c.values())} {dict(c)}, conditions {dict(k)}')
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
    name,size=picture[:-4].rsplit('-',1); folder=f'{W}/out-{v}/'+('narrow/' if size=='390' else ''); lost=set()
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
for what,sub,end,f in(('models at 1440','','.model.json',norm),('models at 390','narrow/','.model.json',norm),('pictures','pic/','.png',lambda b:b)):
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
            if os.path.exists(p): os.makedirs(f'{OUT}/diff/{v}/{sub}',exist_ok=True); shutil.copy(p,f'{OUT}/diff/{v}/{sub}{k}')
J
cat > $W/app.sh <<'APP_END'
# app.sh APP PORT: installs one app, runs each program of $VS live on it, draws what it shows, removes the app.
A=$1 P=$2 V=$((P+500)); T=$W/$A; O0=$OUT/logs/$A; mkdir -p $T/web $O0; sub=.; echo v > $T/web/index.html; : > $T/web/v.wasm; export EACH=90000
get(){ git init -q $T/app; cd $T/app; git fetch -q --depth=1 $1 $2; git checkout -q -f FETCH_HEAD; }
pn(){ npx -y pnpm@11.28.11 install --frozen-lockfile --ignore-scripts; }
prepare(){ set -e; case $A in
 next-shadcn-admin) get https://github.com/arhamkhnz/next-shadcn-admin-dashboard.git 9a84df667f3b8f9e9bc5d150555f2fc83d8a5637; npm ci --ignore-scripts; npm run build;;
 shadcn-store) get https://github.com/shadcnstore/shadcn-dashboard-landing-template.git 148234476980e909d85cd857f4e25ad3407c01bc; pn; npx next build;;
 shadcn-admin) get https://github.com/satnaing/shadcn-admin.git e16c87f213a5ba5e45964e9b67c792105ec74d26; pn;;
 shadcn-vue-admin) get https://github.com/Whbbit1999/shadcn-vue-admin.git 8979c8e0b454b72071dde2d5d304e917ac142234; pn;;
 angular-realworld) get https://github.com/realworld-apps/angular-realworld-example-app.git a7a19c511b0b25aab1d929a4c0fe6ba55aaeff5c; git -c submodule.fetchJobs=2 submodule update -q --init --depth 1 realworld; npx -y bun@1.3 install --frozen-lockfile --ignore-scripts;;
 astrowind) get https://github.com/onwidget/astrowind.git 14e1a691f80548dcc36370847b1a02c0d0b12821; npm ci --ignore-scripts; npx astro build;;
 astro-paper) get https://github.com/satnaing/astro-paper.git 217c4e3362aa481951a6e1cc8ebde4a468f1074c; pn; npx astro build;;
 memos) get https://github.com/usememos/memos.git 953676f08144512d293696ce1828a09d568a6a61; cd web; pn;;
 memos-two) get https://github.com/usememos/memos.git 953676f08144512d293696ce1828a09d568a6a61; cd web; pn; python3 -I -c "import sys;s=open('index.html').read();open('index.html','w').write(s.replace('<head>','<head>'+open(sys.argv[1]).read(),1))" $W/script.html;;
 frigate) get https://github.com/blakeblackshear/frigate.git 9e4d0a6ba192bceeb86e49c33c7bd16833b1eb0b; cd web; npm ci --ignore-scripts;;
 large-router) cp -R $W/large-router-src $T/app; cd $T/app; npm ci --ignore-scripts;;
esac; }
(prepare) > $O0/install.log 2>&1; [ $? = 0 ] || { echo "RESULT $A NOT COMPARED: not installed"; touch $W/bad; tail -n 20 $O0/install.log; exit 1; }
case $A in memos|memos-two|frigate) sub=web;; esac; cd $T/app/$sub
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
 node $W/ask.cjs $V 1440 920 $O $([ $A = memos-two ] && echo route:/explore) > $L-ask.log 2>&1; tail -n 1 $L-ask.log; cp $O/screens.json $L-screens.json
 [ -n "$MORE" ] && . $W/more.sh
 timeout 300 python3 -I $W/refused.py $O http://localhost:$P > $L-refused.log 2>&1; tail -n 1 $L-refused.log
 kill -- -$S -$D 2>/dev/null; fuser -k $P/tcp $V/tcp 2>/dev/null; sleep 3
 # An app without one picture says nothing: the job must not read as "equal".
 ls $O/*.model.json > /dev/null 2>&1 || { echo "RESULT $A NOT COMPARED: $v drew no screen"; tail -n 20 $L-dev.log; touch $W/bad; rm -rf $T; exit 1; }
 for m in $O/*.model.json; do [ -f "$m" ] || continue; n=$(basename $m .model.json); printf "$m\t$O/pic/$n-1440.png\t1440\t920\n"; [ -z "$MORE" ] && printf "$m\t$O/pic/$n-390.png\t390\t844\n"; done > $O/draw.txt
 for m in $O/narrow/*.model.json; do [ -f "$m" ] && printf "$m\t$O/pic/$(basename $m .model.json)-390.png\t390\t844\n"; done >> $O/draw.txt
 [ -s $O/draw.txt ] && PATH=$W/bin:$PATH $W/draw-$v $O/draw.txt > $L-draw.log 2>&1; echo "$A $v draw $?"
done
python3 -I $W/shadow.py $T $A; python3 -I $W/cmp.py $T $OUT/$A | sed "s/^RESULT/RESULT $A/"
mkdir -p $OUT/some/$A; for p in $(ls $T/out-new/pic/*.png | head -4); do cp $p $OUT/some/$A/; done
rm -rf $T
APP_END
export W R OUT VS MORE
# Two apps beside each other: two of the heavy ones never wait for one lane.
set -- $APPS; i=0; : > $W/queue; for a in $APPS; do echo "$a $((5480+i))" >> $W/queue; i=$((i+1)); done
lane(){ while :; do l=$(flock $W/lock bash -c "head -n 1 $W/queue; sed -i 1d $W/queue"); [ -n "$l" ] || break; bash $W/app.sh $l 2>&1; done; }
lane & lane & wait; df -h / | tail -n 1; [ $checks = 0 ] || echo "a check failed"; [ ! -e $W/bad ] || { echo "an app was not compared"; exit 1; }
exit $checks
