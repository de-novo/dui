# Routes of public apps on both documents of the worker. What comes back is the list of differences.
export NEXT_TELEMETRY_DISABLED=1 ASTRO_TELEMETRY_DISABLED=1 NG_CLI_ANALYTICS=false npm_config_fund=false npm_config_audit=false COREPACK_ENABLE_STRICT=0 DUI_SKIP_CANVAS=1 npm_config_manage_package_manager_versions=false PNPM_CONFIG_MANAGE_PACKAGE_MANAGER_VERSIONS=false CARGO_PROFILE_DEV_DEBUG=0
APPS="astrowind astro-paper shadcn-store"; R=$PWD; W=$HOME/apps; export B=$HOME/r; export O=$B/run; mkdir -p $W $B/dist $O/w $O/h $OUT/logs; echo "head $(git rev-parse HEAD)"; nproc
cat > $B/routes.tsv <<'T'
0001	astro-paper	/404		404.html	file
0002	astro-paper	/about/		about/index.html	file
0003	astro-paper	/archives/		archives/index.html	file
0004	astro-paper	/		index.html	file
0005	astro-paper	/posts/2/		posts/2/index.html	file
0006	astro-paper	/posts/3/		posts/3/index.html	file
0007	astro-paper	/posts/4/		posts/4/index.html	file
0008	astro-paper	/posts/5/		posts/5/index.html	file
0009	astro-paper	/posts/adding-new-posts-in-astropaper-theme/		posts/adding-new-posts-in-astropaper-theme/index.html	file
0010	astro-paper	/posts/astro-paper-2/		posts/astro-paper-2/index.html	file
0011	astro-paper	/posts/astro-paper-v3/		posts/astro-paper-v3/index.html	file
0012	astro-paper	/posts/astro-paper-v4/		posts/astro-paper-v4/index.html	file
0013	astro-paper	/posts/astro-paper-v5/		posts/astro-paper-v5/index.html	file
0014	astro-paper	/posts/astro-paper-v6/		posts/astro-paper-v6/index.html	file
0015	astro-paper	/posts/customizing-astropaper-theme-color-schemes/		posts/customizing-astropaper-theme-color-schemes/index.html	file
0016	astro-paper	/posts/dynamic-og-image-generation-in-astropaper-blog-posts/		posts/dynamic-og-image-generation-in-astropaper-blog-posts/index.html	file
0017	astro-paper	/posts/examples/how-do-i-develop-my-portfolio-and-blog/		posts/examples/how-do-i-develop-my-portfolio-and-blog/index.html	file
0018	astro-paper	/posts/examples/how-do-i-develop-my-terminal-portfolio-website-with-react/		posts/examples/how-do-i-develop-my-terminal-portfolio-website-with-react/index.html	file
0019	astro-paper	/posts/examples/tailwind-typography/		posts/examples/tailwind-typography/index.html	file
0020	astro-paper	/posts/how-to-add-latex-equations-in-blog-posts/		posts/how-to-add-latex-equations-in-blog-posts/index.html	file
0021	astro-paper	/posts/how-to-configure-astropaper-theme/		posts/how-to-configure-astropaper-theme/index.html	file
0022	astro-paper	/posts/how-to-integrate-giscus-comments/		posts/how-to-integrate-giscus-comments/index.html	file
0023	astro-paper	/posts/how-to-update-dependencies/		posts/how-to-update-dependencies/index.html	file
0024	astro-paper	/posts/		posts/index.html	file
0025	astro-paper	/posts/predefined-color-schemes/		posts/predefined-color-schemes/index.html	file
0026	astro-paper	/posts/setting-dates-via-git-hooks/		posts/setting-dates-via-git-hooks/index.html	file
0027	astro-paper	/search/		search/index.html	file
0028	astro-paper	/tags/astro/		tags/astro/index.html	file
0029	astro-paper	/tags/blog/		tags/blog/index.html	file
0030	astro-paper	/tags/color-schemes/		tags/color-schemes/index.html	file
0031	astro-paper	/tags/configuration/		tags/configuration/index.html	file
0032	astro-paper	/tags/contextapi/		tags/contextapi/index.html	file
0033	astro-paper	/tags/docs/2/		tags/docs/2/index.html	file
0034	astro-paper	/tags/docs/		tags/docs/index.html	file
0035	astro-paper	/tags/faq/		tags/faq/index.html	file
0036	astro-paper	/tags/headlesscms/		tags/headlesscms/index.html	file
0037	astro-paper	/tags/		tags/index.html	file
0038	astro-paper	/tags/javascript/		tags/javascript/index.html	file
0039	astro-paper	/tags/nextjs/		tags/nextjs/index.html	file
0040	astro-paper	/tags/reactjs/		tags/reactjs/index.html	file
0041	astro-paper	/tags/release/2/		tags/release/2/index.html	file
0042	astro-paper	/tags/release/		tags/release/index.html	file
0043	astro-paper	/tags/styled-components/		tags/styled-components/index.html	file
0044	astro-paper	/tags/tailwindcss/		tags/tailwindcss/index.html	file
0045	astro-paper	/tags/typescript/		tags/typescript/index.html	file
0046	astrowind	/404		404.html	file
0047	astrowind	/about/		about/index.html	file
0048	astrowind	/astrowind-template-in-depth/		astrowind-template-in-depth/index.html	file
0049	astrowind	/blog/		blog/index.html	file
0050	astrowind	/build-websites-with-ai/		build-websites-with-ai/index.html	file
0051	astrowind	/category/documentation/		category/documentation/index.html	file
0052	astrowind	/category/resources/		category/resources/index.html	file
0053	astrowind	/category/tutorials/		category/tutorials/index.html	file
0054	astrowind	/contact/		contact/index.html	file
0055	astrowind	/decapcms/		decapcms/index.html	file
0056	astrowind	/get-started-website-with-astro-tailwind-css/		get-started-website-with-astro-tailwind-css/index.html	file
0057	astrowind	/homes/mobile-app/		homes/mobile-app/index.html	file
0058	astrowind	/homes/personal/		homes/personal/index.html	file
0059	astrowind	/homes/saas/		homes/saas/index.html	file
0060	astrowind	/homes/startup/		homes/startup/index.html	file
0061	astrowind	/how-to-customize-astrowind-to-your-brand/		how-to-customize-astrowind-to-your-brand/index.html	file
0062	astrowind	/		index.html	file
0063	astrowind	/landing/click-through/		landing/click-through/index.html	file
0064	astrowind	/landing/		landing/index.html	file
0065	astrowind	/landing/lead-generation/		landing/lead-generation/index.html	file
0066	astrowind	/landing/pre-launch/		landing/pre-launch/index.html	file
0067	astrowind	/landing/product/		landing/product/index.html	file
0068	astrowind	/landing/sales/		landing/sales/index.html	file
0069	astrowind	/landing/subscription/		landing/subscription/index.html	file
0070	astrowind	/markdown-elements-demo-post/		markdown-elements-demo-post/index.html	file
0071	astrowind	/pricing/		pricing/index.html	file
0072	astrowind	/privacy/		privacy/index.html	file
0073	astrowind	/services/		services/index.html	file
0074	astrowind	/tag/ai/		tag/ai/index.html	file
0075	astrowind	/tag/astro/		tag/astro/index.html	file
0076	astrowind	/tag/blog/		tag/blog/index.html	file
0077	astrowind	/tag/front-end/		tag/front-end/index.html	file
0078	astrowind	/tag/landing-pages/		tag/landing-pages/index.html	file
0079	astrowind	/tag/markdown/		tag/markdown/index.html	file
0080	astrowind	/tag/resources/		tag/resources/index.html	file
0081	astrowind	/tag/tailwind-css/		tag/tailwind-css/index.html	file
0082	astrowind	/tag/theme/		tag/theme/index.html	file
0083	astrowind	/tag/tools/		tag/tools/index.html	file
0084	astrowind	/terms/		terms/index.html	file
0085	astrowind	/useful-resources-to-create-websites/		useful-resources-to-create-websites/index.html	file
0095	shadcn-store	/_global-error		_global-error.html	served
0096	shadcn-store	/_not-found		_not-found.html	served
0097	shadcn-store	/analytics		analytics.html	served
0098	shadcn-store	/calendar		calendar.html	served
0099	shadcn-store	/chat		chat.html	served
0100	shadcn-store	/errors/forbidden		errors/forbidden.html	served
0101	shadcn-store	/errors/internal-server-error		errors/internal-server-error.html	served
0102	shadcn-store	/errors/not-found		errors/not-found.html	served
0103	shadcn-store	/errors/unauthorized		errors/unauthorized.html	served
0104	shadcn-store	/errors/under-maintenance		errors/under-maintenance.html	served
0105	shadcn-store	/faqs		faqs.html	served
0106	shadcn-store	/forgot-password-2		forgot-password-2.html	served
0107	shadcn-store	/forgot-password-3		forgot-password-3.html	served
0108	shadcn-store	/forgot-password		forgot-password.html	served
0109	shadcn-store	/		index.html	served
0110	shadcn-store	/landing		landing.html	served
0111	shadcn-store	/mail		mail.html	served
0112	shadcn-store	/notifications		notifications.html	served
0113	shadcn-store	/pricing		pricing.html	served
0114	shadcn-store	/settings/account		settings/account.html	served
0115	shadcn-store	/settings/appearance		settings/appearance.html	served
0116	shadcn-store	/settings/connections		settings/connections.html	served
0117	shadcn-store	/settings/notifications		settings/notifications.html	served
0118	shadcn-store	/settings/profile		settings/profile.html	served
0119	shadcn-store	/settings		settings.html	served
0120	shadcn-store	/sign-in-2		sign-in-2.html	served
0121	shadcn-store	/sign-in-3		sign-in-3.html	served
0122	shadcn-store	/sign-in		sign-in.html	served
0123	shadcn-store	/sign-up-2		sign-up-2.html	served
0124	shadcn-store	/sign-up-3		sign-up-3.html	served
0125	shadcn-store	/sign-up		sign-up.html	served
0126	shadcn-store	/tasks		tasks.html	served
0127	shadcn-store	/users/_		users/_.html	served
0128	shadcn-store	/users		users.html	served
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
