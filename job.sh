# checks of the viewer crate for #3129
set -uo pipefail; e=0
set +e
( cargo test --locked --manifest-path adapters/render-gpui/Cargo.toml 2>&1 | tee $OUT/test.log | grep "test result\|FAILED\|failed\|panicked\|^error" -A6 ) || true
grep -q "^error\|FAILED" $OUT/test.log && e=1
cargo clippy --locked --all-targets --manifest-path adapters/render-gpui/Cargo.toml -- -D warnings 2>&1 | tail -40; [ ${PIPESTATUS[0]} = 0 ] || e=1
cargo fmt --manifest-path adapters/render-gpui/Cargo.toml -- --check | head -30; [ ${PIPESTATUS[0]} = 0 ] || e=1
( cd apps/desktop && cargo clippy --locked --all-targets -- -D warnings 2>&1 | tail -20; exit ${PIPESTATUS[0]} ) || e=1
echo "END $e"; exit $e
