set -uo pipefail
cargo clippy --locked -p dui --all-targets -- -D warnings 2>&1 | tail -80; exit ${PIPESTATUS[0]}
