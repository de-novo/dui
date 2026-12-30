# The same tests with the whole document as the key, as on main: two page tests have to fail.
cd "$GITHUB_WORKSPACE" 2>/dev/null || true; git rev-parse HEAD
npm ci --no-audit --no-fund >$OUT/npm.txt 2>&1 || tail -5 $OUT/npm.txt; set +e
u() { cargo test --locked -p dui --bin dui -- live_replies live_snapshots rectangle_retry kept_answers more_questions > $OUT/$1-unit.txt 2>&1; echo "== $1 unit ended with $?"; grep -aE "^test |^error|panicked" $OUT/$1-unit.txt | cut -c1-300; }
t() { cargo test --locked -p dui --test followed_page -- measured_texts --nocapture > $OUT/$1.txt 2>&1; echo "== $1 page ended with $?"; grep -aE "^test |^error|panicked|left:|right:" $OUT/$1.txt | cut -c1-300; }
f=crates/dui/src/browserless_expand/prepare/live_replies.rs
sed -i 's|^        self.beside(scripts)$|        let _ = self.beside(scripts);\n        self.whole // main|; s|^        shown.insert(self.without_scripts, scripts.clone());||' $f; git diff --stat; t whole-document; git checkout -q $f
