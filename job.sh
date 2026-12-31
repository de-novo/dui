set -eu -o pipefail
test "$(git rev-parse HEAD)" = 3e7438faa95ec932d7895ce05a72e52abb495998
rc=0
check() {
 local name=$1
 shift
 "$@" >"$OUT/$name.txt" 2>&1 || rc=1
 tail -6 "$OUT/$name.txt"
}
check regression cargo test --locked -p dui --bin dui -- the_server_can_send_both_changes_before_the_file_watcher_sees_the_save
grep -q 'test result: ok. 1 passed' "$OUT/regression.txt" || rc=1
check units cargo test --locked -p dui --bin dui -- viewer:: served_
check pages cargo test --locked -p dui --test followed_page
check clippy cargo clippy --locked -p dui -p dui-loopback --all-targets -- -D warnings
check build cargo build --locked --release -p dui
cp "${CARGO_TARGET_DIR:-target}/release/dui" "$OUT/dui"
exit "$rc"
