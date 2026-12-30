# Routes of public apps on both documents of the worker. What comes back is the list of differences.
export NEXT_TELEMETRY_DISABLED=1 ASTRO_TELEMETRY_DISABLED=1 NG_CLI_ANALYTICS=false npm_config_fund=false npm_config_audit=false COREPACK_ENABLE_STRICT=0 DUI_SKIP_CANVAS=1 npm_config_manage_package_manager_versions=false PNPM_CONFIG_MANAGE_PACKAGE_MANAGER_VERSIONS=false CARGO_PROFILE_DEV_DEBUG=0
APPS="shadcn-admin large-router shadcn-vue-admin next-shadcn-admin memos"; R=$PWD; W=$HOME/apps; export B=$HOME/r; export O=$B/run; mkdir -p $W $B/dist $O/w $O/h $OUT/logs; echo "head $(git rev-parse HEAD)"; nproc
cat > $B/routes.tsv <<'T'
0086	next-shadcn-admin	/_global-error		_global-error.html	served
0087	next-shadcn-admin	/_not-found		_not-found.html	served
0088	next-shadcn-admin	/auth/v1/login		auth/v1/login.html	served
0089	next-shadcn-admin	/auth/v1/register		auth/v1/register.html	served
0090	next-shadcn-admin	/auth/v2/login		auth/v2/login.html	served
0091	next-shadcn-admin	/auth/v2/register		auth/v2/register.html	served
0092	next-shadcn-admin	/chat		chat.html	served
0093	next-shadcn-admin	/		index.html	served
0094	next-shadcn-admin	/unauthorized		unauthorized.html	served
0129	shadcn-admin	/		index.html	file
0130	shadcn-admin	/tasks		index.html	file
0131	shadcn-admin	/users		index.html	file
0132	shadcn-admin	/sign-in		index.html	file
0133	shadcn-admin	/sign-up		index.html	file
0134	shadcn-admin	/settings		index.html	file
0135	shadcn-admin	/settings/appearance		index.html	file
0136	shadcn-admin	/chats		index.html	file
0137	shadcn-admin	/apps		index.html	file
0138	shadcn-admin	/help-center		index.html	file
0139	shadcn-admin	/404		index.html	file
0140	shadcn-vue-admin	/		index.html	file
0141	shadcn-vue-admin	/dashboard		index.html	file
0142	shadcn-vue-admin	/tasks		index.html	file
0143	shadcn-vue-admin	/users		index.html	file
0144	shadcn-vue-admin	/auth/sign-in		index.html	file
0145	shadcn-vue-admin	/apps		index.html	file
0146	shadcn-vue-admin	/settings/profile		index.html	file
0147	shadcn-vue-admin	/billing		index.html	file
0148	shadcn-vue-admin	/ai-talk		index.html	file
0149	large-router	/		index.html	file
0322	shadcn-admin	/clerk		index.html	file
0323	shadcn-admin	/clerk/sign-in		index.html	file
0324	shadcn-admin	/clerk/sign-up		index.html	file
0325	shadcn-admin	/clerk/user-management		index.html	file
0326	shadcn-admin	/forgot-password		index.html	file
0327	shadcn-admin	/otp		index.html	file
0328	shadcn-admin	/sign-in-2		index.html	file
0329	shadcn-admin	/401		index.html	file
0330	shadcn-admin	/403		index.html	file
0331	shadcn-admin	/500		index.html	file
0332	shadcn-admin	/503		index.html	file
0333	shadcn-admin	/errors/unauthorized		index.html	file
0334	shadcn-admin	/settings/account		index.html	file
0335	shadcn-admin	/settings/display		index.html	file
0336	shadcn-admin	/settings/notifications		index.html	file
0337	shadcn-vue-admin	/auth		index.html	file
0338	shadcn-vue-admin	/auth/forgot-password		index.html	file
0339	shadcn-vue-admin	/auth/otp		index.html	file
0340	shadcn-vue-admin	/auth/sign-in-2		index.html	file
0341	shadcn-vue-admin	/auth/sign-up		index.html	file
0342	shadcn-vue-admin	/errors		index.html	file
0343	shadcn-vue-admin	/errors/404		index.html	file
0344	shadcn-vue-admin	/help-center		index.html	file
0345	shadcn-vue-admin	/marketing		index.html	file
0346	shadcn-vue-admin	/marketing/hello		index.html	file
0347	shadcn-vue-admin	/settings		index.html	file
0348	shadcn-vue-admin	/settings/account		index.html	file
0349	shadcn-vue-admin	/settings/appearance		index.html	file
0350	shadcn-vue-admin	/settings/display		index.html	file
0351	shadcn-vue-admin	/settings/notifications		index.html	file
0352	large-router	/home		index.html	file
0353	large-router	/login		index.html	file
0354	large-router	/signup		index.html	file
0355	large-router	/reset-password		index.html	file
0356	large-router	/status		index.html	file
0357	large-router	/legacy/orders		index.html	file
0358	large-router	/settings/general		index.html	file
0359	large-router	/workspace		index.html	file
0360	large-router	/workspace/activity		index.html	file
0361	large-router	/workspace/notifications		index.html	file
0362	large-router	/workspace/catalog		index.html	file
0363	large-router	/workspace/catalog/categories		index.html	file
0364	large-router	/workspace/catalog/tags		index.html	file
0365	large-router	/workspace/catalog/archive		index.html	file
0366	large-router	/workspace/catalog/one		index.html	file
0367	large-router	/workspace/orders		index.html	file
0368	large-router	/workspace/orders/open		index.html	file
0369	large-router	/workspace/orders/completed		index.html	file
0370	large-router	/workspace/orders/returns		index.html	file
0371	large-router	/workspace/orders/one		index.html	file
0372	large-router	/workspace/billing		index.html	file
0373	large-router	/workspace/billing/invoices		index.html	file
0374	large-router	/workspace/billing/payment-methods		index.html	file
0375	large-router	/workspace/billing/usage		index.html	file
0376	large-router	/workspace/reports		index.html	file
0377	large-router	/workspace/reports/analytics		index.html	file
0378	large-router	/workspace/reports/exports		index.html	file
0379	large-router	/workspace/reports/scheduled		index.html	file
0380	large-router	/workspace/settings		index.html	file
0381	large-router	/workspace/settings/profile		index.html	file
0382	large-router	/workspace/settings/security		index.html	file
0383	large-router	/workspace/settings/team		index.html	file
0384	large-router	/workspace/settings/api-keys		index.html	file
0385	large-router	/workspace/settings/webhooks		index.html	file
0386	large-router	/workspace/settings/integrations		index.html	file
0387	large-router	/workspace/admin		index.html	file
0388	large-router	/workspace/admin/audit-log		index.html	file
0389	large-router	/workspace/admin/quotas		index.html	file
0390	shadcn-admin	/errors/forbidden		index.html	file
0391	shadcn-admin	/errors/internal-server-error		index.html	file
0392	shadcn-admin	/errors/maintenance-error		index.html	file
0393	shadcn-admin	/errors/not-found		index.html	file
0394	shadcn-vue-admin	/prop-components		index.html	file
0398	memos	/		index.html	file
0399	memos	/auth		index.html	file
0400	memos	/explore		index.html	file
0401	memos	/auth/signup		index.html	file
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
