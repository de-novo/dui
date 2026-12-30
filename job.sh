set +e +o pipefail
f() { grep -E -A9 "^error|FAILED|panicked|test result|^warning|the others show" | cut -c1-900 | head -${1:-60}; }
L=crates/dui/src/viewer
{ echo "== as it is"; cargo test --locked -p dui --bin dui -- viewer::live silent_save 2>&1 | f 80; cargo test --locked -p dui-ports -p dui-render-browserless --lib -- follow 2>&1 | f 80
cargo test --locked -p dui --test followed_page 2>&1 | f 120
echo "== a refused connection counts as a word"; sed -i 's/true => Words::Nothing/true => Words::New/' crates/dui-ports/src/follow.rs; git diff --stat | tail -1; cargo test --locked -p dui-ports -p dui-render-browserless --lib --no-fail-fast -- follow 2>&1 | f 60; cargo test --locked -p dui --test followed_page -- a_connection_that_never 2>&1 | f 60; git checkout -q crates
echo "== nothing is heard as a word"; sed -i 's/if words == Words::Nothing {/if false {/' $L/live.rs; git diff --stat | tail -1; cargo test --locked -p dui --bin dui -- viewer::live::rest 2>&1 | f 60; git checkout -q crates; } | tee $OUT/log.txt
exit 0
