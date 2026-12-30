# #3222 on group 3 and #3215: the tests of both, format and Clippy.
cd "$GITHUB_WORKSPACE" 2>/dev/null || true; git rev-parse HEAD
npm ci --no-audit --no-fund >$OUT/npm.txt 2>&1 || tail -5 $OUT/npm.txt; set +e
u() { cargo test --locked -p dui --bin dui -- live_replies live_snapshots rectangle_retry kept_answers more_questions served_words served_changes screens rest > $OUT/$1-unit.txt 2>&1; echo "== $1 unit ended with $?"; grep -aE "^test |^error|panicked" $OUT/$1-unit.txt | cut -c1-300; }
t() { cargo test --locked -p dui --test followed_page -- measured_texts request_ids measured_again --nocapture > $OUT/$1.txt 2>&1; echo "== $1 page ended with $?"; grep -aE "^test |^error|panicked|left:|right:" $OUT/$1.txt | cut -c1-300; }
cargo fmt --all --check > $OUT/fmt.txt 2>&1; echo "fmt $?"
u head; t head
cargo clippy --locked -p dui --all-targets -- -D warnings > $OUT/clippy.txt 2>&1; echo "clippy $?"; grep -aE "^(error|warning)" -A6 $OUT/clippy.txt | head -40
