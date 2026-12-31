set +e +o pipefail
{ for i in 1 2 3; do cargo test --locked -p dui --test followed_page -- request_ids:: 2>&1 | grep -E -A6 "^error|^test |panicked|test result" | cut -c1-500 | head -60; done; } | tee $OUT/log.txt
exit 0
