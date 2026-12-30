set +e +o pipefail
T="the_server_refuses overlapping_save_rechecks never_opens_makes"
r() { cargo test --locked -p dui --test followed_page --no-run 2>&1 | grep -E -A5 "^error"; for i in 1 2 3 4 5 6 7 8; do cargo test --locked -p dui --test followed_page -- $T 2>&1 | grep -E "^test .*FAILED|unchecked picture|^the others|test result"; done; }
{ git config user.name t; git config user.email t@example.invalid
echo "== d123677f6"; r
echo "== with the fix of 3258"; git fetch -q --depth 2 origin cd50bc2d621f0e257822fa0d0bc55a8791269156; git diff FETCH_HEAD~1 FETCH_HEAD -- crates/dui-render-browserless/src/follow.rs | git apply; git diff HEAD --stat; r
echo "== before the last commit, with the fix"; git show HEAD -- crates/dui/src | git apply -R; git diff HEAD --stat; r; } | tee $OUT/log.txt
exit 0
