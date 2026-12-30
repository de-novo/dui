sudo rm -rf /usr/share/dotnet /usr/local/lib/android /opt/ghc /opt/hostedtoolcache/CodeQL
cp -a "$PWD" $HOME/dui; cd $HOME/dui; export CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=4 PART=full-broken
# Old and new demo check side by side: full demo, broken demos, pages, layout. Every part prints its result at once.
set +e; set -uo pipefail
N=$PWD; C=$HOME/c2607; mkdir -p $C/tools $OUT/logs; cd $C
echo "MACHINE $(nproc) cores $(awk '/MemTotal/{print int($2/1048576)}' /proc/meminfo) GB, $(uname -r), $(ps -p 1 -o comm=), $(df -h --output=avail $HOME | tail -1) free, $(date +%T)"
say(){ echo "@@PART $* $(date +%T)"; }
rm -rf $C/kit; mkdir -p $C/kit; base64 -d <<'KIT' | tar xz -C $C/kit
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
hAB4AAA=
KIT
loginctl enable-linger $USER 2>/dev/null; export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/run/user/$(id -u)}
export SCOPE=
for m in user sudo; do if (cd $C/kit; SCOPE=$m LANE=probe timeout 60 python3 probe.py $OUT/logs/probe-$m) 2>&1 | tail -3 | cut -c1-300; then SCOPE=$m; break; fi; done
[ -n "$SCOPE" ] || { echo "STOP: no way to group processes here"; exit 3; }
echo "scope mode $SCOPE"
command -v google-chrome >/dev/null || { curl -fsSL -o /tmp/chrome.deb https://dl.google.com/linux/direct/google-chrome-stable_current_amd64.deb; sudo apt-get install -y -q /tmp/chrome.deb >$OUT/logs/chrome 2>&1; }
[ -n "$(fc-list :lang=ko family)" ] || sudo apt-get install -y -q --no-install-recommends fonts-noto-cjk >$OUT/logs/fonts 2>&1
export DUI_CHROMIUM=$(command -v google-chrome); google-chrome --version || exit 3
[ -x $C/tools/trunk ] || ( cd $C/tools; curl -fsSL -o t.tgz https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz && echo '26fca8a9952e46cd7d8b8b9a2e2c1786c090fc14b8e10b6678ab4d0f9f1a385f  t.tgz' | sha256sum -c - && tar xzf t.tgz trunk ) || exit 3
[ -d $C/pnpm/node_modules ] || npm install --prefix $C/pnpm pnpm@10 >$OUT/logs/pnpm 2>&1
export PATH=$C/tools:$C/pnpm/node_modules/.bin:$PATH
unset ANDROID_HOME ANDROID_SDK_ROOT
tree(){ [ -d $C/$1/.git ] || git init -q $C/$1; ( cd $C/$1; git cat-file -e $2 2>/dev/null || git fetch -q --depth 1 https://github.com/de-novo/dui.git $2; git checkout -q -f --detach $2 && ln -sfn $N/node_modules node_modules && echo "$1 $(git rev-parse HEAD)" ); }
tree old 876348919aea37736c8d4f31cd68cee5616d882c || exit 3
[ $PART != full-good ] || tree old-layout a43a4d2ee44a16927df86d96f3f18c2370548e05 || exit 3
say builds
export DUI_BIN=$C/dui
( cd $N; cargo build --release --locked -p dui && cp target/release/dui $C/dui && cargo build --release --locked -p dui-check --example showcase && cp target/release/examples/showcase $C/showcase-new && cargo build --locked -p dui-check --examples --bins ) >$OUT/logs/build-new 2>&1; echo "new $?"
( cd $C/old; CARGO_TARGET_DIR=$C/t-old cargo build --locked -p dui-check --examples --bins ) >$OUT/logs/build-old 2>&1; echo "old $?"
[ $PART != full-good ] || ( cd $C/old-layout; CARGO_TARGET_DIR=$C/t-lay cargo build --locked -p dui-check --examples --bins ) >$OUT/logs/build-lay 2>&1; echo "old-layout $?"
tail -3 $OUT/logs/build-*
[ -x $C/showcase-new ] && [ -x $C/dui ] || exit 3
export DUI_REMOTE_CACHE=$C/remote; mkdir -p $C/remote
( cd $N; cargo run --release --locked -p dui-built-css --example prepare_pages_images ) >$OUT/logs/images 2>&1; echo "images $?"
export OSS_CACHE_DIR=$C/oss; mkdir -p $C/oss
printf '#!/bin/sh\nexport CARGO_TARGET_DIR=%s/target\nexec %s/showcase-new "$@"\n' $N $C >$C/new.sh; chmod +x $C/new.sh
stage(){ rm -rf $N/site/dist $N/site/demo $C/$1; cp -r $C/old/site/dist $N/site/dist; cp -r $C/old/site/demo $N/site/demo; ( cd $N && $C/new.sh stage $C/$1 ) | tail -3; [ -f $C/$1/demo/archive/runs.json ] || { echo "STOP: $1 was not staged"; exit 4; }; du -sh $C/$1; rm -rf $N/site/dist $N/site/demo; }
if [ $PART != small ]; then
  say "build the full demo with the old tool"; s=$(date +%s)
  ( cd $C/old; export CARGO_TARGET_DIR=$C/t-old; npm run build:site && rm -rf site/demo && node scripts/build-pages-demo.mts ) >$OUT/logs/demo-full 2>&1; r=$?; echo "full demo $r in $(( $(date +%s)-s )) s"; grep -E '"count"' $OUT/logs/demo-full | cut -c1-500
  [ $r = 0 ] || { tail -40 $OUT/logs/demo-full; exit 4; }
  stage staged-full
else
  say "build the small demo"
  ( cd $C/old; export CARGO_TARGET_DIR=$C/t-old; npm run build:site && rm -rf site/demo && SHOWCASE_PROJECTS=dui-site,native-source-preview,home-assistant-ios node scripts/build-pages-demo.mts ) >$OUT/logs/demo-small 2>&1; r=$?; grep -E '"count"' $OUT/logs/demo-small | cut -c1-300; [ $r = 0 ] || { tail -40 $OUT/logs/demo-small; exit 4; }
  stage staged-small
fi
cd $C/kit; run(){ local lane=$1 name=$2; shift 2; local k=$1; shift; ( cd $N; LANE=$lane python3 $C/kit/$k "$@" ) 2>&1 | tee $OUT/$name.txt; echo "$name ended ${PIPESTATUS[0]}"; mkdir -p $OUT/logs/$name; cp $C/work-$name/*.err $C/work-$name/*.mem $OUT/logs/$name/ 2>/dev/null; }
export CARGO_TARGET_DIR=$C/t-old # for the old tool; the new one sets its own
if [ $PART = full-good ]; then
say "full demo, both tools, one after the other"
run main full-good broken.py $C/staged-full $C/old $C/new.sh $C/work-full-good good
for t in old new; do awk -v t=$t -F'[ =]' '{o=$3+$9; if(o>m)m=o; if($7>300){c++; s+=o; if(o>h)h=o}} END{printf "memory of the %s check itself: highest %d MB; while Chrome runs highest %d, mean %d MB (%d samples)\n",t,m,h,(c?s/c:0),c}' $C/work-full-good/good.$t.log.mem; awk 'NR%30==1' $C/work-full-good/good.$t.log.mem; done
free -m | sed -n 2p; uptime
say "pages and layout"
run main pages refusals.py pages $C/staged-full $C/old $C/new.sh $C/work-pages
CARGO_TARGET_DIR=$C/t-lay run main layout refusals.py layout $C/staged-full $C/old-layout $C/new.sh $C/work-layout
fi
if [ $PART = full-broken ]; then
say "full demo, broken"
run main full-broken broken.py $C/staged-full $C/old $C/new.sh $C/work-full-broken pack-changed pack-missing pixel-count comparison-removed canvas-changed
fi
if [ $PART = small ]; then
say "small demo, pages and layout, three at a time"
K=$(sed -n "s/^ '\([a-z-]*\)':.*/\1/p" broken.py | grep -v '^good$'; echo screens-blank native-preview-state native-preview-not-capture-only home-assistant-state home-assistant-no-cells unexpected-comparison)
set -- $K; echo "$# kinds"; A= B=; i=0; for k; do i=$((i+1)); [ $((i%2)) = 0 ] && A="$A $k" || B="$B $k"; done
run main small broken.py $C/staged-small $C/old $C/new.sh $C/work-small good $K
fi
say end; grep -hE "^(CHECK|SAME)" $OUT/*.txt | cut -d' ' -f1 | sort | uniq -c; du -sh $OUT
for f in $OUT/*.txt; do [ "$f" = $OUT/log.txt ] || grep -qE "^(CHECK|SAME)" $f || { echo "STOP: no result in $(basename $f)"; exit 5; }; done
! grep -qE "^CHECK" $OUT/*.txt
