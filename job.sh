# Routes of public apps on both documents of the worker. What comes back is the list of differences.
export NEXT_TELEMETRY_DISABLED=1 ASTRO_TELEMETRY_DISABLED=1 NG_CLI_ANALYTICS=false npm_config_fund=false npm_config_audit=false COREPACK_ENABLE_STRICT=0 DUI_SKIP_CANVAS=1 npm_config_manage_package_manager_versions=false PNPM_CONFIG_MANAGE_PACKAGE_MANAGER_VERSIONS=false CARGO_PROFILE_DEV_DEBUG=0
APPS="preact-www react-admin-demo solid-codeimage hoppscotch angular-realworld"; R=$PWD; W=$HOME/apps; export B=$HOME/r; export O=$B/run; mkdir -p $W $B/dist $O/w $O/h $OUT/logs; echo "head $(git rev-parse HEAD)"; nproc
cat > $B/routes.tsv <<'T'
0153	react-admin-demo	/		index.html	file
0154	react-admin-demo	/stats		stats.html	file
0155	react-admin-demo	/segments		index.html	file
0156	hoppscotch	/		index.html	file
0157	preact-www	/404/		404/index.html	served
0158	preact-www	/about/project-goals/		about/project-goals/index.html	served
0159	preact-www	/about/we-are-using/		about/we-are-using/index.html	served
0160	preact-www	/blog/		blog/index.html	served
0161	preact-www	/blog/introducing-signals/		blog/introducing-signals/index.html	served
0162	preact-www	/blog/preact-11/		blog/preact-11/index.html	served
0163	preact-www	/blog/preact-x/		blog/preact-x/index.html	served
0164	preact-www	/blog/prerendering-preset-vite/		blog/prerendering-preset-vite/index.html	served
0165	preact-www	/blog/signal-boosting/		blog/signal-boosting/index.html	served
0166	preact-www	/blog/simplifying-islands-arch/		blog/simplifying-islands-arch/index.html	served
0167	preact-www	/blog/website-redesign-competition/		blog/website-redesign-competition/index.html	served
0168	preact-www	/blog/website-redesign-competition-winners/		blog/website-redesign-competition-winners/index.html	served
0169	preact-www	/branding/		branding/index.html	served
0170	preact-www	/guide/v10/api-reference/		guide/v10/api-reference/index.html	served
0171	preact-www	/guide/v10/components/		guide/v10/components/index.html	served
0172	preact-www	/guide/v10/context/		guide/v10/context/index.html	served
0173	preact-www	/guide/v10/debugging/		guide/v10/debugging/index.html	served
0174	preact-www	/guide/v10/differences-to-react/		guide/v10/differences-to-react/index.html	served
0175	preact-www	/guide/v10/forms/		guide/v10/forms/index.html	served
0176	preact-www	/guide/v10/getting-started/		guide/v10/getting-started/index.html	served
0177	preact-www	/guide/v10/hooks/		guide/v10/hooks/index.html	served
0178	preact-www	/guide/v10/no-build-workflows/		guide/v10/no-build-workflows/index.html	served
0179	preact-www	/guide/v10/options/		guide/v10/options/index.html	served
0180	preact-www	/guide/v10/preact-custom-element/		guide/v10/preact-custom-element/index.html	served
0181	preact-www	/guide/v10/preact-iso/		guide/v10/preact-iso/index.html	served
0182	preact-www	/guide/v10/preact-root-fragment/		guide/v10/preact-root-fragment/index.html	served
0183	preact-www	/guide/v10/preact-testing-library/		guide/v10/preact-testing-library/index.html	served
0184	preact-www	/guide/v10/refs/		guide/v10/refs/index.html	served
0185	preact-www	/guide/v10/server-side-rendering/		guide/v10/server-side-rendering/index.html	served
0186	preact-www	/guide/v10/signals/		guide/v10/signals/index.html	served
0187	preact-www	/guide/v10/typescript/		guide/v10/typescript/index.html	served
0188	preact-www	/guide/v10/unit-testing-with-enzyme/		guide/v10/unit-testing-with-enzyme/index.html	served
0189	preact-www	/guide/v10/upgrade-guide/		guide/v10/upgrade-guide/index.html	served
0190	preact-www	/guide/v10/web-components/		guide/v10/web-components/index.html	served
0191	preact-www	/guide/v10/whats-new/		guide/v10/whats-new/index.html	served
0192	preact-www	/guide/v11/api-reference/		guide/v11/api-reference/index.html	served
0193	preact-www	/guide/v11/components/		guide/v11/components/index.html	served
0194	preact-www	/guide/v11/context/		guide/v11/context/index.html	served
0195	preact-www	/guide/v11/debugging/		guide/v11/debugging/index.html	served
0196	preact-www	/guide/v11/differences-to-react/		guide/v11/differences-to-react/index.html	served
0197	preact-www	/guide/v11/forms/		guide/v11/forms/index.html	served
0198	preact-www	/guide/v11/getting-started/		guide/v11/getting-started/index.html	served
0199	preact-www	/guide/v11/hooks/		guide/v11/hooks/index.html	served
0200	preact-www	/guide/v11/no-build-workflows/		guide/v11/no-build-workflows/index.html	served
0201	preact-www	/guide/v11/options/		guide/v11/options/index.html	served
0202	preact-www	/guide/v11/preact-custom-element/		guide/v11/preact-custom-element/index.html	served
0203	preact-www	/guide/v11/preact-iso/		guide/v11/preact-iso/index.html	served
0204	preact-www	/guide/v11/preact-root-fragment/		guide/v11/preact-root-fragment/index.html	served
0205	preact-www	/guide/v11/preact-testing-library/		guide/v11/preact-testing-library/index.html	served
0206	preact-www	/guide/v11/refs/		guide/v11/refs/index.html	served
0207	preact-www	/guide/v11/server-side-rendering/		guide/v11/server-side-rendering/index.html	served
0208	preact-www	/guide/v11/signals/		guide/v11/signals/index.html	served
0209	preact-www	/guide/v11/typescript/		guide/v11/typescript/index.html	served
0210	preact-www	/guide/v11/upgrade-guide/		guide/v11/upgrade-guide/index.html	served
0211	preact-www	/guide/v11/web-components/		guide/v11/web-components/index.html	served
0212	preact-www	/guide/v8/api-reference/		guide/v8/api-reference/index.html	served
0213	preact-www	/guide/v8/differences-to-react/		guide/v8/differences-to-react/index.html	served
0214	preact-www	/guide/v8/extending-component/		guide/v8/extending-component/index.html	served
0215	preact-www	/guide/v8/external-dom-mutations/		guide/v8/external-dom-mutations/index.html	served
0216	preact-www	/guide/v8/forms/		guide/v8/forms/index.html	served
0217	preact-www	/guide/v8/getting-started/		guide/v8/getting-started/index.html	served
0218	preact-www	/guide/v8/linked-state/		guide/v8/linked-state/index.html	served
0219	preact-www	/guide/v8/progressive-web-apps/		guide/v8/progressive-web-apps/index.html	served
0220	preact-www	/guide/v8/switching-to-preact/		guide/v8/switching-to-preact/index.html	served
0221	preact-www	/guide/v8/types-of-components/		guide/v8/types-of-components/index.html	served
0222	preact-www	/guide/v8/unit-testing-with-enzyme/		guide/v8/unit-testing-with-enzyme/index.html	served
0223	preact-www	/		index.html	served
0224	preact-www	/repl/		repl/index.html	served
0225	preact-www	/translation-score-table/		translation-score-table/index.html	served
0226	preact-www	/tutorial/01-vdom/		tutorial/01-vdom/index.html	served
0227	preact-www	/tutorial/02-events/		tutorial/02-events/index.html	served
0228	preact-www	/tutorial/03-components/		tutorial/03-components/index.html	served
0229	preact-www	/tutorial/04-state/		tutorial/04-state/index.html	served
0230	preact-www	/tutorial/05-refs/		tutorial/05-refs/index.html	served
0231	preact-www	/tutorial/06-context/		tutorial/06-context/index.html	served
0232	preact-www	/tutorial/07-side-effects/		tutorial/07-side-effects/index.html	served
0233	preact-www	/tutorial/08-keys/		tutorial/08-keys/index.html	served
0234	preact-www	/tutorial/09-error-handling/		tutorial/09-error-handling/index.html	served
0235	preact-www	/tutorial/10-links/		tutorial/10-links/index.html	served
0236	preact-www	/tutorial/		tutorial/index.html	served
0238	react-admin-demo	/#/login		index.html	file
0395	solid-codeimage	/assets/blank		assets/blank.html	file
0396	solid-codeimage	/		index.html	file
0397	solid-codeimage	/404		index.html	file
0402	angular-realworld	/		index.html	file
0403	angular-realworld	/login		index.html	file
0404	angular-realworld	/register		index.html	file
0405	angular-realworld	/editor		index.html	file
0406	angular-realworld	/settings		index.html	file
T
cat > $B/srv.mjs <<'T'
// srv.mjs DIR PORT: a built static site at clean addresses
import http from 'node:http';import fs from 'node:fs';import path from 'node:path';
const [,,dir,port]=process.argv,T={'.html':'text/html; charset=utf-8','.js':'text/javascript','.css':'text/css','.svg':'image/svg+xml','.png':'image/png','.woff2':'font/woff2','.json':'application/json','.txt':'text/x-component'};
http.createServer((q,s)=>{const p=path.normalize(decodeURIComponent(new URL(q.url,'http://x').pathname));for(const f of [p,p+'.html',path.join(p,'index.html')]){const a=path.join(dir,f);if(fs.existsSync(a)&&fs.statSync(a).isFile()){s.writeHead(200,{'content-type':T[path.extname(a)]??'application/octet-stream'});let b=fs.readFileSync(a);if(process.env.INJ&&f.endsWith('.html')){const t=b.toString(),i=t.match(/<head[^>]*>/);b=t.slice(0,i.index+i[0].length)+fs.readFileSync(process.env.INJ,'utf8')+t.slice(i.index+i[0].length)}return s.end(b)}}s.writeHead(404);s.end()}).listen(+port,'127.0.0.1');
T
cat > $B/sum.py <<'T'
import json,os,sys,re,collections
B=sys.argv[1]+'/'; O=B+'run/'; SKIP={'html','metrics','memory','artifactReads'}
def sty(v): return {z.split(':',1)[0].strip():z.split(':',1)[1].strip() for z in str(v).split(';') if ':' in z}
def d(p,x,y,o):
    if x==y: return
    if isinstance(x,dict) and isinstance(y,dict):
        for k in sorted({*x,*y}):
            if p or k not in SKIP: d(p+'/'+k,x.get(k),y.get(k),o)
    elif isinstance(x,list) and isinstance(y,list):
        for i in range(max(len(x),len(y))): d(f'{p}/{i}',x[i] if i<len(x) else None,y[i] if i<len(y) else None,o)
    else: o.append((p,x,y))
