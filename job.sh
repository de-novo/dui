export W=$HOME/work R=$PWD A=2828051d30ff258a1917a4ef87605af05df85609 B=04e8b3f7727c51921d65f952116eab50e7069fc5 app=shadcn-store repo=https://github.com/shadcnstore/shadcn-dashboard-landing-template.git pin=148234476980e909d85cd857f4e25ad3407c01bc
cat >"$OUT/routes" <<'END'
/_global-error
/_not-found
/analytics
/calendar
/chat
/errors/forbidden
/errors/internal-server-error
/errors/not-found
/errors/unauthorized
/errors/under-maintenance
/faqs
/forgot-password-2
/forgot-password-3
/forgot-password
/
/landing
/mail
/notifications
/pricing
/settings/account
/settings/appearance
/settings/connections
/settings/notifications
/settings/profile
/settings
/sign-in-2
/sign-in-3
/sign-in
/sign-up-2
/sign-up-3
/sign-up
/tasks
/users/_
/users
END
set -eu
export NEXT_TELEMETRY_DISABLED=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 npm_config_fund=false npm_config_audit=false
mkdir -p "$W"
sudo apt-get install -y mesa-vulkan-drivers >/dev/null
for rev in before after;do
if [ "$rev" = before ];then git checkout --detach "$B";else git checkout --detach "$A";fi
cargo build --locked -p dui
cp target/debug/dui "$W/$rev"
done
git init -q "$W/app"
git -C "$W/app" fetch --depth=1 "$repo" "$pin"
git -C "$W/app" checkout -q FETCH_HEAD
cd "$W/app"
if [ "$app" = memos ];then cd web;fi
export PATH="$PWD/node_modules/.bin:$PATH"
case "$app" in
next-shadcn-admin) npm ci;;
shadcn-vue-admin) npx -y pnpm@11.28.11 install --frozen-lockfile;;
memos) npx -y pnpm@11.0.1 install --frozen-lockfile;;
*) npx -y pnpm@10.33.2 install --frozen-lockfile;;
esac
case "$app" in
next-shadcn-admin|shadcn-store)
next build
mkdir -p dist/_next
cp -a .next/static dist/_next/
if test -d public;then cp -a public/. dist/;fi
(cd .next/server/app;find . -name '*.html' -print0 | tar --null -T - -cf -) | tar xf - -C dist;;
*) vite build;;
esac
export dist="$PWD/dist"
"$W/before" map "$dist" >"$OUT/map" || test -s "$OUT/map"
export model="$(jq -er .output "$OUT/map")/source-model.json"
# The static dist map sees the entry HTML only. Supply the pinned route inventory
# as screen inputs to the same document, leaving the built files untouched.
jq --rawfile paths "$OUT/routes" '.screens[0] as $s | .screens = [($paths|split("\n")[]|select(length>0)) as $path | $s + {route:$path,id:("route:"+$path),name:$path}] | .screens |= sort_by(.id)' "$model" >"$(dirname "$model")/pinned.json"
export model="$(dirname "$model")/pinned.json"
jq -r '.screens[]|[.component,.id]|@tsv' "$model" >"$OUT/screens"
head -6 "$OUT/screens"
cd "$W"
for t in before after control;do mkdir "$t-cards";done
ex(){
 n=$1 route=$2 width=$3 height=$4
 html=index.html
 if [ "$app" = next-shadcn-admin ] || [ "$app" = shadcn-store ];then
 if [ "$route" != / ];then html="${route#/}.html";fi;fi
 c=$(awk -v name="$html#document" '$1==name {print $1;exit}' "$OUT/screens")
 [ -n "$c" ] || c=$(head -1 "$OUT/screens"|cut -f1)
 for tag in before after control;do
 bin=$tag;[ "$tag" != control ] || bin=before
 base="$W/$tag-cards/$n-$width"
 HOME="$base-home" timeout 140 "$W/$bin" expand "$model" --component "$c" --execute --execute-route "$route" --execute-root "$dist" --execute-html "$dist/$html" --width "$width" --height "$height" --out "$base.json" >"$base.report" 2>"$base.errors" || { echo "$route $tag failed";head -c 500 "$base.report"; }
 done
}
export -f ex
awk '{print NR,$1,1440,920;print NR,$1,390,844}' "$OUT/routes" |xargs -P3 -n4 bash -c 'ex "$@"' _
python3 - <<'PY'
import json,os,shutil
from pathlib import Path
o=Path(os.environ['OUT'])
def diff(x,y,k=''):
 if x==y:return
 if isinstance(x,dict) and isinstance(y,dict):
  for n in x.keys()|y.keys():yield from diff(x.get(n),y.get(n),k+'/'+n)
 elif isinstance(x,list) and isinstance(y,list) and len(x)==len(y):
  for j,(a,b) in enumerate(zip(x,y)):yield from diff(a,b,k+'/'+str(j))
 else: yield k,str(x)[:120],str(y)[:120]
with open(o/'results','w') as r,open('draw.tsv','w') as draw:
 for i,route in enumerate((o/'routes').read_text().splitlines(),1):
  for w,h in [(1440,920),(390,844)]:
   n=f'{i}-{w}'
   files=[Path(t+'-cards')/(n+'.json') for t in ['before','after','control']]
   try:
    a,b,c=[json.loads(f.read_text()) for f in files]
    status=[json.loads(f.with_suffix('.report').read_text())['execution'].get('status','unknown') for f in files]
   except Exception as e:
    print(route,w,'failed',e,file=r)
    for f in files:
     if f.with_suffix('.errors').exists():shutil.copy(f.with_suffix('.errors'),o/(f.parent.name+n+'.errors'))
    continue
   delta=list(diff(a,b)); noise=list(diff(a,c))
   print(route,w,status,len(delta),len(noise),file=r)
   if delta:
    (o/(n+'.diff')).write_text(json.dumps([delta[:200],noise[:200]]))
    for f in files:
     print(f.resolve(),o/(f.parent.name+n+'.png'),w,h,sep='\t',file=draw)
PY
cat "$OUT/results"
! grep -q " failed " "$OUT/results" || exit 1
if test -s draw.tsv;then
for t in before after control;do ln -s "$(dirname "$model")"/asset-* "$W/$t-cards/" 2>/dev/null || true;done
cd "$R"
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target
DUI_DRAW_BOXES=1 adapters/render-gpui/target/debug/draw-models "$W/draw.tsv"
fi
