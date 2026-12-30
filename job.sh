# The echo tests of the merge of the opening words, together with the fix of the known failure on main.
cd "$GITHUB_WORKSPACE" 2>/dev/null || true; git rev-parse HEAD
npm ci --no-audit --no-fund >$OUT/npm.txt 2>&1 || tail -5 $OUT/npm.txt
git fetch -q --unshallow origin 2>/dev/null; git fetch -q origin cd50bc2d621f0e257822fa0d0bc55a8791269156 7>/dev/null
git -c user.name=trial -c user.email=trial@example.invalid merge -q --no-edit cd50bc2d621f0e257822fa0d0bc55a8791269156 2>&1 | tail -5; git status --short | head; git log -1 --format=%p
set +e
for i in 1 2 3 4 5; do cargo test --locked -p dui --test followed_page echoes > $OUT/echoes$i.txt 2>&1; echo "== echoes $i ended with $?"; grep -aE "FAILED|^error|panicked|^test result" $OUT/echoes$i.txt | cut -c1-300 | head; done
true
