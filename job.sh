set +e +o pipefail
f() { grep -E -A9 "^error|FAILED|panicked|test result|^warning" | cut -c1-900 | head -${1:-60}; }
S="the_server_refuses overlapping_save_rechecks never_opens_makes the_map_fills a_map_that_fills"
n() { for i in $(seq $1); do cargo test --locked -p dui --test followed_page -- $2 --nocapture 2>&1 | grep -E "^test .*FAILED|panicked|test result|no longer current|^all others|^error"; done; }
T=crates/dui/src/viewer/live/turns.rs; L=crates/dui/src/viewer/live.rs
{ echo "== all page tests"; cargo test --locked -p dui --test followed_page 2>&1 | f 160
 } | tee $OUT/log.txt
exit 0
