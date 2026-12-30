set +e +o pipefail
{ for i in 1 2; do echo "== round $i"; cargo test --locked -p dui --test followed_page 2>&1 | grep -E -A9 "^error|FAILED|panicked|test result" | cut -c1-600 | head -60; done
echo "== alone"; for i in 1 2 3 4 5 6; do cargo test --locked -p dui --test followed_page -- the_server_refuses overlapping_save_rechecks never_opens_makes the_map_fills a_map_that_fills 2>&1 | grep -E "^test .*FAILED|panicked|test result"; done; } | tee $OUT/log.txt
exit 0
