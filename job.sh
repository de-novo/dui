# The tests of this change, then its page tests with two broken rules, and a build of the head.
cd "$GITHUB_WORKSPACE" 2>/dev/null || true; git rev-parse HEAD
npm ci --no-audit --no-fund >$OUT/npm.txt 2>&1 || tail -5 $OUT/npm.txt
f=crates/dui/src/browserless_expand/prepare/open_layout.rs; set +e
cargo clippy --locked -p dui --all-targets -- -D warnings > $OUT/clippy.txt 2>&1; echo "clippy $?"; grep -A12 '^error' $OUT/clippy.txt | head -80
cargo test --locked -p dui --bin dui -- files_read live_replies open_layout > $OUT/unit.txt 2>&1; echo "unit $?"; grep -aE '^test |^error|panicked' $OUT/unit.txt | head -40
t() { cargo test --locked -p dui --test followed_page -- word_while_opening measured_texts > $OUT/$1.txt 2>&1; echo "== $1 ended with $?"; grep -aE '^test |^error|panicked|left:|right:|is missing' $OUT/$1.txt | cut -c1-400; }
t head
sed -i 's|^        self.has_heard = true;|&\n        self.repeated.set(None);|' $f; git diff --stat; t every-word-drops; git checkout -q $f
sed -i 's|if !repeated.files_are_unchanged() {|if false \&\& !repeated.files_are_unchanged() {|' $f; git diff --stat; t no-look-at-files; git checkout -q $f
cargo build --release --locked -p dui 2>&1 | tail -2; cp target/release/dui $OUT/dui
