set +e +o pipefail
f() { grep -E -A9 "^error|FAILED|panicked|test result|^warning" | cut -c1-260 | head -${1:-60}; }
L=crates/dui/src/viewer/live
{ echo "== as it is"; cargo test --locked -p dui --bin dui -- viewer::live silent_save 2>&1 | f 150
echo "== a refused page is tried after each look"; sed -i 's/ && screen.tried != news {/ {/' $L/screens.rs; git diff --stat | tail -1; cargo test --locked -p dui --bin dui -- viewer::live::rest 2>&1 | f; git checkout -q $L
echo "== an answer to dui counts as an echo"; sed -i 's|let is_own = is_repeated.*|let is_own = false;|' $L/turns.rs; git diff --stat | tail -1; cargo test --locked -p dui --bin dui -- viewer::live::rest 2>&1 | f; git checkout -q $L
echo "== the page test as it is"; cargo test --locked -p dui --test followed_page -- echoes 2>&1 | f
echo "== the page test on the code before"; git checkout -q 0282986d8723d1c2a1e6e7f13ca4cdabf53cd87e -- crates/dui/src; rm -f $L/asking.rs; cargo test --locked -p dui --test followed_page -- echoes 2>&1 | f; } | tee $OUT/log.txt
exit 0
