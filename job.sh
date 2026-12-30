set +e +o pipefail
{ cargo clippy --locked -p dui --all-targets -- -D warnings 2>&1 | grep -E -A12 "^(error|warning)" | head -60; echo "clippy ended"
for i in 1 2 3 4; do cargo test --locked -p dui --test followed_page -- the_map_fills a_map_that_fills translations --nocapture 2>&1 | grep -E -A5 "^error|panicked|test result|asked for"; done; } | tee $OUT/log.txt
exit 0
