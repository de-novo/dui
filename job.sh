set +e; set -uo pipefail; rc=0
cargo test --locked -p dui --no-run 2>&1 | tail -60 > "$OUT/build.txt" || { cat "$OUT/build.txt"; exit 1; }
tail -4 "$OUT/build.txt"
for i in 1 2 3; do cargo test --locked -p dui --test followed_page fresh_load 2>&1 | tail -45; [ "${PIPESTATUS[0]}" = 0 ] || rc=1; done
cargo test --locked -p dui --bin dui viewer::live 2>&1 | tail -30; [ "${PIPESTATUS[0]}" = 0 ] || rc=1
cargo test --locked -p dui --test followed_page 2>&1 | tail -80; [ "${PIPESTATUS[0]}" = 0 ] || rc=1
exit $rc
