set +e +o pipefail
f() { grep -E -A9 "^error|FAILED|panicked|test result|^warning" | cut -c1-900 | head -${1:-60}; }
S="the_server_refuses overlapping_save_rechecks never_opens_makes the_map_fills a_map_that_fills"
n() { for i in $(seq $1); do cargo test --locked -p dui --test followed_page -- $2 --nocapture 2>&1 | grep -E "^test .*FAILED|panicked|test result|no longer current|^all others|^error"; done; }
T=crates/dui/src/viewer/live/turns.rs; L=crates/dui/src/viewer/live.rs
{ echo "== a save, without the limit of 30 s"; sed -i 's/true => FILL_WAIT,/true => FILL_WAIT * 1000,/' $T; git diff | grep "^[+]" | tail -1; n 6 "the_server_refuses overlapping_save_rechecks never_opens_makes a_save_while_the_map_fills a_map_that_fills"
echo "== the same, and the start of listening is a word again"; sed -i 's/ \&\& self.listens_since != Some(\*news)//' $L; git diff -- $L | grep "^[+]" | tail -1; cargo test --locked -p dui --bin dui -- a_save_right_after 2>&1 | f 12; n 6 "the_server_refuses overlapping_save_rechecks never_opens_makes a_save_while_the_map_fills a_map_that_fills"; git checkout -q crates; } | tee $OUT/log.txt
exit 0
