set -uo pipefail; git -c http.version=HTTP/1.1 fetch -q --depth=1 https://github.com/de-novo/dui.git a504717120ef14e2d1f57516470ce868c8d7d911 && git checkout -q -f --detach FETCH_HEAD || exit 1
cargo build --release --locked -p dui 2>&1 | tail -n 2; cp target/release/dui "$OUT/dui-main" && strip "$OUT/dui-main"
