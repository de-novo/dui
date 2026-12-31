export CARGO_PROFILE_DEV_DEBUG=0 DUI_SKIP_CANVAS=1; mkdir -p $OUT/workers
for v in 0 1; do DUI_RUST_DOM=$v cargo build --locked -p dui-render-browserless 2>&1 | tail -1; f=$(ls -t target/debug/build/dui-render-browserless/*/out/browserless-worker.js | head -1); cp $f $OUT/workers/$([ $v = 1 ] && echo rust || echo jsdom).mjs; sleep 1; done
! cmp -s $OUT/workers/jsdom.mjs $OUT/workers/rust.mjs; sha256sum $OUT/workers/*
