set +e +o pipefail
git checkout -q d7240af5804c20060c8e2c4f9e884092a734353c -- crates/dui/src crates/dui-ports crates/dui-loopback crates/dui-render-browserless adapters/browserless-execute 
git status --short | head -40
timeout 1500 cargo test --locked -p dui --test followed_page -- angular 2>&1 | tee $OUT/log.txt | grep -E -A8 "^error|FAILED|panicked|test result" | cut -c1-300 | tail -80
exit 0
