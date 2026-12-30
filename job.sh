set +e +o pipefail
f() { grep -E -A9 "^error|FAILED|panicked|test result|^warning|asked for|no longer current" | cut -c1-900 | head -${1:-60}; }
{ echo "== unit"; cargo test --locked -p dui --bin dui -- viewer::live silent_save served_ 2>&1 | f 90
echo "== all page tests"; cargo test --locked -p dui --test followed_page 2>&1 | f 160
echo "== repeats"; for i in 1 2 3 4 5 6 7 8; do cargo test --locked -p dui --test followed_page -- the_server_refuses overlapping_save_rechecks never_opens_makes the_map_fills a_map_that_fills --nocapture 2>&1 | grep -E "^test .*FAILED|panicked|test result|no longer current"; done
echo "== clippy"; cargo clippy --locked -p dui --all-targets -- -D warnings 2>&1 | grep -E -A12 "^(error|warning)" | head -60; echo "clippy exit ${PIPESTATUS[0]}"; cargo fmt --all --check >/dev/null 2>&1; echo "fmt exit $?"
echo "== without the limit of 30 s"; sed -i 's/true => FILL_WAIT,/true => FILL_WAIT * 1000,/' crates/dui/src/viewer/live/turns.rs; git diff | grep "^[+]" | tail -1; cargo test --locked -p dui --bin dui --no-fail-fast -- viewer::live 2>&1 | f 40; cargo test --locked -p dui --test followed_page -- a_generated_file 2>&1 | f 30; git checkout -q crates
echo "== new words count at once again"; sed -i 's/let can_be_save = !is_repeated \&\& .*/let can_be_save = !is_repeated; let _ = follows_a_save;/' crates/dui/src/viewer/live/turns.rs; git diff | grep "^[+]" | tail -1; cargo test --locked -p dui --bin dui --no-fail-fast -- viewer::live 2>&1 | f 60; cargo test --locked -p dui --test followed_page -- a_map_that_fills --nocapture 2>&1 | f 40; git checkout -q crates; } | tee $OUT/log.txt
exit 0