def norm(t): return re.sub(r'/h/(\d{4})\.(?:jsdom|rust)(?:\.old)?',r'/h/\1',re.sub(r'\.(jsdom|rust)(\.old)?\.json','.json',re.sub(r'served/[0-9a-f]{16}-','served/',t)))
C=collections.Counter(); K=collections.defaultdict(list); out=[]; full=open(sys.argv[2]+'/diffs.jsonl','w')
for l in open(B+'routes.tsv'):
    i,a,r,*_=l.rstrip('\n').split('\t'); D=[]; stop=None
    for v in sys.argv[3:5]:
        f=O+f'{i}.{v}.json'
        if not os.path.exists(f):
            t=open(O+f'{i}.{v}.log').read() if os.path.exists(O+f'{i}.{v}.log') else 'pending'; m=re.search(r'^.*Error.*$',t,re.M); stop=stop or v+' '+(m[0] if m else t[-120:]).strip()[:200]; continue
        x=json.loads(norm(open(f).read())); D.append(x)
        for e in(x.get('failure'),x.get('moduleError')):
            if e: stop=stop or v+' '+(str(e.get('reason') or e.get('message') or e) if isinstance(e,dict) else str(e))[:200]
    if stop: C['stop']+=1; out.append((a,r,'stop',stop,'')); continue
    nodes=json.dumps(D[0].get('tree')).count('"children"')
    o=[]; d('',D[0],D[1],o)
    if not o and json.dumps(D[0].get('tree'))!=json.dumps(D[1].get('tree')): C['other order']+=1; out.append((a,r,'other order','',nodes)); print('ORDER',a,r); continue
    if not o: C['equal']+=1; out.append((a,r,'equal','',nodes)); continue
    C['different']+=1; s=set()
    for p,x,y in o:
        q=re.sub(r'/\d+','/#',re.sub(r'(/children/\d+)+','/..',p))
        if p.endswith('/style'):
            A,Z=sty(x),sty(y)
            for k in {*A,*Z}:
                if A.get(k)!=Z.get(k): s.add('style.'+k); K['style.'+k].append((a,r,str(A.get(k))[:70],str(Z.get(k))[:70]))
        else: s.add(q); K[q].append((a,r,str(x)[:70],str(y)[:70]))
    for p,x,y in o[:300]: full.write(json.dumps((a,r,p,str(x)[:400],str(y)[:400]))+'\n')
    out.append((a,r,'diff',' '.join(sorted(s)),nodes))
