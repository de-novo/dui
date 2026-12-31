set +e +o pipefail
{ cargo test --locked -p dui --test followed_page -- echoes:: --nocapture 2>&1 | grep -E -A9 "^error|FAILED|panicked|test result|no longer current" | cut -c1-600 | head -60; } | tee $OUT/log.txt
exit 0
