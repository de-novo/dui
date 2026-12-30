# The page tests of a word while the page opens, on the head and with one rule broken.
cd "$GITHUB_WORKSPACE" 2>/dev/null || true; git rev-parse HEAD
npm ci --no-audit --no-fund >$OUT/npm.txt 2>&1 || tail -5 $OUT/npm.txt
f=crates/dui/src/browserless_expand/prepare/open_layout.rs; set +e
t() { cargo test --locked -p dui --test followed_page -- word_while_opening --nocapture > $OUT/$1.txt 2>&1; echo "== $1 ended with $?"; grep -aE '^test |^error|panicked|left:|right:|is missing|layouts,|: Card' $OUT/$1.txt | cut -c1-400; }
t head
sed -i 's|^        self.has_heard = true;|&\n        self.repeated.set(None);|' $f; git diff --stat; t every-word-drops; git checkout -q $f