print(dict(C)); json.dump(out,open(sys.argv[2]+'/out.json','w'))
for o in out:
    if o[2]=='stop': print('STOP',*o)
for k,v in sorted(K.items(),key=lambda t:-len({x[:2] for x in t[1]})): print(len({x[:2] for x in v}),k,v[0])
T
set +e
has(){ case " $APPS " in *" $1 "*) true;; *) false;; esac; }
get(){ [ -d $W/$1/.git ] || git init -q $W/$1; cd $W/$1; git fetch -q --depth=1 $2 $3 && git checkout -q -f FETCH_HEAD; }
pn(){ npx -y pnpm@$1 "${@:2}"; }; export -f pn
app(){ (set -e; get $1 $2 $3; cd ${6:-.}; bash -ec "$4"; export PATH=$PWD/node_modules/.bin:$PATH; bash -ec "$5"); }
P10="pn 10.33.2 install --frozen-lockfile"
static(){ [ -d "$2" ] && mkdir -p $B/dist/$1 && cp -a "$2/." $B/dist/$1/; }
next(){ mkdir -p $B/dist/$1/_next; cp -a $W/$1/.next/static $B/dist/$1/_next/; cp -a $W/$1/public/. $B/dist/$1/; cd $W/$1/.next/server/app && find . -name "*.html" -exec cp --parents -t $B/dist/$1 {} +; }
show(){ cd $R; set -- $1 $(node -p "const p=require('./scripts/showcase-projects.json').projects.find(p=>p.key==='$1');[p.subdir,p.staticSubdir].join(' ')")
  timeout 1500 target/debug/examples/showcase prepare --root $W --build $1; echo "pin $(git -C $W/$1 rev-parse HEAD)"; static $1 $W/$1/$2/$3; }
