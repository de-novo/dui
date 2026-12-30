set -uo pipefail; cargo build --release --locked -p dui 2>&1 | tail -n 2; cp target/release/dui "$OUT/dui-new" && strip "$OUT/dui-new"
