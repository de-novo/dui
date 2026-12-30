# The unit tests of the key with the text of a displayed script left out: one of them has to fail.
cd "$GITHUB_WORKSPACE" 2>/dev/null || true; git rev-parse HEAD
npm ci --no-audit --no-fund >$OUT/npm.txt 2>&1 || tail -5 $OUT/npm.txt
f=crates/dui/src/browserless_expand/prepare/live_replies.rs; set +e
t() { cargo test --locked -p dui --bin dui -- live_replies > $OUT/$1.txt 2>&1; echo "== $1 ended with $?"; grep -aE '^test |^error|panicked|left:|right:' $OUT/$1.txt | cut -c1-300; }
t head
sed -i 's|^        shown.insert(self.without_scripts, scripts.clone());|        let scripts = \&BTreeSet::new(); // no script counts\n&|' $f; git diff --stat; t no-script-counts; git checkout -q $f
