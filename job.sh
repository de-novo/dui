# Which of ten apps have `all:` in their built style sheets, and the models of the pages of those apps before and after.
R=$PWD; W=$HOME/w; mkdir -p $W $OUT; export npm_config_fund=false npm_config_audit=false NEXT_TELEMETRY_DISABLED=1 ASTRO_TELEMETRY_DISABLED=1 NG_CLI_ANALYTICS=false HUSKY=0; set +e
OLD=fbe893d82218861c45c8818b3ebc78ba67e37a93; NEW=$(git rev-parse HEAD); cp -R fixtures/large-router $W/lr
for v in new old; do [ $v = old ] && git fetch -q --depth=1 origin $OLD && git checkout -q -f $OLD; cargo build --release --locked -p dui --bin dui > $OUT/build-$v.log 2>&1; echo "RESULT build $v $? $(git rev-parse HEAD)"; cp target/release/dui $W/dui-$v; done; git checkout -q -f $NEW
get(){ mkdir -p $W/$1; cd $W/$1; git init -q; git fetch -q --depth=1 $2 $3; git checkout -q -f FETCH_HEAD; }
pn(){ npx -y pnpm@11.28.11 install --frozen-lockfile --ignore-scripts; }
one(){ set -e; case $1 in
 next-shadcn-admin) get $1 https://github.com/arhamkhnz/next-shadcn-admin-dashboard.git 9a84df667f3b8f9e9bc5d150555f2fc83d8a5637; npm ci --ignore-scripts; npm run build;;
 shadcn-store) get $1 https://github.com/shadcnstore/shadcn-dashboard-landing-template.git 148234476980e909d85cd857f4e25ad3407c01bc; pn; npx next build;;
 shadcn-admin) get $1 https://github.com/satnaing/shadcn-admin.git e16c87f213a5ba5e45964e9b67c792105ec74d26; pn; npx vite build;;
 shadcn-vue-admin) get $1 https://github.com/Whbbit1999/shadcn-vue-admin.git 8979c8e0b454b72071dde2d5d304e917ac142234; pn; npx vite build;;
 angular-realworld) get $1 https://github.com/realworld-apps/angular-realworld-example-app.git a7a19c511b0b25aab1d929a4c0fe6ba55aaeff5c; git -c submodule.fetchJobs=2 submodule update -q --init --depth 1 realworld; npx -y bun@1.3 install --frozen-lockfile --ignore-scripts; npx ng build;;
 astrowind) get $1 https://github.com/onwidget/astrowind.git 14e1a691f80548dcc36370847b1a02c0d0b12821; npm ci --ignore-scripts; npx astro build;;
 astro-paper) get $1 https://github.com/satnaing/astro-paper.git 217c4e3362aa481951a6e1cc8ebde4a468f1074c; pn; npx astro build;;
 memos) get $1 https://github.com/usememos/memos.git 953676f08144512d293696ce1828a09d568a6a61; cd web; pn; npx vite build;;
 frigate) get $1 https://github.com/blakeblackshear/frigate.git 9e4d0a6ba192bceeb86e49c33c7bd16833b1eb0b; cd web; npm ci --ignore-scripts; npx -y -p node@24 -- node node_modules/.bin/vite build;;
 large-router) cp -R $W/lr $W/$1; cd $W/$1; npm ci --ignore-scripts; npx vite build;;
esac; }
P='(^|[{; ])all: *(initial|unset|inherit|revert)'
for a in next-shadcn-admin shadcn-store shadcn-admin shadcn-vue-admin angular-realworld astrowind astro-paper memos frigate large-router; do
 ( one $a ) > $OUT/app-$a.log 2>&1; c=$?
 find $W/$a -name '*.css' -not -path '*/node_modules/*' \( -path '*/dist/*' -o -path '*/.next/*' -o -path '*/build/*' \) > $W/css; n=$(wc -l < $W/css)
 echo "RESULT $a build $c, built sheets $n, with all: $(tr '\n' '\0' < $W/css | xargs -0 -r grep -lE "$P" | wc -l)"
 tr '\n' '\0' < $W/css | xargs -0 -r grep -oE '[^{}]{0,120}\{[^{}]*' | grep -E "$P" | cut -c1-260 | head -n 6
 # `all:` in a style attribute or in a sheet that a script writes.
 find $W/$a \( -path '*/dist/*' -o -path '*/.next/static/*' -o -path '*/build/*' \) \( -name '*.html' -o -name '*.js' \) -not -path '*/node_modules/*' -print0 | xargs -0 -r grep -oE '.{60}[{;" ]all: *(initial|unset|inherit|revert)[-a-z]*.{20}' | sed "s|$W/||" | cut -c1-260 | head -n 6
done
# The models of every page of the apps named here.
for a in ${APPS:-astro-paper}; do cd $W/$a; $W/dui-new map . > $W/map.json 2> $OUT/map-$a.err; M=$(python3 -I -c 'import json,sys;print(json.load(open(sys.argv[1]))["output"])' $W/map.json)
 python3 -I -c 'import json,sys;m=json.load(open(sys.argv[1]));m=m.get("model",m);print("\n".join(c["id"] for c in m["components"]))' $M/source-model.json > $W/ids; echo "$a pages $(wc -l < $W/ids)"
 while read -r id; do for s in "1440 920" "390 844"; do set -- $s; for v in old new; do timeout 200 $W/dui-$v expand $M/source-model.json --component "$id" --width $1 --height $2 --out $W/$v.json --execute --execute-root dist > $W/$v.txt 2>&1 < /dev/null || echo "not expanded $v $id $1"; done
  if cmp -s $W/old.json $W/new.json; then echo "same $id $1"; else echo "DIFFERENT $id $1"; python3 -I - $W/old.json $W/new.json <<'J'
import json,sys
a,b=(json.load(open(p)) for p in sys.argv[1:]); n=0
def w(x,y,p):
    global n
    if x==y or n>12: return
    if isinstance(x,dict) and isinstance(y,dict):
        for k in sorted(set(x)|set(y)): w(x.get(k),y.get(k),p+[k])
    elif isinstance(x,list) and isinstance(y,list) and len(x)==len(y):
        for i,(c,d) in enumerate(zip(x,y)): w(c,d,p+[i])
    else: n+=1; print('  ','/'.join(map(str,p[-8:])),json.dumps(x)[:200],'->',json.dumps(y)[:200])
w(a,b,[])
J
  fi; done; done < $W/ids; done
