set +e -o pipefail
cargo test --locked -p dui --test followed_page --no-run 2>&1 | tail -1
for i in 1 2 3 4 5 6; do (while [ ! -e /tmp/enough ]; do :; done) & done
bad=0
for i in $(seq 30); do cargo test --locked -p dui --test followed_page -- greeting:: 2>&1 | grep -E "^test .*FAILED|^Card|panicked|test result" >> $OUT/log.txt || bad=1; done
touch /tmp/enough
echo "passed $(grep -c 'test result: ok' $OUT/log.txt), failed $(grep -c 'test result: FAILED' $OUT/log.txt)" | tee $OUT/sum.txt
