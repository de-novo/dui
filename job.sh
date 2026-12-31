set +e +o pipefail
# 20 times while two other rounds of all page tests run beside it
cargo test --locked -p dui --test followed_page --no-run 2>&1 | tail -2
(for i in 1 2 3 4 5 6 7 8; do [ -f stop ] && break; cargo test --locked -p dui --test followed_page > /dev/null 2>&1; done) &
(for i in 1 2 3 4 5 6 7 8; do [ -f stop ] && break; cargo test --locked -p dui --test followed_page > /dev/null 2>&1; done) &
{ for i in $(seq 20); do echo "$i load $(cut -d' ' -f1 /proc/loadavg)"; cargo test --locked -p dui --test followed_page -- in_place_of_a_missing_one 2>&1 | grep -E -A4 "FAILED|panicked|test result|^error" | cut -c1-400; done; } | tee $OUT/log.txt
touch stop; exit 0
