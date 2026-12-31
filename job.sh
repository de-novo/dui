set +e; set -uo pipefail; rc=0
at(){ git fetch -q --depth=1 https://github.com/de-novo/dui.git "$1" && git checkout -q -f --detach FETCH_HEAD || exit 1; git log -1 --oneline; }
for x in "trial/3203-gap-main3 new" "trial/3203-with-3244 both"; do set -- $x; at $1; echo "== release $2"; cargo build --release --locked -p dui 2>&1 | tail -n 2; [ "${PIPESTATUS[0]}" = 0 ] || rc=1; cp target/release/dui "$OUT/dui-$2" && strip "$OUT/dui-$2"; done
echo "== units"; cargo test --locked -p dui --bin dui viewer::live 2>&1 | tail -60; [ "${PIPESTATUS[0]}" = 0 ] || rc=1
echo "== pages"; cargo test --locked -p dui --test followed_page 2>&1 | tail -120; [ "${PIPESTATUS[0]}" = 0 ] || rc=1
at trial/3203-ignored-word-old; echo "== old code, must fail"; timeout 1500 cargo test --locked -p dui --bin dui viewer::live 2>&1 | tail -60
exit $rc
