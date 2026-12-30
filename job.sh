# The page tests of this change with two broken rules: each has to fail its own tests. Then a build of the head.
cd "$GITHUB_WORKSPACE" 2>/dev/null || true; git rev-parse HEAD
npm ci --no-audit --no-fund >$OUT/npm.txt 2>&1 || tail -5 $OUT/npm.txt
f=crates/dui/src/browserless_expand/prepare/live_replies.rs; set +e
t() { cargo test --locked -p dui --test followed_page -- measured_texts > $OUT/$1.txt 2>&1; echo "== $1 ended with $?"; grep -aE '^test |^error|panicked|and [0-9]+$' $OUT/$1.txt | cut -c1-300; }
t head
sed -i 's|^        shown.insert(self.without_scripts, scripts.clone());|        let scripts = \&BTreeSet::new(); // no script counts\n&|' $f; git diff --stat; t no-script-counts; git checkout -q $f
sed -i 's|^        self.beside(scripts)$|        let _ = self.beside(scripts);\n        self.whole // main|; s|^        shown.insert(self.without_scripts, scripts.clone());||' $f; git diff --stat; t whole-document; git checkout -q $f
cargo build --release --locked -p dui 2>&1 | tail -2; cp target/release/dui $OUT/dui