one(){ case $1 in
large-router) mkdir -p $W/$1; cd $R; git fetch -q --depth=1 https://github.com/de-novo/dui.git 65c296fca7e6a24a6f6b7e808dfb46299a43bc7f; git archive FETCH_HEAD fixtures/large-router | tar x -C $W/$1 --strip-components=2; cd $W/$1; npm ci; node_modules/.bin/vite build; static $1 $W/$1/dist;;
shadcn-admin) app $1 https://github.com/satnaing/shadcn-admin.git e16c87f213a5ba5e45964e9b67c792105ec74d26 "$P10" "vite build"; static $1 $W/$1/dist;;
shadcn-vue-admin) app $1 https://github.com/Whbbit1999/shadcn-vue-admin.git 8979c8e0b454b72071dde2d5d304e917ac142234 "pn 11.28.11 install --frozen-lockfile" "vite build"; static $1 $W/$1/dist;;
astrowind) app $1 https://github.com/onwidget/astrowind.git 14e1a691f80548dcc36370847b1a02c0d0b12821 "npm ci" "astro build"; static $1 $W/$1/dist;;
astro-paper) app $1 https://github.com/satnaing/astro-paper.git 217c4e3362aa481951a6e1cc8ebde4a468f1074c "$P10" "astro build && pagefind --site dist"; static $1 $W/$1/dist;;
next-shadcn-admin) app $1 https://github.com/arhamkhnz/next-shadcn-admin-dashboard.git 9a84df667f3b8f9e9bc5d150555f2fc83d8a5637 "npm ci" "next build"; next $1;;
shadcn-store) app $1 https://github.com/shadcnstore/shadcn-dashboard-landing-template.git 148234476980e909d85cd857f4e25ad3407c01bc "$P10" "next build"; next $1;;
memos) app $1 https://github.com/usememos/memos.git 953676f08144512d293696ce1828a09d568a6a61 "pn 11.0.1 install --frozen-lockfile" "vite build" web; static $1 $W/$1/web/dist;;
frigate) app $1 https://github.com/blakeblackshear/frigate.git 9e4d0a6ba192bceeb86e49c33c7bd16833b1eb0b "npm ci" "vite build --base=/" web; static $1 $W/$1/web/dist;;
angular-realworld) app $1 https://github.com/realworld-apps/angular-realworld-example-app.git a7a19c511b0b25aab1d929a4c0fe6ba55aaeff5c "git submodule update --init --depth 1; npx -y bun@1.3.5 install --frozen-lockfile --ignore-scripts" "ng build"; static $1 $W/$1/dist/angular-conduit/browser;;
angular-coreui) (export npm_config_ignore_scripts=true; show $1);;
solid-codeimage) (npm install --prefix $W/pn12 pnpm@12.18.0; export PATH=$W/pn12/node_modules/.bin:$PATH; show $1);;
sveltekit-admin) show $1; cd $W/$1; node node_modules/vite/bin/vite.js preview --host 127.0.0.1 --port 5939 --strictPort & V=$!
  curl -s -o /dev/null --retry 30 --retry-connrefused --retry-delay 1 http://127.0.0.1:5939/
  awk -F'\t' '$2=="sveltekit-admin"{print $3"\t"$5}' $B/routes.tsv | while IFS=$'\t' read -r p f; do mkdir -p "$(dirname "$B/dist/$1/client/$f")"; curl -s -o "$B/dist/$1/client/$f" -w "$p %{http_code}\n" "http://127.0.0.1:5939$p"; done; kill $V;;
