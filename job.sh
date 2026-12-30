set +e +o pipefail
git checkout -q 44e89eef9e610745c8e73193a56678db076b0d28 -- crates/dui/src crates/dui-ports crates/dui-loopback crates/dui-render-browserless adapters/browserless-execute && rm -f crates/dui/src/viewer/live/quiet.rs
git status --short | head -40
timeout 1500 cargo test --locked -p dui --test followed_page -- angular 2>&1 | tee $OUT/log.txt | grep -E -A8 "^error|FAILED|panicked|test result" | cut -c1-300 | tail -80
exit 0
