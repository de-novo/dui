sudo rm -rf /usr/share/dotnet /usr/local/lib/android /opt/ghc /opt/hostedtoolcache/CodeQL
cp -a "$PWD" $HOME/dui; cd $HOME/dui; export CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=4 PART=accept
# Old and new demo check side by side: full demo, broken demos, pages, layout. Every part prints its result at once.
set +e; set -uo pipefail
N=$PWD; C=$HOME/c2607; mkdir -p $C/tools $OUT/logs; cd $C
echo "MACHINE $(nproc) cores $(awk '/MemTotal/{print int($2/1048576)}' /proc/meminfo) GB, $(uname -r), $(ps -p 1 -o comm=), $(df -h --output=avail $HOME | tail -1) free, $(date +%T)"
say(){ echo "@@PART $* $(date +%T)"; }
rm -rf $C/kit; mkdir -p $C/kit; base64 -d <<'KIT' | tar xz -C $C/kit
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
rsP1//n6H33cFL4AeAAA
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
say "full demo, both tools"
K="model-own-home model-private-path card-image-missing mobile-model-missing screens-blank model-reads"
run main accept broken.py $C/staged-full $C/old $C/new.sh $C/work-accept good $K
echo "== output of the new verifier for the good demo"; cat $C/work-accept/good.new.log | tee $OUT/good.new.txt | cut -c1-600 | tail -80
# The old tool accepts the home folder of another user (#3109). Every other kind must have the same result.
r=0; for k in good $K; do l=$(grep -E "^(SAME|CHECK) $k( |$)" $OUT/accept.txt); n=$(grep -A2 -E "^(SAME|CHECK) $k( |$)" $OUT/accept.txt | grep -E "^ +new " | awk '{print $2}'); want=refuses; [ $k != good ] || want=passes
  echo "RESULT $k: new tool ${n:-none}, wanted $want; ${l:-no result}"; [ "$n" = $want ] || r=6; [ $k = model-private-path ] || case "$l" in SAME*PASS*) r=6;; SAME*) ;; *) r=6;; esac; done
say end; exit $r