excalidraw) (unset npm_config_manage_package_manager_versions PNPM_CONFIG_MANAGE_PACKAGE_MANAGER_VERSIONS; show $1);;
*) show $1;; esac; }
cd $R; for v in jsdom rust; do DUI_RUST_DOM=$([ $v = rust ] && echo 1 || echo 0) cargo build --locked -p dui-render-browserless; cp "$(ls -t target/debug/build/dui-render-browserless/*/out/browserless-worker.js | head -1)" $O/w/$v.mjs; sleep 1; done > $OUT/logs/cargo.log 2>&1; tail -2 $OUT/logs/cargo.log
git fetch -q --depth=1 https://github.com/de-novo/dui.git 44e46d505cefb76c6c8a6b761ace6cb4a0fdcd42; git worktree add -q --detach $HOME/base FETCH_HEAD; ln -s $R/node_modules $HOME/base/node_modules; echo "base $(git -C $HOME/base rev-parse HEAD)"
cd $HOME/base; for v in jsdom rust; do DUI_RUST_DOM=$([ $v = rust ] && echo 1 || echo 0) cargo build --locked -p dui-render-browserless --target-dir $HOME/base-target; cp "$(ls -t $HOME/base-target/debug/build/dui-render-browserless/*/out/browserless-worker.js | head -1)" $O/w/$v.old.mjs; sleep 1; done > $OUT/logs/base.log 2>&1; cd $R; ls -l $O/w; for v in jsdom rust; do cmp -s $O/w/$v.mjs $O/w/$v.old.mjs && echo "$v did not change"; done
cmp -s $O/w/jsdom.mjs $O/w/rust.mjs && { echo "both workers are the same"; exit 1; }
case "$APPS" in *takeka*|*preact*|*sveltekit*|*react-admin-demo*) npm install --prefix $W/tools pnpm@10.33.2 > $OUT/logs/pnpm.log 2>&1; export PATH=$W/tools/node_modules/.bin:$PATH; cargo build --locked -p dui-check --example showcase > $OUT/logs/show.log 2>&1; tail -1 $OUT/logs/show.log;; esac
for a in $APPS; do (one $a) > $OUT/logs/$a.log 2>&1; echo "$a built, $(find $B/dist/$a -name '*.html' 2>/dev/null | wc -l) pages $(date +%T)"; done
tail -5 $OUT/logs/angular-realworld.log 2>/dev/null
echo > $O/w/xhr-sync-worker.js; echo '{"environment":{}}' > $O/w/s.json; port=6100; : > $O/ports; bad=0
while IFS='|' read -r i a p sub f m; do [ -s "$B/dist/$a$sub/$f" ] || { echo "MISSING $i $a $p $f"; bad=1; }; done < <(tr '\t' '|' < $B/routes.tsv)
while read -r a sub; do node $B/srv.mjs "$B/dist/$a$sub" $port > /dev/null 2>&1 & echo "$a $port" >> $O/ports; port=$((port+1)); done < <(awk -F'\t' '$6=="served"{print $2" "$4}' $B/routes.tsv | sort -u)
sleep 2
page(){ IFS='|' read -r id name path sub file mode <<< "$1"; root=$B/dist/$name$sub
 if [ $mode = served ]; then p=$(grep "^$name " $O/ports | awk '{print $2}'); b="http://127.0.0.1:$p$path"; opts="--served --served-address 127.0.0.1"; else b="https://app.test$path"; opts=--document-scripts; fi
 for v in jsdom rust jsdom.old rust.old; do r=$root f=$file; if [ $mode = served ]; then r=$O/h/$id.$v; f=index.html; mkdir -p $r; cat "$root/$file" > $r/index.html; fi
  timeout 240 node --experimental-vm-modules --battery-saver-mode --disable-warning=ExperimentalWarning $O/w/$v.mjs --html "$r/$f" --root "$r" --out $O/$id.$v.json --base-url "$b" --width 1440 --height 920 --state-json $O/w/s.json $opts --heap-cap-bytes 1000000000 > $O/$id.$v.log 2>&1; echo "exit $?" >> $O/$id.$v.log; done; }
export -f page; tr '\t' '|' < $B/routes.tsv | tr '\n' '\0' | xargs -0 -P 4 -I{} bash -c 'page "$1"' _ {}
cd $R; python3 -I $B/sum.py $B $OUT jsdom rust; for v in jsdom rust; do mkdir -p $OUT/$v; echo "== $v before and after"; python3 -I $B/sum.py $B $OUT/$v $v.old $v; done; grep -l '"stop"\|"other order"' $OUT/out.json $OUT/*/out.json && bad=1; date +%T; exit $bad
