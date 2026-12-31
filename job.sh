export W=$HOME/work R=$PWD A=2828051d30ff258a1917a4ef87605af05df85609 B=04e8b3f7727c51921d65f952116eab50e7069fc5 app=shadcn-admin repo=https://github.com/satnaing/shadcn-admin.git pin=e16c87f213a5ba5e45964e9b67c792105ec74d26
cat >"$OUT/routes" <<'END'
/
/tasks
/users
/sign-in
/sign-up
/settings
/settings/appearance
/chats
/apps
/help-center
/404
/clerk
/clerk/sign-in
/clerk/sign-up
/clerk/user-management
/forgot-password
/otp
/sign-in-2
/401
/403
/500
/503
/errors/unauthorized
/settings/account
/settings/display
/settings/notifications
/errors/forbidden
/errors/internal-server-error
/errors/maintenance-error
/errors/not-found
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
cp -a public/. dist/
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
cd "$R"
mkdir -p check-boxes
cat >check-boxes/index.html <<'HTML'
<!doctype html><style>body{margin:0;--s:10px;--t:40px}div{width:200px;height:20px}</style>
<div style="padding:var(--s)var(--t)"></div><div style="padding:var(--s) var(--t)"></div>
<div style="margin:var(--x,10px)var(--y,40px)"></div><div style="margin:var(--x,10px) var(--y,40px)"></div>
<div style="border:var(--s)solid red"></div><div style="border:var(--s) solid red"></div>
HTML
for t in before after;do
"$W/$t" map check-boxes >"$OUT/$t.map"
run=$(jq -er .output "$OUT/$t.map")
"$W/$t" expand "$run/source-model.json" --screen route:/ --width 1440 --height 920 --out "$OUT/$t.json" >"$OUT/$t.report"
"$W/$t" layout-boxes "$OUT/$t.json" --component 'index.html#document' --width 1440 --height 920 --tree-out "$OUT/$t.tree" --out "$OUT/$t.boxes"
done
git fetch origin 2828051d30ff258a1917a4ef87605af05df85609
git checkout --detach FETCH_HEAD
cargo test --locked -p dui-css -p dui-expand --no-fail-fast >"$OUT/tests" 2>&1
cargo clippy --locked -p dui-css -p dui-expand --all-targets -- -D warnings >"$OUT/clippy" 2>&1
