set -eu
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
failed=0
run() {
  local name=$1
  shift
  "$@" >"$OUT/$name.log" 2>&1 || failed=1
  tail -12 "$OUT/$name.log"
}
run lint cargo clippy --locked -p dui-dom --all-targets -- -D warnings
run js env DUI_RUST_DOM=0 cargo test --locked -p dui-render-browserless --test resting_styles
run rust env DUI_RUST_DOM=1 cargo test --locked -p dui-render-browserless --test resting_styles
run pages cargo run --locked -p dui-check --example rust-dom -- check "$OUT/cover-report"
for pair in b5c40b9d36175561f6dcd64cdba0abc817244de6:a_menu_reads_both_axes_of_the_locked_body 49650a20d0be1b3b34899ea3272b9750ee63cdda:navigation_registers_a_unitless_property;do
git fetch origin "${pair%:*}"
git checkout --detach FETCH_HEAD
run "${pair#*:}" env DUI_RUST_DOM=1 cargo test --locked -p dui-render-browserless --lib "${pair#*:}"
grep -q '1 passed' "$OUT/${pair#*:}.log" || failed=1
run "${pair%:*}" env DUI_RUST_DOM=1 cargo clippy --locked -p dui-dom -p dui-render-browserless --all-targets -- -D warnings
done
git checkout --detach b60756e859e1387de00e08878a27d93a5a8af4dd
run expand cargo test --locked -p dui --test browserless_expand_cli -- --test-threads=3
exit "$failed"
