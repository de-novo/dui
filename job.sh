set +e -o pipefail
for i in 1 2 3; do cargo test --locked -p dui --test followed_page -- request_ids:: 2>&1 | grep -E -A6 "^error|^test |panicked|test result" | cut -c1-500 | head -60 | tee -a $OUT/log.txt; done
[ $(grep -c "test result: ok" $OUT/log.txt) = 3 ]
