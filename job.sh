set +e -o pipefail
cargo test --locked -p dui --bin dui -- viewer::live::screens 2>&1 | grep -E "^test .*FAILED|panicked|test result|^error" -A5 | cut -c1-300 | tee $OUT/unit.txt
for i in 1 2 3 4 5; do cargo test --locked -p dui --test followed_page -- request_ids:: 2>&1 | grep -E "^test .*FAILED|panicked|test result|^error" -A4 | cut -c1-300 | tee -a $OUT/pages.txt; done
echo "pages: ok $(grep -c 'test result: ok' $OUT/pages.txt), failed $(grep -c 'test result: FAILED' $OUT/pages.txt)"
grep -q "test result: ok" $OUT/unit.txt && ! grep -q "FAILED\|^error" $OUT/pages.txt
