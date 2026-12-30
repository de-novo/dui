# The two tests 20 times each beside the other tests of their file.
cd "$GITHUB_WORKSPACE" 2>/dev/null || true; git rev-parse HEAD
npm ci --no-audit --no-fund >"$OUT/npm.txt" 2>&1 || tail -5 "$OUT/npm.txt"
rustup toolchain install 1.100.1 --profile minimal --target wasm32-unknown-unknown > $OUT/toolchain.txt 2>&1
cargo run --locked -p dui-check --example worker-rules -- --write 2>&1 | tail -1
cargo test --locked -p dui --test followed_page --no-run 2>&1 | grep -A9 '^error\|Executable' | tee $OUT/build.txt
b=$(sed -n 's/.*(\(target[^)]*\)).*/\1/p' $OUT/build.txt | head -1); [ -x "$b" ] || { echo "no test program"; exit 1; }
b=$PWD/$b
A=stuck::a_repair_overtakes_a_loop_while_the_page_opens; B=plain_site::a_page_without_a_sheet_measures_its_inline_box_on_load_and_reload
cd crates/dui
# Two rounds of the other tests at a time on 4 processors: a slow machine as in the red runs.
touch $OUT/busy
for l in 1 2; do ( n=0; while [ -e $OUT/busy ]; do n=$((n+1)); "$b" --skip $A --skip $B > $OUT/others-$l-$n.txt 2>&1; done ) & others="${others:-} $!"; done
sleep 20
twenty() { for i in $(seq 20); do timeout 150 "$b" --exact $2 --nocapture > $OUT/$1-$i.txt 2>&1; echo "$1 $i exit $? $(date +%T) load $(cut -d' ' -f1 /proc/loadavg)"; done; }
twenty A $A & one=$!; twenty B $B & two=$!; wait $one $two
rm $OUT/busy; kill $others; tail -qn1 $OUT/others-*.txt | head; grep -h "FAILED\|panicked" $OUT/others-*.txt | head
gzip $OUT/others-*.txt
bad=$(grep -LE "test result: ok. 1 passed" $OUT/[AB]-*.txt | wc -l); echo "failed or stopped: $bad of 40"; echo done
