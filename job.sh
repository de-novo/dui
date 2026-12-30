set +e +o pipefail
f() { grep -E -A9 "^error|FAILED|panicked|test result|^warning|the others show|asked for|no longer current" | cut -c1-900 | head -${1:-60}; }
{ echo "== as it is"; cargo test --locked -p dui --bin dui -- viewer::live silent_save served_ 2>&1 | f 90
cargo test --locked -p dui --test followed_page 2>&1 | f 160
echo "== new words count at once again"; sed -i 's/let can_be_save = !is_repeated \&\& .*/let can_be_save = !is_repeated; let _ = follows_a_save;/' crates/dui/src/viewer/live/turns.rs; git diff | grep "^[+]" | tail -1; cargo test --locked -p dui --bin dui --no-fail-fast -- viewer::live 2>&1 | f 90; cargo test --locked -p dui --test followed_page -- while_the_map_fills a_map_that_fills --nocapture 2>&1 | f 60; git checkout -q crates; } | tee $OUT/log.txt
exit 0
