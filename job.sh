# the new page test with the rule of main: it has to fail
cd "$GITHUB_WORKSPACE" 2>/dev/null || true
git fetch -q --depth 1 origin 25d12a21e9da425853418a2bae209e7620eccf99; git checkout -q 25d12a21e9da425853418a2bae209e7620eccf99 -- crates/dui/src; git diff --cached --stat
npm ci --no-audit --no-fund >$OUT/npm.txt 2>&1 || tail -5 $OUT/npm.txt
cargo test --locked -p dui --test followed_page -- what_a_page_draws > $OUT/red.txt 2>&1; echo "tests ended with $?"; tail -30 $OUT/red.txt | cut -c1-600
